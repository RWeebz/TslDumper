use crate::memory::MemoryReader;
use anyhow::{Context, anyhow};
use std::path::Path;

pub struct PeDumper<'a, M: MemoryReader> {
    memory: &'a M,
    module_base: u64,
}

const DOS_MAGIC: u16 = 0x5A4D;
const NT_SIGNATURE: u32 = 0x00004550;

#[derive(Debug, Clone, Copy)]
struct SectionInfo {
    name: [u8; 8],
    virtual_address: u32,
    virtual_size: u32,
}

impl<'a, M: MemoryReader> PeDumper<'a, M> {
    pub fn new(memory: &'a M, module_base: u64) -> Self {
        Self {
            memory,
            module_base,
        }
    }

    pub fn dump_to_file(&self, path: &Path) -> anyhow::Result<()> {
        let fixed = self.capture_image()?;

        std::fs::write(path, &fixed)
            .with_context(|| format!("Failed to write PE dump to {}", path.display()))?;

        Ok(())
    }

    /// Capture the same reconstructed image that `dump_to_file` would write.
    /// Pinned capture hashes these bytes before any reviewed build constants
    /// are allowed to touch live registry memory.
    pub fn capture_image(&self) -> anyhow::Result<Vec<u8>> {
        let image = self.dump_image()?;
        self.fix_section_headers(image)
    }

    /// Read the full PE image section-by-section to skip unmapped pages.
    fn dump_image(&self) -> anyhow::Result<Vec<u8>> {
        tracing::debug!("Reading PE header...");
        let header_data = self
            .memory
            .read_bytes(self.module_base, 0x1000)
            .context("Failed to read PE header")?;

        let dos_magic = u16::from_le_bytes([header_data[0], header_data[1]]);
        if dos_magic != DOS_MAGIC {
            return Err(anyhow!("Invalid DOS signature: 0x{:04X}", dos_magic));
        }

        let elfanew = read_u32(&header_data, 0x3C) as usize;

        let nt_sig = read_u32(&header_data, elfanew);
        if nt_sig != NT_SIGNATURE {
            return Err(anyhow!("Invalid NT signature: 0x{:08X}", nt_sig));
        }

        let size_of_image = read_u32(&header_data, elfanew + 0x50) as usize;
        tracing::info!(
            size_of_image = format!("0x{:X}", size_of_image),
            "Image size"
        );

        // Parse section headers to know what to read
        let sections = parse_sections(&header_data, elfanew);
        tracing::info!(count = sections.len(), "Section count");

        // Allocate zero-filled buffer for full image
        let mut image = vec![0u8; size_of_image];
        // Copy header
        let copy_len = header_data.len().min(image.len());
        image[..copy_len].copy_from_slice(&header_data);

        // Read each section's data from process memory
        // Reading section-by-section skips BSS, guard pages, and alignment gaps
        for section in &sections {
            let section_name = String::from_utf8_lossy(
                &section.name[..section.name.iter().position(|&b| b == 0).unwrap_or(8)],
            );

            if section.virtual_address == 0 || section.virtual_size == 0 {
                tracing::debug!(name = %section_name, "Skipping empty section");
                continue;
            }

            let section_addr = self.module_base + section.virtual_address as u64;
            let section_size = section.virtual_size as usize;

            if section_addr + section_size as u64 > self.module_base + size_of_image as u64 {
                tracing::warn!(
                    name = %section_name,
                    address = format!("0x{:X}", section_addr),
                    size = format!("0x{:X}", section_size),
                    "Section extends beyond image, clamping"
                );
                continue;
            }

            let dest_start = section.virtual_address as usize;
            let dest_end = (dest_start + section_size).min(image.len());

            if dest_start >= image.len() {
                continue;
            }

            tracing::debug!(
                name = %section_name,
                address = format!("0x{:X}", section_addr),
                size = format!("0x{:X}", section_size),
                "Reading section"
            );

            // Read in page-aligned chunks (4KB). Individual page failures are
            // tolerated and filled with zeros so a single unmapped/guard page
            // inside .text doesn't zero the entire section.
            const CHUNK: usize = 0x1000;
            let mut ok_bytes = 0usize;
            let mut fail_pages = 0usize;
            let mut offset = 0usize;
            while offset < section_size {
                let remaining = section_size - offset;
                let batch = CHUNK.min(remaining);
                let addr = section_addr + offset as u64;
                match self.memory.read_bytes(addr, batch) {
                    Ok(data) => {
                        let dest = dest_start + offset;
                        let copy_len = data.len().min(batch).min(dest_end - dest);
                        if copy_len > 0 {
                            image[dest..dest + copy_len].copy_from_slice(&data[..copy_len]);
                        }
                        ok_bytes += data.len();
                    }
                    Err(_) => {
                        fail_pages += 1;
                    }
                }
                offset += batch;
            }

            if fail_pages == 0 {
                tracing::debug!(
                    name = %section_name,
                    bytes_read = ok_bytes,
                    "Section read successfully"
                );
            } else {
                tracing::warn!(
                    name = %section_name,
                    bytes_read = ok_bytes,
                    failed_pages = fail_pages,
                    "Section read with partial failures (bad pages zero-filled)"
                );
            }
        }

        Ok(image)
    }

