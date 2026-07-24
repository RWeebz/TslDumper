use crate::engine::ModuleIdentity;
#[cfg(test)]
use crate::engine::{LocatorDefinition, TargetExtraction};
use crate::memory::MemoryReader;
use anyhow::Context;
use iced_x86::{Decoder, DecoderOptions, OpKind, Register};
use std::collections::BTreeSet;

const IMAGE_SCN_MEM_EXECUTE: u32 = 0x2000_0000;
const IMAGE_SCN_MEM_WRITE: u32 = 0x8000_0000;
const SECTION_READ_CHUNK: usize = 0xE00;

/// Stable AOB candidate grammars authorized for current-invocation bootstrap.
/// Match locations are never accepted by themselves; their decoded targets are
/// validated against live registry/object semantics before evidence is emitted.
/// GNames, UObject, and reflection bootstrap intentionally have no static AOB
/// family: their candidates must come from live semantic enumeration.
pub const XE_DECRYPT_PATTERN_ID: &str = "tsl-xedecrypt-storage-v1";
/// Xenuine consumer. The current target has several sites; the final
/// ascending-RVA match is the decoder storage load used for bootstrap.
pub const XE_DECRYPT_PATTERN: &str = "48 8B 05 ?? ?? ?? ?? FF D0 48 8B D0";
pub const GOBJECTS_PATTERN_ID: &str = "tsl-gobjects-storage-v1";
pub const GOBJECTS_PATTERN: &str = "48 6B DE 70 4C 8B 7C 24 20 4D 8B 37 42 83 7C 33 04 00 0F 84 ?? ?? ?? ?? 4A 63 3C 33 85 FF 0F 88 ?? ?? ?? ?? 3B 3D ?? ?? ?? ?? 0F 8D ?? ?? ?? ?? 4C 8B 0D ?? ?? ?? ??";
#[cfg(test)]
pub const GWORLD_STORE_PATTERN_ID: &str = "tsl-gworld-direct-store-v1";
#[cfg(test)]
pub const GWORLD_STORE_PATTERN: &str = "48 89 05 ? ? ? ? 48 83 C4 28 C3 C7 44 24 ? ? ? ? ? C7 44 24 ? ? ? ? ? 48 8B 44 24 ? 48 89 05 ? ? ? ? 48 83 C4 28 C3";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutableSection {
    pub name: String,
    pub rva: u32,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WritableSection {
    pub name: String,
    pub rva: u32,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedModule {
    pub identity: ModuleIdentity,
    pub sections: Vec<ExecutableSection>,
    /// Writable image sections retained for semantic global discovery. They
    /// are never searched by bootstrap AOB locators.
    pub writable_sections: Vec<WritableSection>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DecodedPatternCandidate {
    /// Instruction codes plus bytes with only relocatable RIP/branch fields
    /// normalized away. Register choices, operand roles, key immediates, and
    /// non-relocatable displacements remain part of candidate identity.
    pub instruction_codes: Vec<u32>,
    pub normalized_instruction_bytes: Vec<Vec<u8>>,
    /// Targets retain instruction order so swapping data-flow roles cannot
    /// collapse two otherwise similar candidates.
    pub rip_relative_targets: Vec<u64>,
    pub near_branch_targets: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedCandidateCatalog {
    pub pattern_family_id: String,
    pub raw_site_count: u32,
    pub decoded_candidate_count: u32,
    pub raw_site_rvas: Vec<u32>,
    pub candidates: Vec<DecodedPatternCandidate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodedCandidateStatus {
    Missing,
    Unique,
    Ambiguous,
}

impl DecodedCandidateCatalog {
    pub fn status(&self) -> DecodedCandidateStatus {
        match self.candidates.len() {
            0 => DecodedCandidateStatus::Missing,
            1 => DecodedCandidateStatus::Unique,
            _ => DecodedCandidateStatus::Ambiguous,
        }
    }

    pub fn selected(&self) -> Option<&DecodedPatternCandidate> {
        (self.status() == DecodedCandidateStatus::Unique).then(|| &self.candidates[0])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PatternByte {
    Exact(u8),
    Any,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AobPattern {
    source: String,
    pub(crate) bytes: Vec<PatternByte>,
}

impl AobPattern {
    pub(crate) fn parse(source: &str) -> anyhow::Result<Self> {
        let bytes = source
            .split_whitespace()
            .map(|token| match token {
                "?" | "??" => Ok(PatternByte::Any),
                _ if token.len() == 2 => u8::from_str_radix(token, 16)
                    .map(PatternByte::Exact)
                    .with_context(|| format!("invalid AOB byte '{token}'")),
                _ => anyhow::bail!("invalid AOB token '{token}'; use two hex digits, ?, or ??"),
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        if bytes.is_empty() {
            anyhow::bail!("AOB pattern cannot be empty");
        }
        if bytes.iter().all(|byte| *byte == PatternByte::Any) {
            anyhow::bail!("AOB pattern must contain at least one readable byte");
        }
        Ok(Self {
            source: source.to_owned(),
            bytes,
        })
    }

    fn longest_anchor(&self) -> (usize, Vec<u8>) {
        let mut best = (0, Vec::new());
        let mut start = 0;
        while start < self.bytes.len() {
            if self.bytes[start] == PatternByte::Any {
                start += 1;
                continue;
            }
            let mut end = start;
            let mut exact = Vec::new();
            while let Some(PatternByte::Exact(value)) = self.bytes.get(end) {
                exact.push(*value);
                end += 1;
            }
            if exact.len() > best.1.len() {
                best = (start, exact);
            }
            start = end.max(start + 1);
        }
        best
    }

    pub(crate) fn matches_at(&self, bytes: &[u8], start: usize) -> bool {
        start
            .checked_add(self.bytes.len())
            .is_some_and(|end| end <= bytes.len())
            && self.bytes.iter().enumerate().all(|(index, expected)| {
                matches!(expected, PatternByte::Any)
                    || matches!(expected, PatternByte::Exact(value) if bytes[start + index] == *value)
            })
    }

    pub(crate) fn matches(&self, section: &ExecutableSection) -> Vec<usize> {
        if section.bytes.len() < self.bytes.len() {
            return Vec::new();
        }
        let (anchor_offset, anchor) = self.longest_anchor();
        let mut output = Vec::new();
        let mut cursor = 0;
        while cursor + anchor.len() <= section.bytes.len() {
            let Some(relative) = section.bytes[cursor..]
                .windows(anchor.len())
                .position(|window| window == anchor)
            else {
                break;
            };
            let anchor_start = cursor + relative;
            if anchor_start >= anchor_offset {
                let pattern_start = anchor_start - anchor_offset;
                if self.matches_at(&section.bytes, pattern_start) {
                    output.push(pattern_start);
                }
            }
            cursor = anchor_start + 1;
        }
        output
    }
}

#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedLocator {
    pub name: &'static str,
    pub target_rva: u32,
    pub raw_match_rvas: Vec<u32>,
}

#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedBootstrap {
    pub xe_decrypt_rva: u32,
    pub gnames_rva: u32,
    pub gobjects_array_rva: u32,
    pub xe_decrypt_match_rvas: Vec<u32>,
    pub gnames_match_rvas: Vec<u32>,
    pub gobjects_match_rvas: Vec<u32>,
}

pub fn capture_executable_sections(
    memory: &impl MemoryReader,
    module_base: u64,
) -> anyhow::Result<CapturedModule> {
    let headers = memory
        .read_bytes(module_base, 0x1000)
        .context("capture target module PE headers")?;
    if read_u16(&headers, 0) != Some(0x5A4D) {
        anyhow::bail!("target module has an invalid DOS signature");
    }
    let pe_offset = read_u32(&headers, 0x3C).context("target module lacks e_lfanew")? as usize;
    if read_u32(&headers, pe_offset) != Some(0x0000_4550) {
        anyhow::bail!("target module has an invalid NT signature");
    }
    let coff = pe_offset + 4;
    let section_count = read_u16(&headers, coff + 2).context("read PE section count")? as usize;
    let timestamp = read_u32(&headers, coff + 4).context("read PE timestamp")?;
    let optional_size =
        read_u16(&headers, coff + 16).context("read optional-header size")? as usize;
    let optional = coff + 20;
    let image_size = read_u32(&headers, optional + 0x38).context("read PE image size")?;
    if timestamp == 0 || image_size == 0 {
        anyhow::bail!(
            "target module identity is unusable: timestamp=0x{timestamp:08X}, image_size=0x{image_size:08X}"
        );
    }
    let section_table = optional + optional_size;
    let required_header = section_table
        .checked_add(section_count.saturating_mul(40))
        .context("PE section table overflow")?;
    if required_header > headers.len() {
        anyhow::bail!("target module section table extends beyond captured PE headers");
    }

    let mut sections = Vec::new();
    let mut writable_sections = Vec::new();
    for index in 0..section_count {
        let section = section_table + index * 40;
        let characteristics = read_u32(&headers, section + 36).context("read section flags")?;
        let executable = characteristics & IMAGE_SCN_MEM_EXECUTE != 0;
        let writable = characteristics & IMAGE_SCN_MEM_WRITE != 0;
        if !executable && !writable {
            continue;
        }
        let virtual_size = read_u32(&headers, section + 8).context("read section size")?;
        let rva = read_u32(&headers, section + 12).context("read section RVA")?;
        if rva == 0 || virtual_size == 0 {
            continue;
        }
        let end = rva
            .checked_add(virtual_size)
            .context("captured section range overflow")?;
        if end > image_size {
            anyhow::bail!(
                "captured section {} exceeds image size: RVA 0x{rva:08X}, size 0x{virtual_size:X}",
                section_name(&headers[section..section + 8])
            );
        }
        let requests = (0..virtual_size as usize)
            .step_by(SECTION_READ_CHUNK)
            .map(|offset| {
                (
                    module_base + rva as u64 + offset as u64,
                    SECTION_READ_CHUNK.min(virtual_size as usize - offset),
                )
            })
            .collect::<Vec<_>>();
        let chunks = memory.read_batch(&requests).with_context(|| {
            format!(
                "capture module section {} at RVA 0x{rva:08X}",
                section_name(&headers[section..section + 8])
            )
        })?;
        let mut bytes = Vec::with_capacity(virtual_size as usize);
        for chunk in chunks {
            bytes.extend_from_slice(&chunk);
        }
        if bytes.len() != virtual_size as usize {
            anyhow::bail!("captured executable section length changed during attach");
        }
        let name = section_name(&headers[section..section + 8]);
        if executable {
            sections.push(ExecutableSection {
                name: name.clone(),
                rva,
                bytes: bytes.clone(),
            });
        }
        if writable {
            writable_sections.push(WritableSection { name, rva, bytes });
        }
    }
    if sections.is_empty() {
        anyhow::bail!("target module contains no captured executable sections");
    }
    sections.sort_by_key(|section| section.rva);
    writable_sections.sort_by_key(|section| section.rva);
    Ok(CapturedModule {
        identity: ModuleIdentity {
            timestamp,
            image_size,
        },
        sections,
        writable_sections,
    })
}

/// Build the locator-facing module view from a reconstructed mapped PE image.
/// This avoids reading the executable sections a second time after pinned mode
/// has already captured the complete image for its SHA-256 identity gate.
pub fn captured_module_from_image(image: &[u8]) -> anyhow::Result<CapturedModule> {
    if read_u16(image, 0) != Some(0x5A4D) {
        anyhow::bail!("captured module image has an invalid DOS signature");
    }
    let pe_offset = read_u32(image, 0x3C).context("captured module image lacks e_lfanew")? as usize;
    if read_u32(image, pe_offset) != Some(0x0000_4550) {
        anyhow::bail!("captured module image has an invalid NT signature");
    }
    let coff = pe_offset + 4;
    let section_count = read_u16(image, coff + 2).context("read PE section count")? as usize;
    let timestamp = read_u32(image, coff + 4).context("read PE timestamp")?;
    let optional_size = read_u16(image, coff + 16).context("read optional-header size")? as usize;
    let optional = coff + 20;
    let image_size = read_u32(image, optional + 0x38).context("read PE image size")?;
    if timestamp == 0 || image_size == 0 || image.len() != image_size as usize {
        anyhow::bail!(
            "captured module image identity/length is unusable: timestamp=0x{timestamp:08X}, image_size=0x{image_size:08X}, captured=0x{:X}",
            image.len()
        );
    }
    let section_table = optional + optional_size;
    let required_header = section_table
        .checked_add(section_count.saturating_mul(40))
        .context("PE section table overflow")?;
    if required_header > image.len() {
        anyhow::bail!("captured module section table extends beyond the PE image");
    }

    let mut sections = Vec::new();
    let mut writable_sections = Vec::new();
    for index in 0..section_count {
        let section = section_table + index * 40;
        let characteristics = read_u32(image, section + 36).context("read section flags")?;
        let executable = characteristics & IMAGE_SCN_MEM_EXECUTE != 0;
        let writable = characteristics & IMAGE_SCN_MEM_WRITE != 0;
        if !executable && !writable {
            continue;
        }
        let virtual_size = read_u32(image, section + 8).context("read section size")?;
        let rva = read_u32(image, section + 12).context("read section RVA")?;
        if rva == 0 || virtual_size == 0 {
            continue;
        }
        let end = rva
            .checked_add(virtual_size)
            .filter(|end| *end <= image_size)
            .context("captured section range exceeds the mapped PE image")?;
        let bytes = image
            .get(rva as usize..end as usize)
            .context("captured section bytes are absent from the mapped PE image")?
            .to_vec();
        let name = section_name(&image[section..section + 8]);
        if executable {
            sections.push(ExecutableSection {
                name: name.clone(),
                rva,
                bytes: bytes.clone(),
            });
        }
        if writable {
            writable_sections.push(WritableSection { name, rva, bytes });
        }
    }
    if sections.is_empty() {
        anyhow::bail!("captured module image contains no executable sections");
    }
    sections.sort_by_key(|section| section.rva);
    writable_sections.sort_by_key(|section| section.rva);
    Ok(CapturedModule {
        identity: ModuleIdentity {
            timestamp,
            image_size,
        },
        sections,
        writable_sections,
    })
}

pub fn pattern_match_rvas(module: &CapturedModule, source: &str) -> anyhow::Result<Vec<u32>> {
    let pattern = AobPattern::parse(source)?;
    let mut matches = Vec::new();
    for section in &module.sections {
        for offset in pattern.matches(section) {
            if let Some(rva) = section.rva.checked_add(offset as u32) {
                matches.push(rva);
            }
        }
    }
    matches.sort_unstable();
    matches.dedup();
    Ok(matches)
}

/// Decode every site in an unordered pattern family and canonicalize sites by
/// their complete normalized instruction/target tuple. A site is enumeration
/// evidence only; callers must still apply live semantic validation and accept
/// exactly one candidate.
pub fn decode_pattern_candidates(
    module: &CapturedModule,
    pattern_family_id: &str,
    source: &str,
) -> anyhow::Result<DecodedCandidateCatalog> {
    if pattern_family_id.trim().is_empty() {
        anyhow::bail!("pattern family ID cannot be empty");
    }
    let pattern = AobPattern::parse(source)?;
    let mut raw_site_rvas = Vec::new();
    let mut candidates = BTreeSet::new();
    for section in &module.sections {
        for offset in pattern.matches(section) {
            let Some(site_rva) = section.rva.checked_add(offset as u32) else {
                continue;
            };
            raw_site_rvas.push(site_rva);
            let bytes = &section.bytes[offset..];
            let mut decoder =
                Decoder::with_ip(64, bytes, u64::from(site_rva), DecoderOptions::NONE);
            let decode_end = u64::from(site_rva).saturating_add(pattern.bytes.len() as u64);
            let mut instruction_codes = Vec::new();
            let mut normalized_instruction_bytes = Vec::new();
            let mut rip_relative_targets = Vec::new();
            let mut near_branch_targets = Vec::new();
            while decoder.can_decode() && decoder.ip() < decode_end && instruction_codes.len() < 64
            {
                let instruction = decoder.decode();
                if instruction.is_invalid() {
                    instruction_codes.clear();
                    break;
                }
                instruction_codes.push(instruction.code() as u32);
                let instruction_offset = usize::try_from(instruction.ip() - u64::from(site_rva))
                    .expect("decoded instruction offset fits usize");
                let instruction_end = instruction_offset.saturating_add(instruction.len());
                let mut normalized = bytes[instruction_offset..instruction_end].to_vec();
                let constants = decoder.get_constant_offsets(&instruction);
                if instruction.memory_base() == Register::RIP {
                    let target = instruction.ip_rel_memory_address();
                    rip_relative_targets.push(target);
                    let start = constants.displacement_offset();
                    let end = start.saturating_add(constants.displacement_size());
                    if end <= normalized.len() {
                        normalized[start..end].fill(0);
                    }
                }
                if matches!(
                    instruction.op0_kind(),
                    OpKind::NearBranch16 | OpKind::NearBranch32 | OpKind::NearBranch64
                ) {
                    let target = instruction.near_branch_target();
                    near_branch_targets.push(target);
                    let start = constants.immediate_offset();
                    let end = start.saturating_add(constants.immediate_size());
                    if end <= normalized.len() {
                        normalized[start..end].fill(0);
                    }
                }
                normalized_instruction_bytes.push(normalized);
            }
            if !instruction_codes.is_empty() {
                candidates.insert(DecodedPatternCandidate {
                    instruction_codes,
                    normalized_instruction_bytes,
                    rip_relative_targets,
                    near_branch_targets,
                });
            }
        }
    }
    raw_site_rvas.sort_unstable();
    raw_site_rvas.dedup();
    let candidates = candidates.into_iter().collect::<Vec<_>>();
    Ok(DecodedCandidateCatalog {
        pattern_family_id: pattern_family_id.into(),
        raw_site_count: raw_site_rvas.len().try_into().unwrap_or(u32::MAX),
        decoded_candidate_count: candidates.len().try_into().unwrap_or(u32::MAX),
        raw_site_rvas,
        candidates,
    })
}

pub fn decode_rip_relative_target(
    module: &CapturedModule,
    instruction_rva: u32,
    displacement_offset: usize,
    instruction_end_offset: usize,
) -> Option<u32> {
    let section = module.sections.iter().find(|section| {
        let end = section.rva.saturating_add(section.bytes.len() as u32);
        instruction_rva >= section.rva && instruction_rva < end
    })?;
    let offset = usize::try_from(instruction_rva.checked_sub(section.rva)?).ok()?;
    let displacement_start = offset.checked_add(displacement_offset)?;
    let displacement = i32::from_le_bytes(
        section
            .bytes
            .get(displacement_start..displacement_start + 4)?
            .try_into()
            .ok()?,
    );
    let instruction_end = section.rva as i64 + offset.checked_add(instruction_end_offset)? as i64;
    u32::try_from(instruction_end.checked_add(displacement as i64)?).ok()
}

#[cfg(test)]
pub fn resolve_locator(
    module: &CapturedModule,
    locator: LocatorDefinition,
) -> anyhow::Result<ResolvedLocator> {
    let pattern = AobPattern::parse(locator.pattern)
        .with_context(|| format!("parse {} locator pattern", locator.name))?;
    let mut raw_match_rvas = Vec::new();
    let mut valid_targets = Vec::new();
    for section in &module.sections {
        for offset in pattern.matches(section) {
            let raw_rva = section.rva.saturating_add(offset as u32);
            raw_match_rvas.push(raw_rva);
            if let Some(target) = extract_target(module, section, offset, locator.extraction)
                && target != 0
                && target < module.identity.image_size
            {
                valid_targets.push(target);
            }
        }
    }
    raw_match_rvas.sort_unstable();
    let raw_count = raw_match_rvas.len();
    let valid_count = valid_targets.len();
    if valid_count != 1 {
        anyhow::bail!(
            "{} locator failed: pattern `{}`; raw match count {}; valid target count {} (expected exactly one)",
            locator.name,
            pattern.source,
            raw_count,
            valid_count
        );
    }
    Ok(ResolvedLocator {
        name: locator.name,
        target_rva: valid_targets[0],
        raw_match_rvas,
    })
}

#[cfg(test)]
pub fn resolve_current_bootstrap(
    module: &CapturedModule,
    engine: &crate::engine::EngineDefinition,
) -> anyhow::Result<ResolvedBootstrap> {
    let xe_decrypt = resolve_locator(module, engine.xe_decrypt.locator)?;
    let gnames = resolve_locator(module, engine.gnames.locator)?;
    let gobjects = resolve_locator(module, engine.gobjects.locator)?;
    Ok(ResolvedBootstrap {
        xe_decrypt_rva: xe_decrypt.target_rva,
        gnames_rva: gnames.target_rva,
        gobjects_array_rva: gobjects.target_rva,
        xe_decrypt_match_rvas: xe_decrypt.raw_match_rvas,
        gnames_match_rvas: gnames.raw_match_rvas,
        gobjects_match_rvas: gobjects.raw_match_rvas,
    })
}

#[cfg(test)]
fn extract_target(
    module: &CapturedModule,
    section: &ExecutableSection,
    match_offset: usize,
    extraction: TargetExtraction,
) -> Option<u32> {
    match extraction {
        TargetExtraction::RipRelative32 {
            displacement_offset,
            instruction_end_offset,
        } => {
            let displacement_start = match_offset.checked_add(displacement_offset)?;
            let displacement = i32::from_le_bytes(
                section
                    .bytes
                    .get(displacement_start..displacement_start + 4)?
                    .try_into()
                    .ok()?,
            );
            let instruction_end =
                section.rva as i64 + match_offset.checked_add(instruction_end_offset)? as i64;
            u32::try_from(instruction_end.checked_add(displacement as i64)?).ok()
        }
        TargetExtraction::RelativeCallThenRipRelative32 {
            call_displacement_offset,
            call_instruction_end_offset,
            target_displacement_offset,
            target_instruction_end_offset,
        } => {
            let call_displacement_start = match_offset.checked_add(call_displacement_offset)?;
            let call_displacement = i32::from_le_bytes(
                section
                    .bytes
                    .get(call_displacement_start..call_displacement_start + 4)?
                    .try_into()
                    .ok()?,
            );
            let call_end =
                section.rva as i64 + match_offset.checked_add(call_instruction_end_offset)? as i64;
            let called_rva = u32::try_from(call_end.checked_add(call_displacement as i64)?).ok()?;
            let nested_end_rva = called_rva.checked_add(target_instruction_end_offset as u32)?;
            let called_section = module.sections.iter().find(|candidate| {
                let section_end = candidate.rva.saturating_add(candidate.bytes.len() as u32);
                called_rva >= candidate.rva && nested_end_rva <= section_end
            })?;
            let called_offset =
                usize::try_from(called_rva.checked_sub(called_section.rva)?).ok()?;
            let target_displacement_start =
                called_offset.checked_add(target_displacement_offset)?;
            let target_displacement = i32::from_le_bytes(
                called_section
                    .bytes
                    .get(target_displacement_start..target_displacement_start + 4)?
                    .try_into()
                    .ok()?,
            );
            u32::try_from((nested_end_rva as i64).checked_add(target_displacement as i64)?).ok()
        }
    }
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        bytes.get(offset..offset + 2)?.try_into().ok()?,
    ))
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

fn section_name(bytes: &[u8]) -> String {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn materialize(locator: LocatorDefinition, section_rva: u32, target_rva: u32) -> Vec<u8> {
        let pattern = AobPattern::parse(locator.pattern).unwrap();
        let mut bytes = pattern
            .bytes
            .iter()
            .map(|byte| match byte {
                PatternByte::Exact(value) => *value,
                PatternByte::Any => 0,
            })
            .collect::<Vec<_>>();
        let TargetExtraction::RipRelative32 {
            displacement_offset,
            instruction_end_offset,
        } = locator.extraction
        else {
            panic!("fixture materializer only supports direct RIP-relative locators");
        };
        let displacement = target_rva as i64 - (section_rva + instruction_end_offset as u32) as i64;
        bytes[displacement_offset..displacement_offset + 4]
            .copy_from_slice(&(displacement as i32).to_le_bytes());
        bytes
    }

    #[test]
    fn accepts_single_and_double_question_mark_wildcards_identically() {
        let one = AobPattern::parse("8B ? 81 F2").unwrap();
        let two = AobPattern::parse("8B ?? 81 F2").unwrap();
        assert_eq!(one.bytes, two.bytes);
        assert!(one.matches_at(&[0x8B, 0x44, 0x81, 0xF2], 0));
    }

    #[test]
    fn decoded_catalog_deduplicates_sites_by_complete_candidate() {
        let pattern = "48 8B 05 ? ? ? ?";
        let mut first = vec![0x48, 0x8B, 0x05, 0, 0, 0, 0];
        let mut second = first.clone();
        first[3..7].copy_from_slice(&(0x3000i32 - 0x1007).to_le_bytes());
        second[3..7].copy_from_slice(&(0x3000i32 - 0x1107).to_le_bytes());
        let mut bytes = vec![0x90; 0x107];
        bytes[..7].copy_from_slice(&first);
        bytes[0x100..0x107].copy_from_slice(&second);
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x5000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0x1000,
                bytes,
            }],
            writable_sections: Vec::new(),
        };

        let catalog = decode_pattern_candidates(&module, "fixture-rip-v1", pattern).unwrap();

        assert_eq!(catalog.raw_site_count, 2);
        assert_eq!(catalog.decoded_candidate_count, 1);
        assert_eq!(catalog.status(), DecodedCandidateStatus::Unique);
        assert_eq!(catalog.candidates[0].rip_relative_targets, vec![0x3000]);
    }

    #[test]
    fn decoded_catalog_never_selects_missing_or_ambiguous_candidates() {
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x8000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0x1000,
                bytes: vec![0x90; 32],
            }],
            writable_sections: Vec::new(),
        };
        let missing = decode_pattern_candidates(&module, "fixture-v1", "CC").unwrap();
        assert_eq!(missing.status(), DecodedCandidateStatus::Missing);
        assert!(missing.selected().is_none());

        let mut bytes = Vec::new();
        for target in [0x3000i32, 0x4000] {
            let instruction_rva = 0x1000 + bytes.len() as i32;
            bytes.extend_from_slice(&[0x48, 0x8B, 0x05]);
            bytes.extend_from_slice(&(target - instruction_rva - 7).to_le_bytes());
        }
        let ambiguous_module = CapturedModule {
            sections: vec![ExecutableSection {
                bytes,
                ..module.sections[0].clone()
            }],
            ..module
        };
        let ambiguous =
            decode_pattern_candidates(&ambiguous_module, "fixture-v1", "48 8B 05 ? ? ? ?").unwrap();
        assert_eq!(ambiguous.status(), DecodedCandidateStatus::Ambiguous);
        assert!(ambiguous.selected().is_none());
    }

    #[test]
    fn decoded_catalog_keeps_distinct_key_immediates_ambiguous() {
        let mut bytes = vec![0xB8];
        bytes.extend_from_slice(&0x1122_3344u32.to_le_bytes());
        bytes.push(0xB8);
        bytes.extend_from_slice(&0x5566_7788u32.to_le_bytes());
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x8000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0x1000,
                bytes,
            }],
            writable_sections: Vec::new(),
        };

        let catalog = decode_pattern_candidates(&module, "fixture-key-v1", "B8 ? ? ? ?").unwrap();

        assert_eq!(catalog.raw_site_count, 2);
        assert_eq!(catalog.decoded_candidate_count, 2);
        assert_eq!(catalog.status(), DecodedCandidateStatus::Ambiguous);
        assert!(catalog.selected().is_none());
    }

    #[test]
    fn current_build_fixture_resolves_all_three_embedded_locators() {
        let engine = crate::engine::current_engine();
        let code_rva = 0x0027_F4BC;
        let mut common = materialize(engine.xe_decrypt.locator, code_rva, 0x10CF_1828);
        let TargetExtraction::RipRelative32 {
            displacement_offset,
            instruction_end_offset,
        } = engine.gobjects.locator.extraction
        else {
            panic!("GObjects locator must be direct RIP-relative");
        };
        let displacement = 0x1266_EF70i64 - (code_rva + instruction_end_offset as u32) as i64;
        common[displacement_offset..displacement_offset + 4]
            .copy_from_slice(&(displacement as i32).to_le_bytes());
        let names_rva = 0x0034_2BAD;
        let helper_rva = 0x02C2_DA20;
        let pattern = AobPattern::parse(engine.gnames.locator.pattern).unwrap();
        let mut names = pattern
            .bytes
            .iter()
            .map(|byte| match byte {
                PatternByte::Exact(value) => *value,
                PatternByte::Any => 0,
            })
            .collect::<Vec<_>>();
        let TargetExtraction::RelativeCallThenRipRelative32 {
            call_displacement_offset,
            call_instruction_end_offset,
            target_displacement_offset,
            target_instruction_end_offset,
        } = engine.gnames.locator.extraction
        else {
            panic!("current GNames locator must follow its consumer call");
        };
        let call_displacement =
            helper_rva as i64 - (names_rva + call_instruction_end_offset as u32) as i64;
        names[call_displacement_offset..call_displacement_offset + 4]
            .copy_from_slice(&(call_displacement as i32).to_le_bytes());
        let mut helper = vec![0u8; target_instruction_end_offset + 4];
        let target_displacement =
            0x1293_7030i64 - (helper_rva + target_instruction_end_offset as u32) as i64;
        helper[target_displacement_offset..target_displacement_offset + 4]
            .copy_from_slice(&(target_displacement as i32).to_le_bytes());
        let module = CapturedModule {
            identity: engine.evidenced_module,
            writable_sections: vec![],
            sections: vec![
                ExecutableSection {
                    name: ".text-a".into(),
                    rva: code_rva,
                    bytes: common,
                },
                ExecutableSection {
                    name: ".text-b".into(),
                    rva: names_rva,
                    bytes: names,
                },
                ExecutableSection {
                    name: ".text-c".into(),
                    rva: helper_rva,
                    bytes: helper,
                },
            ],
        };

        assert_eq!(
            resolve_current_bootstrap(&module, &engine).unwrap(),
            ResolvedBootstrap {
                xe_decrypt_rva: 0x10CF_1828,
                gnames_rva: 0x1293_7030,
                gobjects_array_rva: 0x1266_EF70,
                xe_decrypt_match_rvas: vec![code_rva],
                gnames_match_rvas: vec![names_rva],
                gobjects_match_rvas: vec![code_rva],
            }
        );
    }

    #[test]
    fn zero_and_multiple_targets_report_actionable_counts() {
        let locator = LocatorDefinition {
            name: "Fixture",
            pattern: "48 8B 05 ?? ?? ?? ??",
            extraction: TargetExtraction::RipRelative32 {
                displacement_offset: 3,
                instruction_end_offset: 7,
            },
        };
        let empty = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x10_000,
            },
            writable_sections: vec![],
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0x1000,
                bytes: vec![0x90; 32],
            }],
        };
        let error = resolve_locator(&empty, locator).unwrap_err().to_string();
        assert!(error.contains("Fixture locator failed"));
        assert!(error.contains("raw match count 0"));
        assert!(error.contains("valid target count 0"));

        let first = materialize(locator, 0x1000, 0x4000);
        let second = materialize(locator, 0x2000, 0x5000);
        let multiple = CapturedModule {
            identity: empty.identity,
            writable_sections: vec![],
            sections: vec![
                ExecutableSection {
                    name: ".one".into(),
                    rva: 0x1000,
                    bytes: first,
                },
                ExecutableSection {
                    name: ".two".into(),
                    rva: 0x2000,
                    bytes: second,
                },
            ],
        };
        let error = resolve_locator(&multiple, locator).unwrap_err().to_string();
        assert!(error.contains("raw match count 2"));
        assert!(error.contains("valid target count 2"));
    }

    #[test]
    fn multiple_matches_are_rejected_even_when_they_extract_the_same_target() {
        let locator = LocatorDefinition {
            name: "Fixture",
            pattern: "48 8B 05 ?? ?? ?? ??",
            extraction: TargetExtraction::RipRelative32 {
                displacement_offset: 3,
                instruction_end_offset: 7,
            },
        };
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x10_000,
            },
            writable_sections: vec![],
            sections: vec![
                ExecutableSection {
                    name: ".one".into(),
                    rva: 0x1000,
                    bytes: materialize(locator, 0x1000, 0x4000),
                },
                ExecutableSection {
                    name: ".two".into(),
                    rva: 0x2000,
                    bytes: materialize(locator, 0x2000, 0x4000),
                },
            ],
        };
        let error = resolve_locator(&module, locator).unwrap_err().to_string();
        assert!(error.contains("raw match count 2"));
        assert!(error.contains("valid target count 2"));
    }
}
