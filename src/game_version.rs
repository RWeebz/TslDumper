use crate::memory::MemoryReader;
use anyhow::{Context, anyhow};
use std::collections::BTreeSet;

const DOS_MAGIC: u16 = 0x5A4D;
const NT_SIGNATURE: u32 = 0x0000_4550;
const HEADER_SIZE: usize = 0x1000;
const SCAN_CHUNK_SIZE: usize = 0x20_0000;
const LIVE_FALLBACK_PAGE_SIZE: usize = 0x1000;
const SCAN_OVERLAP: usize = 64;

#[derive(Debug, Clone, Copy)]
struct Section {
    virtual_address: u32,
    virtual_size: u32,
}

pub fn detect_from_memory(memory: &impl MemoryReader, module_base: u64) -> anyhow::Result<String> {
    let header = memory
        .read_bytes(module_base, HEADER_SIZE)
        .context("read live TslGame PE header for version detection")?;
    let section = find_rdata_section(&header)?;
    let section_size = section.virtual_size as usize;
    let mut versions = BTreeSet::new();
    let mut carry = Vec::new();
    let mut failed_blocks = 0usize;
    let mut failed_pages = 0usize;
    let mut offset = 0usize;
    while offset < section_size {
        let remaining = section_size - offset;
        let size = remaining.min(SCAN_CHUNK_SIZE);
        let address = module_base + section.virtual_address as u64 + offset as u64;
        match memory.read_bytes(address, size) {
            Ok(bytes) => extend_version_scan(&mut versions, &mut carry, &bytes),
            Err(error) => {
                failed_blocks += 1;
                tracing::debug!(
                    address = format!("0x{address:016X}"),
                    size = format!("0x{size:X}"),
                    %error,
                    "Live TslGame .rdata block read failed; retrying page-by-page"
                );

                let mut page_offset = 0usize;
                while page_offset < size {
                    let page_size = (size - page_offset).min(LIVE_FALLBACK_PAGE_SIZE);
                    let page_address = address + page_offset as u64;
                    match memory.read_bytes(page_address, page_size) {
                        Ok(bytes) => extend_version_scan(&mut versions, &mut carry, &bytes),
                        Err(error) => {
                            failed_pages += 1;
                            carry.clear();
                            tracing::debug!(
                                address = format!("0x{page_address:016X}"),
                                size = format!("0x{page_size:X}"),
                                %error,
                                "Skipping unreadable live TslGame .rdata page during version detection"
                            );
                        }
                    }
                    page_offset = page_offset.saturating_add(page_size);
                }
            }
        }
        offset = offset.saturating_add(SCAN_CHUNK_SIZE);
    }
    if failed_pages > 0 {
        tracing::warn!(
            failed_blocks,
            failed_pages,
            "Live TslGame version detection skipped unreadable .rdata pages"
        );
    }
    select_version(versions)
}

fn find_rdata_section(header: &[u8]) -> anyhow::Result<Section> {
    if read_u16(header, 0)? != DOS_MAGIC {
        anyhow::bail!("invalid TslGame DOS signature while detecting version");
    }
    let pe_offset = read_u32(header, 0x3C)? as usize;
    if read_u32(header, pe_offset)? != NT_SIGNATURE {
        anyhow::bail!("invalid TslGame NT signature while detecting version");
    }
    let coff = pe_offset + 4;
    let section_count = read_u16(header, coff + 2)? as usize;
    let optional_size = read_u16(header, coff + 16)? as usize;
    let first_section = coff + 20 + optional_size;

    for index in 0..section_count {
        let offset = first_section + index * 40;
        let name = header
            .get(offset..offset + 8)
            .ok_or_else(|| anyhow!("truncated TslGame section table"))?;
        if name.starts_with(b".rdata\0") {
            return Ok(Section {
                virtual_size: read_u32(header, offset + 8)?,
                virtual_address: read_u32(header, offset + 12)?,
            });
        }
    }
    anyhow::bail!("TslGame .rdata section not found while detecting version")
}

fn find_version_markers(bytes: &[u8]) -> BTreeSet<String> {
    let mut versions = BTreeSet::new();
    let mut start = 0usize;
    while start + 8 <= bytes.len() {
        if let Some((version, end)) = parse_version_at(bytes, start) {
            versions.insert(format!("v{version}"));
            start = end;
        } else {
            start += 1;
        }
    }
    versions
}

fn extend_version_scan(versions: &mut BTreeSet<String>, carry: &mut Vec<u8>, bytes: &[u8]) {
    let mut scan = Vec::with_capacity(carry.len() + bytes.len());
    scan.extend_from_slice(carry);
    scan.extend_from_slice(bytes);
    versions.extend(find_version_markers(&scan));

    let carry_start = scan.len().saturating_sub(SCAN_OVERLAP);
    carry.clear();
    carry.extend_from_slice(&scan[carry_start..]);
}