    fn fix_section_headers(&self, mut fixed: Vec<u8>) -> anyhow::Result<Vec<u8>> {
        let dos_magic = u16::from_le_bytes([fixed[0], fixed[1]]);
        if dos_magic != DOS_MAGIC {
            return Err(anyhow!("Invalid DOS signature"));
        }

        let elfanew = read_u32(&fixed, 0x3C) as usize;

        let coff_start = elfanew + 4; // COFF File Header starts after PE signature
        let num_sections = read_u16(&fixed, coff_start + 2) as usize;
        let size_of_optional_header = read_u16(&fixed, coff_start + 16) as usize;

        // Zero Exception Directory (DataDirectory[3]) so Ghidra can import the dump
        let opt_header_start = coff_start + 20;
        if opt_header_start + 2 <= fixed.len() {
            let magic = read_u16(&fixed, opt_header_start);
            let (num_rva_offset, data_dir_offset) = if magic == 0x20B {
                (108, 112) // PE32+
            } else {
                (92, 96) // PE32
            };

            if opt_header_start + num_rva_offset + 4 <= fixed.len() {
                let num_rva_sizes = read_u32(&fixed, opt_header_start + num_rva_offset) as usize;
                let exception_offset = opt_header_start + data_dir_offset + 3 * 8;

                if exception_offset + 8 <= fixed.len() && num_rva_sizes > 3 {
                    fixed[exception_offset..exception_offset + 8].copy_from_slice(&[0u8; 8]);
                    tracing::debug!(
                        magic = format!("0x{:04X}", magic),
                        "Zeroed Exception Directory (DataDirectory[3])"
                    );
                }
            }
        }

        let first_section = coff_start + 20 + size_of_optional_header;

        for i in 0..num_sections {
            let s = first_section + i * 40;

            if s + 40 > fixed.len() {
                tracing::warn!(
                    section = i,
                    offset = s,
                    "Section header extends beyond image buffer, stopping"
                );
                break;
            }

            let virtual_address = read_u32(&fixed, s + 0x0C);
            let virtual_size = read_u32(&fixed, s + 0x08);

            fixed[s + 0x14..s + 0x18].copy_from_slice(&virtual_address.to_le_bytes());
            fixed[s + 0x10..s + 0x14].copy_from_slice(&virtual_size.to_le_bytes());

            tracing::trace!(
                section = i,
                va = format!("0x{:08X}", virtual_address),
                vs = format!("0x{:08X}", virtual_size),
                "Patched section header"
            );
        }

        Ok(fixed)
    }
}

fn read_u32(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
}

fn read_u16(data: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([data[offset], data[offset + 1]])
}

fn parse_sections(header: &[u8], elfanew: usize) -> Vec<SectionInfo> {
    let coff_start = elfanew + 4; // COFF File Header starts after PE signature
    let num_sections = read_u16(header, coff_start + 2) as usize;
    let size_of_optional_header = read_u16(header, coff_start + 16) as usize;

    let first_section = coff_start + 20 + size_of_optional_header;
    let mut sections = Vec::with_capacity(num_sections);

    for i in 0..num_sections {
        let s = first_section + i * 40;

        // Each section header is 40 bytes; ensure we don't read past the buffer
        if s + 40 > header.len() {
            tracing::warn!(
                section = i,
                offset = s,
                header_len = header.len(),
                "Section header extends beyond header buffer, stopping"
            );
            break;
        }

        let mut name = [0u8; 8];
        name.copy_from_slice(&header[s..s + 8]);

        sections.push(SectionInfo {
            name,
            virtual_size: read_u32(header, s + 0x08),
            virtual_address: read_u32(header, s + 0x0C),
        });
    }

    sections
}
