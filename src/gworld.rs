#[cfg(test)]
use crate::bootstrap::CapturedModule;
use crate::bootstrap::WritableSection;
use crate::decrypt::PointerDecrypt;
use crate::objects::ObjectSnapshot;
use crate::sdk_snapshot::{
    DiscoveryDebugCandidate, DiscoveryDebugPointerStep, DiscoveryReference, LiveAddress,
    RuntimeOffsetId, RuntimePointerRecipe, StorageRva,
};
use anyhow::Context;
#[cfg(test)]
use std::collections::BTreeSet;
use std::collections::{BTreeMap, HashSet};

const ENGINE_WORLD_CLASS: &str = "/Script/Engine.World";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GWorldDiscovery {
    pub storage_rva: StorageRva,
    pub world_address: LiveAddress,
    pub world_object_count: u32,
    pub candidates_examined: u32,
    pub pattern_match_count: u32,
    pub decoded_pattern_target_count: u32,
    pub pointer_recipe: RuntimePointerRecipe,
    pub debug_candidates: Vec<DiscoveryDebugCandidate>,
}

#[derive(Debug)]
pub(crate) struct GWorldSelectionFailure {
    accounting: crate::sdk_snapshot::CandidateAccounting,
    diagnostic: String,
    debug_candidates: Vec<DiscoveryDebugCandidate>,
}

impl GWorldSelectionFailure {
    pub(crate) fn accounting(&self) -> &crate::sdk_snapshot::CandidateAccounting {
        &self.accounting
    }

    pub(crate) fn diagnostic(&self) -> &str {
        &self.diagnostic
    }

    pub(crate) fn debug_candidates(&self) -> &[DiscoveryDebugCandidate] {
        &self.debug_candidates
    }
}

impl std::fmt::Display for GWorldSelectionFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.diagnostic)
    }
}

impl std::error::Error for GWorldSelectionFailure {}

fn world_objects(objects: &ObjectSnapshot) -> anyhow::Result<HashSet<u64>> {
    let world_class = objects
        .objects
        .iter()
        .find(|object| objects.full_name(object) == ENGINE_WORLD_CLASS)
        .ok_or_else(|| {
            anyhow::anyhow!("SDK GObjects Walk does not contain {ENGINE_WORLD_CLASS}")
        })?;
    let worlds = objects
        .objects
        .iter()
        .filter(|object| object.class_ptr == world_class.addr)
        .map(|object| object.addr)
        .collect::<HashSet<_>>();
    if worlds.is_empty() {
        anyhow::bail!("SDK GObjects Walk contains no live {ENGINE_WORLD_CLASS} instances");
    }
    Ok(worlds)
}

#[cfg(test)]
fn decoded_worlds(
    raw: u64,
    decrypt: &impl PointerDecrypt,
    worlds: &HashSet<u64>,
) -> Vec<(u64, RuntimePointerRecipe)> {
    let mut candidates = BTreeSet::new();
    if worlds.contains(&raw) {
        candidates.insert((raw, RuntimePointerRecipe::Raw));
    }
    let decoded = decrypt.decrypt_ptr(raw);
    if decoded != raw && worlds.contains(&decoded) {
        candidates.insert((decoded, RuntimePointerRecipe::CurrentInvocationXe));
    }
    candidates.into_iter().collect()
}

fn section_qword(sections: &[WritableSection], rva: u32) -> Option<u64> {
    sections.iter().find_map(|section| {
        let offset = usize::try_from(rva.checked_sub(section.rva)?).ok()?;
        Some(u64::from_le_bytes(
            section.bytes.get(offset..offset + 8)?.try_into().ok()?,
        ))
    })
}

fn catalog_storage_qword(
    memory: &impl crate::memory::MemoryReader,
    module_base: u64,
    sections: &[WritableSection],
    rva: u32,
) -> anyhow::Result<u64> {
    if let Some(raw) = section_qword(sections, rva) {
        return Ok(raw);
    }
    let address = module_base
        .checked_add(u64::from(rva))
        .context("catalog GWorld storage address overflow")?;
    memory
        .read_u64(address)
        .with_context(|| format!("read catalog-authorized GWorld storage at 0x{address:016X}"))
}