fn parse_version_at(bytes: &[u8], start: usize) -> Option<(String, usize)> {
    if start > 0 && is_version_char(bytes[start - 1]) {
        return None;
    }
    let first = bytes.get(start..start + 4)?;
    if !first.iter().all(u8::is_ascii_digit) || bytes.get(start + 4) != Some(&b'.') {
        return None;
    }
    let year_month = std::str::from_utf8(first).ok()?.parse::<u32>().ok()?;
    let month = year_month % 100;
    if year_month / 100 < 20 || !(1..=12).contains(&month) {
        return None;
    }

    let mut end = start + 5;
    for segment_index in 0..3 {
        let segment_start = end;
        while bytes.get(end).is_some_and(u8::is_ascii_digit) && end - segment_start < 5 {
            end += 1;
        }
        if end == segment_start {
            return None;
        }
        if segment_index < 2 {
            if bytes.get(end) != Some(&b'.') {
                return None;
            }
            end += 1;
        }
    }
    if bytes.get(end).is_some_and(|byte| is_version_char(*byte)) {
        return None;
    }
    Some((
        std::str::from_utf8(bytes.get(start..end)?).ok()?.into(),
        end,
    ))
}

fn select_version(versions: BTreeSet<String>) -> anyhow::Result<String> {
    match versions.len() {
        0 => anyhow::bail!("TslGame version marker was not found in .rdata"),
        1 => Ok(versions.into_iter().next().expect("one version exists")),
        _ => anyhow::bail!(
            "multiple TslGame version markers found in .rdata: {}",
            versions.into_iter().collect::<Vec<_>>().join(", ")
        ),
    }
}

fn is_version_char(byte: u8) -> bool {
    byte.is_ascii_digit() || byte == b'.'
}

fn read_u16(bytes: &[u8], offset: usize) -> anyhow::Result<u16> {
    Ok(u16::from_le_bytes(
        bytes
            .get(offset..offset + 2)
            .context("truncated TslGame PE header")?
            .try_into()?,
    ))
}

fn read_u32(bytes: &[u8], offset: usize) -> anyhow::Result<u32> {
    Ok(u32::from_le_bytes(
        bytes
            .get(offset..offset + 4)
            .context("truncated TslGame PE header")?
            .try_into()?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::FakeMemory;

    #[test]
    fn detects_tslgame_version_from_live_rdata_before_pe_dump() {
        let module_base = 0x0001_4000_0000;
        let rdata_rva = 0x3000u32;
        let mut header = vec![0u8; 0x1000];
        header[0..2].copy_from_slice(&0x5A4Du16.to_le_bytes());
        header[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        header[0x80..0x84].copy_from_slice(&0x0000_4550u32.to_le_bytes());
        header[0x86..0x88].copy_from_slice(&1u16.to_le_bytes());
        header[0x94..0x96].copy_from_slice(&0xF0u16.to_le_bytes());
        let section = 0x80 + 4 + 20 + 0xF0;
        header[section..section + 8].copy_from_slice(b".rdata\0\0");
        header[section + 8..section + 12].copy_from_slice(&0x1000u32.to_le_bytes());
        header[section + 12..section + 16].copy_from_slice(&rdata_rva.to_le_bytes());

        let mut memory = FakeMemory::new();
        memory.write(module_base, &header);
        let mut rdata = vec![0u8; 0x1000];
        rdata[0x120..0x12C].copy_from_slice(b"2607.1.1.101");
        memory.write(module_base + rdata_rva as u64, &rdata);

        assert_eq!(
            detect_from_memory(&memory, module_base).unwrap(),
            "v2607.1.1.101"
        );
    }

    #[test]
    fn detects_live_version_when_rdata_contains_an_unreadable_page() {
        let module_base = 0x0001_4000_0000;
        let rdata_rva = 0x3000u32;
        let mut header = vec![0u8; 0x1000];
        header[0..2].copy_from_slice(&0x5A4Du16.to_le_bytes());
        header[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        header[0x80..0x84].copy_from_slice(&0x0000_4550u32.to_le_bytes());
        header[0x86..0x88].copy_from_slice(&1u16.to_le_bytes());
        header[0x94..0x96].copy_from_slice(&0xF0u16.to_le_bytes());
        let section = 0x80 + 4 + 20 + 0xF0;
        header[section..section + 8].copy_from_slice(b".rdata\0\0");
        header[section + 8..section + 12].copy_from_slice(&0x3000u32.to_le_bytes());
        header[section + 12..section + 16].copy_from_slice(&rdata_rva.to_le_bytes());

        let mut memory = FakeMemory::new();
        memory.write(module_base, &header);
        let mut first_page = vec![0u8; 0x1000];
        first_page[0x120..0x12C].copy_from_slice(b"2607.1.1.101");
        memory.write(module_base + rdata_rva as u64, &first_page);
        memory.write(module_base + rdata_rva as u64 + 0x2000, &vec![0u8; 0x1000]);

        assert_eq!(
            detect_from_memory(&memory, module_base).unwrap(),
            "v2607.1.1.101"
        );
    }

    #[test]
    #[ignore = "requires a live TslGame process and kernel driver"]
    fn detects_current_live_tslgame_version_through_driver() {
        let driver = crate::driver::DriverClient::connect("127.0.0.1:9095").unwrap();
        let process = "TslGame.exe".to_string();
        let pid = driver.get_process_id(process.clone()).unwrap();
        let module_base = driver.get_module_base(pid, process).unwrap();
        let protocol = driver.negotiate_read_protocol().unwrap();
        let memory = crate::memory::LiveMemory::with_protocol(&driver, pid, protocol);

        let version = detect_from_memory(&memory, module_base).unwrap();
        assert!(version.starts_with('v'));
        eprintln!("detected live TslGame version: {version}");
    }
}
