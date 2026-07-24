#[cfg(test)]
use crate::bootstrap::CapturedModule;
use crate::bootstrap::WritableSection;
use crate::decrypt::PointerDecrypt;
use crate::objects::ObjectSnapshot;
use crate::sdk_snapshot::RuntimePointerRecipe;
#[cfg(test)]
use anyhow::Context;
use std::collections::{BTreeMap, BTreeSet, HashSet};

const ENGINE_WORLD_CLASS: &str = "/Script/Engine.World";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GWorldDiscovery {
    pub rva: u32,
    pub world_address: u64,
    pub world_object_count: u32,
    pub candidates_examined: u32,
    pub pattern_match_count: u32,
    pub decoded_pattern_target_count: u32,
    pub pointer_recipe: RuntimePointerRecipe,
}

#[derive(Debug)]
pub(crate) struct GWorldSelectionFailure {
    accounting: crate::sdk_snapshot::CandidateAccounting,
    diagnostic: String,
}

impl GWorldSelectionFailure {
    pub(crate) fn accounting(&self) -> &crate::sdk_snapshot::CandidateAccounting {
        &self.accounting
    }

    pub(crate) fn diagnostic(&self) -> &str {
        &self.diagnostic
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
        rva,
        world_address,
        world_object_count: worlds.len().try_into().unwrap_or(u32::MAX),
        candidates_examined,
        pattern_match_count,
        decoded_pattern_target_count: pattern_targets.len().try_into().unwrap_or(u32::MAX),
        pointer_recipe,
    })
}

/// Catalog-only GWorld selection for production capture.  The closed direct
/// store decoder exposes every RIP-relative target; retained exact World
/// identity and the explicit raw/Xe recipe determine viability.  A writable
/// scan is intentionally not a fallback on this route.
pub(crate) fn discover_from_catalog(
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
        });
    }
    let mut candidates = BTreeMap::<(u32, RuntimePointerRecipe), u64>::new();
    for target in &targets {
        let Some(raw) = section_qword(sections, *target) else {
            continue;
        };
        for (world, recipe) in decoded_worlds(raw, decrypt, &worlds) {
            candidates.insert((*target, recipe), world);
        }
    }
    if candidates.len() != 1 {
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
        });
    }
    let (&(rva, pointer_recipe), &world_address) =
        candidates.first_key_value().expect("one candidate");
    Ok(GWorldDiscovery {
        rva,
        world_address,
        world_object_count: worlds.len().try_into().unwrap_or(u32::MAX),
        candidates_examined: targets.len().try_into().unwrap_or(u32::MAX),
        pattern_match_count: raw_sites,
        decoded_pattern_target_count: targets.len().try_into().unwrap_or(u32::MAX),
        pointer_recipe,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bootstrap::ExecutableSection;
    use crate::engine::ModuleIdentity;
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
                rva: 0x5018,
                world_address: 0x4000,
                world_object_count: 1,
                candidates_examined: 8,
                pattern_match_count: 0,
                decoded_pattern_target_count: 0,
                pointer_recipe: RuntimePointerRecipe::Raw,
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
        assert_eq!(result.rva, target_rva);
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
        bytes[0x08..0x10].copy_from_slice(&0x4000u64.to_le_bytes());
        bytes[0x18..0x20].copy_from_slice(&0x4000u64.to_le_bytes());
        let section = WritableSection {
            name: ".data".into(),
            rva: 0x5000,
            bytes,
        };

        let discovery =
            discover_from_catalog(&objects(), &IdentityDecrypt, &[section], &catalog).unwrap();
        assert_eq!(discovery.rva, target_rva);
        assert_eq!(discovery.pointer_recipe, RuntimePointerRecipe::Raw);
        assert_eq!(discovery.candidates_examined, 1);

        let missing_section = WritableSection {
            name: ".data".into(),
            rva: 0x5000,
            bytes: vec![0u8; 0x40],
        };
        let error =
            discover_from_catalog(&objects(), &IdentityDecrypt, &[missing_section], &catalog)
                .expect_err("an authorized store without a retained World must fail closed");
        let failure = error;
        assert_eq!(failure.accounting().examined, 1);
        assert_eq!(failure.accounting().viable, 0);
        assert_eq!(failure.accounting().accepted, 0);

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
        two_world_slots[0x08..0x10].copy_from_slice(&0x4000u64.to_le_bytes());
        two_world_slots[0x18..0x20].copy_from_slice(&0x4000u64.to_le_bytes());
        let error = discover_from_catalog(
            &objects(),
            &IdentityDecrypt,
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
    }
}