/// Finds GWorld from the union of two reproducible current-invocation sources:
/// decoded direct-store pattern targets and the bounded writable-image scan.
/// Both sources are only candidate enumerators; exact retained World identity
/// decides viability, and more than one viable storage remains ambiguous.
#[cfg(test)]
pub fn discover(
    objects: &ObjectSnapshot,
    decrypt: &impl PointerDecrypt,
    sections: &[WritableSection],
    module: Option<&CapturedModule>,
) -> anyhow::Result<GWorldDiscovery> {
    let worlds = world_objects(objects).map_err(|error| GWorldSelectionFailure {
        accounting: crate::sdk_snapshot::CandidateAccounting {
            examined: 0,
            viable: 0,
            accepted: 0,
        },
        diagnostic: format!("identify exact retained World instances: {error:#}"),
        debug_candidates: Vec::new(),
    })?;
    let mut candidates = BTreeMap::<(u32, RuntimePointerRecipe), u64>::new();
    let mut candidates_examined = 0u32;
    let mut pattern_match_count = 0u32;
    let mut pattern_targets = BTreeSet::new();

    if let Some(module) = module {
        let matches =
            crate::bootstrap::pattern_match_rvas(module, crate::bootstrap::GWORLD_STORE_PATTERN)?;
        pattern_match_count = matches.len().try_into().unwrap_or(u32::MAX);
        for match_rva in matches {
            for store_offset in [0u32, 0x21] {
                let Some(instruction_rva) = match_rva.checked_add(store_offset) else {
                    continue;
                };
                let Some(target) =
                    crate::bootstrap::decode_rip_relative_target(module, instruction_rva, 3, 7)
                else {
                    continue;
                };
                if target < module.identity.image_size {
                    pattern_targets.insert(target);
                }
            }
        }
        for target in &pattern_targets {
            candidates_examined = candidates_examined.saturating_add(1);
            let Some(raw) = section_qword(sections, *target) else {
                continue;
            };
            for (world, recipe) in decoded_worlds(raw, decrypt, &worlds) {
                candidates.insert((*target, recipe), world);
            }
        }
    }

    for section in sections {
        let first_aligned = (8 - section.rva as usize % 8) % 8;
        for offset in (first_aligned..section.bytes.len().saturating_sub(7)).step_by(8) {
            candidates_examined = candidates_examined.saturating_add(1);
            let raw = u64::from_le_bytes(
                section.bytes[offset..offset + 8]
                    .try_into()
                    .expect("bounded qword slice"),
            );
            if raw == 0 {
                continue;
            }
            let rva = section
                .rva
                .checked_add(offset as u32)
                .context("GWorld candidate RVA overflow")?;
            for (world, recipe) in decoded_worlds(raw, decrypt, &worlds) {
                candidates.insert((rva, recipe), world);
            }
        }
    }

    if candidates.len() != 1 {
        let evidence = candidates
            .iter()
            .take(8)
            .map(|((rva, recipe), world)| format!("RVA 0x{rva:08X} ({recipe:?}) -> 0x{world:016X}"))
            .collect::<Vec<_>>();
        anyhow::bail!(
            "SDK-anchored GWorld discovery found {} validated writable-image storages (expected exactly one); live World objects={}; pattern matches={}; decoded pattern targets={}; candidates={}",
            candidates.len(),
            worlds.len(),
            pattern_match_count,
            pattern_targets.len(),
            if evidence.is_empty() {
                "none".into()
            } else {
                evidence.join(", ")
            }
        );
    }
    let (&(rva, pointer_recipe), &world_address) =
        candidates.first_key_value().expect("one candidate");
    Ok(GWorldDiscovery {
        storage_rva: StorageRva::new(rva),
        world_address: LiveAddress::new(world_address),
        world_object_count: worlds.len().try_into().unwrap_or(u32::MAX),
        candidates_examined,
        pattern_match_count,
        decoded_pattern_target_count: pattern_targets.len().try_into().unwrap_or(u32::MAX),
        pointer_recipe,
        debug_candidates: Vec::new(),
    })
}

/// Catalog-only GWorld selection for production capture.  The closed direct
/// store decoder exposes every RIP-relative target; retained exact World
/// identity after one current-invocation Xe transition determines viability.
/// Raw values remain diagnostic evidence, never a production UWORLD recipe.
/// A writable scan is intentionally not a fallback on this route. When bulk
/// writable-section capture is explicitly skipped, only the decoded eight-byte
/// storage candidates are read through the live memory transport.
pub(crate) fn discover_from_catalog(
    memory: &impl crate::memory::MemoryReader,
    module_base: u64,
    objects: &ObjectSnapshot,
    decrypt: &impl PointerDecrypt,
    sections: &[WritableSection],
    catalog: &crate::pattern_catalog::DecodedPatternCatalog,
) -> Result<GWorldDiscovery, GWorldSelectionFailure> {
    use crate::pattern_catalog::PatternTargetKind;

    let worlds = world_objects(objects).map_err(|error| GWorldSelectionFailure {
        accounting: crate::sdk_snapshot::CandidateAccounting {
            examined: 0,
            viable: 0,
            accepted: 0,
        },
        diagnostic: format!("identify exact retained World instances: {error:#}"),
        debug_candidates: Vec::new(),
    })?;
    let targets = catalog.rip_relative_targets(PatternTargetKind::GWorld);
    let raw_sites = catalog.raw_site_count(PatternTargetKind::GWorld);
    if targets.is_empty() {
        return Err(GWorldSelectionFailure {
            accounting: crate::sdk_snapshot::CandidateAccounting {
                examined: 0,
                viable: 0,
                accepted: 0,
            },
            diagnostic: "validated GWorld catalog alternatives decoded no direct-store targets"
                .into(),
            debug_candidates: Vec::new(),
        });
    }
    let mut candidates = BTreeMap::<(u32, RuntimePointerRecipe), u64>::new();
    let mut debug_candidates = Vec::with_capacity(targets.len());
    for (candidate_index, target) in targets.iter().enumerate() {
        let raw = match catalog_storage_qword(memory, module_base, sections, *target) {
            Ok(raw) => raw,
            Err(error) => {
                debug_candidates.push(DiscoveryDebugCandidate {
                discovery: DiscoveryReference::Runtime(RuntimeOffsetId::GWorld),
                candidate_index: candidate_index.try_into().unwrap_or(u32::MAX),
                storage_rva: Some(*target),
                steps: vec![DiscoveryDebugPointerStep {
                    label: "Module::GWorld storage".into(),
                    member_offset: None,
                    raw_values: Vec::new(),
                    raw_decoded_values: Vec::new(),
                    xe_decoded_values: Vec::new(),
                    selected_recipe: None,
                    selected_values: Vec::new(),
                }],
                accepted: false,
                rejection_predicates: vec![format!(
                    "catalog-decoded storage was not captured and its bounded live read failed: {error:#}"
                )],
            });
                continue;
            }
        };
        let xe_decoded = decrypt.decrypt_ptr(raw);
        let raw_is_world = worlds.contains(&raw);
        let xe_is_world = xe_decoded != raw && worlds.contains(&xe_decoded);
        if xe_is_world && !raw_is_world {
            candidates.insert(
                (*target, RuntimePointerRecipe::CurrentInvocationXe),
                xe_decoded,
            );
        }
        let (selected_value, pointer_recipe) = match (raw_is_world, xe_is_world) {
            (false, true) => (
                Some(xe_decoded),
                Some(RuntimePointerRecipe::CurrentInvocationXe),
            ),
            _ => (None, None),
        };
        let mut rejection_predicates = Vec::new();
        if !raw_is_world {
            rejection_predicates
                .push("raw value is not an exact retained World identity (diagnostic)".into());
        }
        if !xe_is_world {
            rejection_predicates
                .push("Xe-decoded value is not an exact retained World identity".into());
        }
        if raw_is_world {
            rejection_predicates.push(
                "raw value resolved to a World identity, but production UWORLD requires an unambiguous Xe transition"
                    .into(),
            );
        }
        if raw_is_world && xe_is_world {
            rejection_predicates.push(
                "raw and Xe decoding resolve distinct exact World identities at one storage".into(),
            );
        }
        debug_candidates.push(DiscoveryDebugCandidate {
            discovery: DiscoveryReference::Runtime(RuntimeOffsetId::GWorld),
            candidate_index: candidate_index.try_into().unwrap_or(u32::MAX),
            storage_rva: Some(*target),
            steps: vec![DiscoveryDebugPointerStep {
                label: "Module::GWorld storage".into(),
                member_offset: None,
                raw_values: vec![raw],
                raw_decoded_values: vec![raw],
                xe_decoded_values: vec![xe_decoded],
                selected_recipe: pointer_recipe,
                selected_values: selected_value.into_iter().collect(),
            }],
            accepted: false,
            rejection_predicates,
        });
    }
    if candidates.len() != 1 {
        if candidates.len() > 1 {
            for candidate in &mut debug_candidates {
                if candidate
                    .steps
                    .iter()
                    .any(|step| !step.selected_values.is_empty())
                {
                    candidate.rejection_predicates.push(
                        "another storage or decoding candidate also passed exact World identity"
                            .into(),
                    );
                }
            }
        }
        return Err(GWorldSelectionFailure {
            accounting: crate::sdk_snapshot::CandidateAccounting {
                examined: targets.len().try_into().unwrap_or(u32::MAX),
                viable: candidates.len().try_into().unwrap_or(u32::MAX),
                accepted: 0,
            },
            diagnostic: format!(
                "catalog-authorized GWorld direct stores produced {} viable World storages (expected one; raw sites={}, decoded targets={}, exact World objects={})",
                candidates.len(),
                raw_sites,
                targets.len(),
                worlds.len(),
            ),
            debug_candidates,
        });
    }
    let (&(rva, pointer_recipe), &world_address) =
        candidates.first_key_value().expect("one candidate");
    if let Some(candidate) = debug_candidates.iter_mut().find(|candidate| {
        candidate.storage_rva == Some(rva)
            && candidate.steps.first().is_some_and(|step| {
                step.selected_recipe == Some(pointer_recipe)
                    && step.selected_values == [world_address]
            })
    }) {
        candidate.accepted = true;
        candidate.rejection_predicates.clear();
    }
    Ok(GWorldDiscovery {
        storage_rva: StorageRva::new(rva),
        world_address: LiveAddress::new(world_address),
        world_object_count: worlds.len().try_into().unwrap_or(u32::MAX),
        candidates_examined: targets.len().try_into().unwrap_or(u32::MAX),
        pattern_match_count: raw_sites,
        decoded_pattern_target_count: targets.len().try_into().unwrap_or(u32::MAX),
        pointer_recipe,
        debug_candidates,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bootstrap::ExecutableSection;
    use crate::engine::ModuleIdentity;
    use crate::memory::MemoryReader;
    use crate::objects::{ObjectInfo, ObjectSnapshot};
    use crate::pattern_catalog::{
        PatternCatalog, PatternDecoderKind, PatternEntry, PatternTargetKind,
    };

    struct IdentityDecrypt;

    impl PointerDecrypt for IdentityDecrypt {
        fn decrypt_ptr(&self, value: u64) -> u64 {
            value
        }
    }

    struct XorDecrypt;

    impl PointerDecrypt for XorDecrypt {
        fn decrypt_ptr(&self, value: u64) -> u64 {
            value ^ 0xA5A5_5A5A
        }
    }

    #[derive(Default)]
    struct SparseMemory(BTreeMap<u64, u8>);

    impl SparseMemory {
        fn write_u64(&mut self, address: u64, value: u64) {
            for (offset, byte) in value.to_le_bytes().into_iter().enumerate() {
                self.0.insert(address + offset as u64, byte);
            }
        }
    }

    impl MemoryReader for SparseMemory {
        fn read_bytes(&self, address: u64, size: usize) -> anyhow::Result<Vec<u8>> {
            (0..size)
                .map(|offset| {
                    self.0
                        .get(&(address + offset as u64))
                        .copied()
                        .ok_or_else(|| anyhow::anyhow!("unreadable test address"))
                })
                .collect()
        }
    }

    fn object(addr: u64, class_ptr: u64, name: &str, outer_ptr: u64) -> ObjectInfo {
        ObjectInfo {
            addr,
            index: addr as i32,
            class_ptr,
            name: name.into(),
            outer_ptr,
            field_next: 0,
        }
    }

    fn objects() -> ObjectSnapshot {
        let package = object(0x1000, 0, "/Script/Engine", 0);
        let class_class = object(0x2000, 0, "Class", 0x1000);
        let world_class = object(0x3000, 0x2000, "World", 0x1000);
        let world = object(0x4000, 0x3000, "TestMap", 0);
        ObjectSnapshot::from_objects(vec![package, class_class, world_class, world])
    }

    #[test]
    fn sdk_world_identity_finds_unique_writable_storage_without_a_signature() {
        let mut bytes = vec![0u8; 0x40];
        bytes[0x18..0x20].copy_from_slice(&0x4000u64.to_le_bytes());
        let section = WritableSection {
            name: ".data".into(),
            rva: 0x5000,
            bytes,
        };

        assert_eq!(
            discover(&objects(), &IdentityDecrypt, &[section], None).unwrap(),
            GWorldDiscovery {
                storage_rva: StorageRva::new(0x5018),
                world_address: LiveAddress::new(0x4000),
                world_object_count: 1,
                candidates_examined: 8,
                pattern_match_count: 0,
                decoded_pattern_target_count: 0,
                pointer_recipe: RuntimePointerRecipe::Raw,
                debug_candidates: Vec::new(),
            }
        );
    }

    fn materialized_store_pattern(match_rva: u32, target_rva: u32) -> Vec<u8> {
        let pattern =
            crate::bootstrap::AobPattern::parse(crate::bootstrap::GWORLD_STORE_PATTERN).unwrap();
        let mut bytes = pattern
            .bytes
            .iter()
            .map(|byte| match byte {
                crate::bootstrap::PatternByte::Exact(value) => *value,
                crate::bootstrap::PatternByte::Any => 0,
            })
            .collect::<Vec<_>>();
        for store_offset in [0usize, 0x21] {
            let displacement = target_rva as i64 - (match_rva as i64 + store_offset as i64 + 7);
            bytes[store_offset + 3..store_offset + 7]
                .copy_from_slice(&(displacement as i32).to_le_bytes());
        }
        bytes
    }

    #[test]
    fn duplicate_pattern_sites_for_one_storage_do_not_create_ambiguity() {
        let first_rva = 0x1000;
        let second_rva = 0x1100;
        let target_rva = 0x5018;
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x10_000,
            },
            sections: vec![
                ExecutableSection {
                    name: ".one".into(),
                    rva: first_rva,
                    bytes: materialized_store_pattern(first_rva, target_rva),
                },
                ExecutableSection {
                    name: ".two".into(),
                    rva: second_rva,
                    bytes: materialized_store_pattern(second_rva, target_rva),
                },
            ],
            writable_sections: vec![],
        };
        let mut bytes = vec![0u8; 0x40];
        bytes[0x18..0x20].copy_from_slice(&0x4000u64.to_le_bytes());
        let section = WritableSection {
            name: ".data".into(),
            rva: 0x5000,
            bytes,
        };

        let result = discover(&objects(), &IdentityDecrypt, &[section], Some(&module)).unwrap();
        assert_eq!(result.storage_rva.get(), target_rva);
        assert_eq!(result.pattern_match_count, 2);
        assert_eq!(result.decoded_pattern_target_count, 1);
    }

    #[test]
    fn missing_or_ambiguous_world_storage_fails_closed() {
        let empty = WritableSection {
            name: ".data".into(),
            rva: 0x5000,
            bytes: vec![0; 0x40],
        };
        assert!(discover(&objects(), &IdentityDecrypt, &[empty], None).is_err());

        let mut bytes = vec![0u8; 0x40];
        bytes[0x08..0x10].copy_from_slice(&0x4000u64.to_le_bytes());
        bytes[0x18..0x20].copy_from_slice(&0x4000u64.to_le_bytes());
        let ambiguous = WritableSection {
            name: ".data".into(),
            rva: 0x5000,
            bytes,
        };
        assert!(discover(&objects(), &IdentityDecrypt, &[ambiguous], None).is_err());
    }

    #[test]
    fn catalog_route_uses_only_authorized_direct_store_targets_without_writable_fallback() {
        let instruction_rva = 0x100u32;
        let target_rva = 0x5008u32;
        let mut instruction = vec![0x48, 0x89, 0x05, 0, 0, 0, 0, 0xC3];
        let displacement = target_rva as i64 - (instruction_rva + 7) as i64;
        instruction[3..7].copy_from_slice(&(displacement as i32).to_le_bytes());
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x10_000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: instruction_rva,
                bytes: instruction.clone(),
            }],
            writable_sections: Vec::new(),
        };
        let catalog = PatternCatalog {
            schema_version: crate::pattern_catalog::PATTERN_CATALOG_SCHEMA_VERSION,
            patterns: vec![PatternEntry {
                id: "world-direct-store".into(),
                target: PatternTargetKind::GWorld,
                aob: "48 89 05 ?? ?? ?? ?? C3".into(),
                decoder: PatternDecoderKind::GWorldDirectStoreV1,
                max_matches: 1,
            }],
        }
        .validate()
        .unwrap()
        .decode_all(&module)
        .unwrap();
        let mut bytes = vec![0u8; 0x40];
        // The catalog-authorized slot and a plausible unlisted slot both
        // contain retained World pointers.  Only the direct-store target is
        // admissible on the production path.
        let encrypted_world = 0x4000u64 ^ 0xA5A5_5A5A;
        bytes[0x08..0x10].copy_from_slice(&encrypted_world.to_le_bytes());
        bytes[0x18..0x20].copy_from_slice(&0x4000u64.to_le_bytes());
        let section = WritableSection {
            name: ".data".into(),
            rva: 0x5000,
            bytes,
        };

        let discovery = discover_from_catalog(
            &SparseMemory::default(),
            0,
            &objects(),
            &XorDecrypt,
            &[section],
            &catalog,
        )
        .unwrap();
        assert_eq!(discovery.storage_rva.get(), target_rva);
        assert_eq!(
            discovery.pointer_recipe,
            RuntimePointerRecipe::CurrentInvocationXe
        );
        assert_eq!(discovery.candidates_examined, 1);
        assert_eq!(discovery.debug_candidates.len(), 1);
        assert_eq!(discovery.debug_candidates[0].storage_rva, Some(target_rva));
        assert_eq!(
            discovery.debug_candidates[0].steps[0].raw_values,
            [encrypted_world]
        );
        assert_eq!(
            discovery.debug_candidates[0].steps[0].xe_decoded_values,
            [0x4000]
        );
        assert!(discovery.debug_candidates[0].accepted);
        assert!(
            discovery.debug_candidates[0]
                .rejection_predicates
                .is_empty()
        );

        let mut raw_world_bytes = vec![0u8; 0x40];
        raw_world_bytes[0x08..0x10].copy_from_slice(&0x4000u64.to_le_bytes());
        let raw_world = discover_from_catalog(
            &SparseMemory::default(),
            0,
            &objects(),
            &XorDecrypt,
            &[WritableSection {
                name: ".data".into(),
                rva: 0x5000,
                bytes: raw_world_bytes,
            }],
            &catalog,
        )
        .expect_err("a raw World pointer cannot satisfy encrypted UWORLD authority");
        assert_eq!(raw_world.accounting().viable, 0);
        assert!(
            raw_world.debug_candidates()[0]
                .rejection_predicates
                .iter()
                .any(|reason| reason.contains("requires an unambiguous Xe transition"))
        );

        let missing_section = WritableSection {
            name: ".data".into(),
            rva: 0x5000,
            bytes: vec![0u8; 0x40],
        };
        let error = discover_from_catalog(
            &SparseMemory::default(),
            0,
            &objects(),
            &XorDecrypt,
            &[missing_section],
            &catalog,
        )
        .expect_err("an authorized store without a retained World must fail closed");
        let failure = error;
        assert_eq!(failure.accounting().examined, 1);
        assert_eq!(failure.accounting().viable, 0);
        assert_eq!(failure.accounting().accepted, 0);
        assert_eq!(failure.debug_candidates().len(), 1);
        assert_eq!(failure.debug_candidates()[0].steps[0].raw_values, [0]);
        assert!(!failure.debug_candidates()[0].accepted);
        assert_eq!(failure.debug_candidates()[0].rejection_predicates.len(), 2);

        let second_instruction_rva = 0x120u32;
        let second_target_rva = 0x5018u32;
        let mut second_instruction = vec![0x48, 0x89, 0x05, 0, 0, 0, 0, 0xC3];
        let second_displacement = second_target_rva as i64 - (second_instruction_rva + 7) as i64;
        second_instruction[3..7].copy_from_slice(&(second_displacement as i32).to_le_bytes());
        let mut two_sites = vec![0x90; 0x28];
        two_sites[..instruction.len()].copy_from_slice(&instruction);
        two_sites[0x20..0x20 + second_instruction.len()].copy_from_slice(&second_instruction);
        let two_site_module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x10_000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: instruction_rva,
                bytes: two_sites,
            }],
            writable_sections: Vec::new(),
        };
        let two_site_catalog = PatternCatalog {
            schema_version: crate::pattern_catalog::PATTERN_CATALOG_SCHEMA_VERSION,
            patterns: vec![PatternEntry {
                id: "two-world-direct-stores".into(),
                target: PatternTargetKind::GWorld,
                aob: "48 89 05 ?? ?? ?? ?? C3".into(),
                decoder: PatternDecoderKind::GWorldDirectStoreV1,
                max_matches: 2,
            }],
        }
        .validate()
        .unwrap()
        .decode_all(&two_site_module)
        .unwrap();
        let mut two_world_slots = vec![0u8; 0x40];
        two_world_slots[0x08..0x10].copy_from_slice(&encrypted_world.to_le_bytes());
        two_world_slots[0x18..0x20].copy_from_slice(&encrypted_world.to_le_bytes());
        let error = discover_from_catalog(
            &SparseMemory::default(),
            0,
            &objects(),
            &XorDecrypt,
            &[WritableSection {
                name: ".data".into(),
                rva: 0x5000,
                bytes: two_world_slots,
            }],
            &two_site_catalog,
        )
        .expect_err("two distinct authorized World stores must remain ambiguous");
        assert_eq!(error.accounting().examined, 2);
        assert_eq!(error.accounting().viable, 2);
        assert_eq!(error.accounting().accepted, 0);
        assert_eq!(error.debug_candidates().len(), 2);
        assert!(error.debug_candidates().iter().all(|candidate| {
            !candidate.accepted
                && candidate
                    .rejection_predicates
                    .iter()
                    .any(|reason| reason.contains("another storage"))
        }));
    }

    #[test]
    fn catalog_route_reads_only_authorized_store_when_bulk_data_capture_is_skipped() {
        let module_base = 0x0001_4000_0000_u64;
        let instruction_rva = 0x100u32;
        let target_rva = 0x5008u32;
        let mut instruction = vec![0x48, 0x89, 0x05, 0, 0, 0, 0, 0xC3];
        let displacement = target_rva as i64 - (instruction_rva + 7) as i64;
        instruction[3..7].copy_from_slice(&(displacement as i32).to_le_bytes());
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x10_000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: instruction_rva,
                bytes: instruction,
            }],
            writable_sections: Vec::new(),
        };
        let catalog = PatternCatalog {
            schema_version: crate::pattern_catalog::PATTERN_CATALOG_SCHEMA_VERSION,
            patterns: vec![PatternEntry {
                id: "world-direct-store".into(),
                target: PatternTargetKind::GWorld,
                aob: "48 89 05 ?? ?? ?? ?? C3".into(),
                decoder: PatternDecoderKind::GWorldDirectStoreV1,
                max_matches: 1,
            }],
        }
        .validate()
        .unwrap()
        .decode_all(&module)
        .unwrap();
        let mut memory = SparseMemory::default();
        memory.write_u64(module_base + u64::from(target_rva), 0x4000 ^ 0xA5A5_5A5A);

        let discovery =
            discover_from_catalog(&memory, module_base, &objects(), &XorDecrypt, &[], &catalog)
                .unwrap();

        assert_eq!(discovery.storage_rva.get(), target_rva);
        assert_eq!(discovery.world_address.get(), 0x4000);
        assert_eq!(
            discovery.pointer_recipe,
            RuntimePointerRecipe::CurrentInvocationXe
        );
    }
}
