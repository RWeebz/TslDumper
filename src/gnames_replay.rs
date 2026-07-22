use crate::bootstrap::{CapturedModule, ResolvedLocator};
use crate::engine::EngineDefinition;
use crate::memory::MemoryReader;
use crate::names::{GNamesInitializationEvidence, NameWalkStatus};
use anyhow::Context;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GNamesReplayReport {
    pub game_version: String,
    pub locator: ResolvedLocator,
    pub chunk_size: u32,
    pub names_reported: usize,
    pub names_accepted: usize,
    pub initialization: GNamesInitializationEvidence,
    pub boundary_names: Vec<(i32, NameWalkStatus, Option<String>)>,
}

pub fn replay_gnames<M>(
    module: &CapturedModule,
    memory: &M,
    module_base: u64,
    engine: &EngineDefinition,
    game_version: &str,
    walk_batch_slots: usize,
) -> anyhow::Result<GNamesReplayReport>
where
    M: MemoryReader,
{
    let xe_locator = crate::bootstrap::resolve_locator(module, engine.xe_decrypt.locator)
        .with_context(|| {
            format!(
                "GNames replay for TslGame {game_version}, {} failed while resolving XeDecrypt",
                module.identity
            )
        })?;
    let decrypt = crate::decrypt::XeDecrypt::from_discovery(
        memory,
        module_base,
        &crate::bootstrap_discovery::test_discovered_decrypt(
            &engine.xe_decrypt,
            xe_locator.target_rva,
        ),
    )
    .with_context(|| {
        format!(
            "GNames replay for TslGame {game_version}, {} failed while initializing XeDecrypt from target RVA 0x{:08X}",
            module.identity, xe_locator.target_rva
        )
    })?;
    let locator = crate::bootstrap::resolve_locator(module, engine.gnames.locator).with_context(
        || {
            format!(
                "GNames replay for TslGame {game_version}, {} failed while resolving the GNames consumer locator",
                module.identity
            )
        },
    )?;
    let names = crate::names::GNames::initialize_from_discovery(
        memory,
        &decrypt,
        module_base,
        &crate::bootstrap_discovery::test_discovered_gnames(
            engine.gnames.clone(),
            locator.target_rva,
        ),
    )
    .with_context(|| {
        format!(
            "GNames replay for TslGame {game_version}, {} at resolved GNames locator target RVA 0x{:08X} with configured chunk size 0x{:X}",
            module.identity, locator.target_rva, engine.gnames.chunk_size
        )
    })?;
    let entries = names.walk(memory, &decrypt, walk_batch_slots).with_context(|| {
        format!(
            "GNames replay for TslGame {game_version}, {} at resolved GNames locator target RVA 0x{:08X} with chunk size 0x{:X}",
            module.identity, locator.target_rva, engine.gnames.chunk_size
        )
    })?;
    let names_accepted = entries
        .iter()
        .filter(|entry| entry.status == NameWalkStatus::Accepted)
        .count();
    let mut boundary_indices = std::collections::BTreeSet::from([0u32]);
    for boundary in [
        engine.gnames.chunk_size,
        engine.gnames.chunk_size.saturating_mul(2),
    ] {
        boundary_indices.insert(boundary.saturating_sub(1));
        boundary_indices.insert(boundary);
    }
    let boundary_names = entries
        .iter()
        .filter(|entry| boundary_indices.contains(&(entry.index.max(0) as u32)))
        .map(|entry| (entry.index, entry.status, entry.name.clone()))
        .collect();
    Ok(GNamesReplayReport {
        game_version: game_version.to_owned(),
        locator,
        chunk_size: engine.gnames.chunk_size,
        names_reported: entries.len(),
        names_accepted,
        initialization: names.initialization_evidence().clone(),
        boundary_names,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bootstrap::ExecutableSection;
    use crate::engine::{GNamesXeStep, LocatorDefinition, TargetExtraction};
    use crate::memory::FakeMemory;

    const MODULE_BASE: u64 = 0x1000_0000;
    const FALSE_GLOBAL_RVA: u32 = 0x1293_7050;
    const VERIFIED_GLOBAL_RVA: u32 = 0x1293_7030;
    const ROOT: u64 = 0x5000_0000;
    const CHUNKS: u64 = 0x5000_1000;
    const BLOCK_0: u64 = 0x5001_0000;
    const BLOCK_1: u64 = 0x5004_0000;
    const BLOCK_2: u64 = 0x5007_0000;
    const ENTRY_NONE: u64 = 0x500A_0000;
    const ENTRY_BOUNDARY_0_END: u64 = 0x500A_1000;
    const ENTRY_BOUNDARY_1_START: u64 = 0x500A_2000;
    const ENTRY_BOUNDARY_1_END: u64 = 0x500A_3000;
    const ENTRY_BOUNDARY_2_START: u64 = 0x500A_4000;
    const PRIMARY_XE_MASK: u64 = 0xA5A5_A5A5_A5A5_A5A5;
    const NON_CANONICAL_ROOT: u64 = 0x0FEF_0FFF_E558_4919;
    const SECONDARY_XE_MASK: u64 = (ROOT ^ PRIMARY_XE_MASK) ^ NON_CANONICAL_ROOT;

    fn materialize_direct_locator(
        locator: LocatorDefinition,
        match_rva: u32,
        target_rva: u32,
    ) -> Vec<u8> {
        let mut bytes = locator
            .pattern
            .split_whitespace()
            .map(|token| {
                if token == "??" {
                    0
                } else {
                    u8::from_str_radix(token, 16).unwrap()
                }
            })
            .collect::<Vec<_>>();
        let TargetExtraction::RipRelative32 {
            displacement_offset,
            instruction_end_offset,
        } = locator.extraction
        else {
            panic!("frozen false-positive locator must be direct RIP-relative");
        };
        let displacement = target_rva as i64 - (match_rva + instruction_end_offset as u32) as i64;
        bytes[displacement_offset..displacement_offset + 4]
            .copy_from_slice(&(displacement as i32).to_le_bytes());
        bytes
    }

    fn frozen_xe_shellcode(keyed: bool, secondary: bool) -> Vec<u8> {
        let mut shellcode = vec![0x90; 512];
        shellcode[..3].copy_from_slice(&[0x48, 0x8D, 0x05]);
        shellcode[3..7].copy_from_slice(&0x1F9i32.to_le_bytes());
        let mut cursor = 10;
        if keyed {
            shellcode[7..10].copy_from_slice(&[0x48, 0x8B, 0xCA]);
        }
        shellcode[cursor..cursor + 3].copy_from_slice(&[0x48, 0x89, 0xC8]);
        cursor += 3;
        if keyed {
            shellcode[cursor..cursor + 2].copy_from_slice(&[0x48, 0xBA]);
            cursor += 2;
            let mask = if secondary {
                SECONDARY_XE_MASK
            } else {
                PRIMARY_XE_MASK
            };
            shellcode[cursor..cursor + 8].copy_from_slice(&mask.to_le_bytes());
            cursor += 8;
            shellcode[cursor..cursor + 3].copy_from_slice(&[0x48, 0x31, 0xD0]);
            cursor += 3;
        }
        shellcode[cursor] = 0xC3;
        shellcode
    }

    fn current_locator_sections(
        engine: &EngineDefinition,
        consumer_rva: u32,
        helper_rva: u32,
    ) -> [ExecutableSection; 2] {
        let locator = engine.gnames.locator;
        let mut consumer = locator
            .pattern
            .split_whitespace()
            .map(|token| {
                if token == "??" {
                    0
                } else {
                    u8::from_str_radix(token, 16).unwrap()
                }
            })
            .collect::<Vec<_>>();
        let TargetExtraction::RelativeCallThenRipRelative32 {
            call_displacement_offset,
            call_instruction_end_offset,
            target_displacement_offset,
            target_instruction_end_offset,
        } = locator.extraction
        else {
            panic!("verified locator must follow its consumer call");
        };
        let call_displacement =
            helper_rva as i64 - (consumer_rva + call_instruction_end_offset as u32) as i64;
        consumer[call_displacement_offset..call_displacement_offset + 4]
            .copy_from_slice(&(call_displacement as i32).to_le_bytes());
        let mut helper = vec![0u8; target_instruction_end_offset + 4];
        let target_displacement =
            VERIFIED_GLOBAL_RVA as i64 - (helper_rva + target_instruction_end_offset as u32) as i64;
        helper[target_displacement_offset..target_displacement_offset + 4]
            .copy_from_slice(&(target_displacement as i32).to_le_bytes());
        [
            ExecutableSection {
                name: ".consumer".into(),
                rva: consumer_rva,
                bytes: consumer,
            },
            ExecutableSection {
                name: ".helper".into(),
                rva: helper_rva,
                bytes: helper,
            },
        ]
    }

    fn frozen_fixture() -> (
        CapturedModule,
        FakeMemory,
        EngineDefinition,
        EngineDefinition,
    ) {
        let verified = crate::engine::current_engine();
        let mut false_positive = verified.clone();
        false_positive.gnames.locator = LocatorDefinition {
            name: "GNames false-positive helper",
            pattern: "48 8B 15 ?? ?? ?? ?? 48 85 D2 75 ?? 48 8B 15 ?? ?? ?? ?? B9 C3 C5 3E 48 48 8B 05 ?? ?? ?? ?? FF D0",
            extraction: TargetExtraction::RipRelative32 {
                displacement_offset: 15,
                instruction_end_offset: 19,
            },
        };
        false_positive.gnames.root_xe_steps = vec![
            GNamesXeStep {
                key: 0x483E_C5C3,
                secondary: false,
                dereference_after: true,
            },
            GNamesXeStep {
                key: 0x483E_C41A,
                secondary: false,
                dereference_after: true,
            },
            GNamesXeStep {
                key: 0x483E_C435,
                secondary: false,
                dereference_after: false,
            },
            GNamesXeStep {
                key: 0x483E_C45E,
                secondary: true,
                dereference_after: false,
            },
        ];
        let match_rva = 0x02C2_DA9A;
        let mut sections = current_locator_sections(&verified, 0x0034_2BAD, 0x02C2_DA20).to_vec();
        sections.push(ExecutableSection {
            name: ".xe".into(),
            rva: 0x0027_F4BC,
            bytes: materialize_direct_locator(
                verified.xe_decrypt.locator,
                0x0027_F4BC,
                0x10CF_1828,
            ),
        });
        sections.push(ExecutableSection {
            name: ".false-positive".into(),
            rva: match_rva,
            bytes: materialize_direct_locator(
                false_positive.gnames.locator,
                match_rva,
                FALSE_GLOBAL_RVA,
            ),
        });
        let module = CapturedModule {
            identity: verified.evidenced_module,
            sections,
            writable_sections: vec![],
        };

        let mut memory = FakeMemory::new();
        let unkeyed_function = 0x6000_0000;
        let keyed_function = 0x6000_1000;
        let secondary_function = 0x6000_2000;
        memory.write_u64(MODULE_BASE + 0x10CF_1828, unkeyed_function);
        memory.write_u64(
            MODULE_BASE + verified.xe_decrypt.keyed_data_rva as u64,
            keyed_function,
        );
        memory.write_u64(
            MODULE_BASE + verified.xe_decrypt.secondary_keyed_data_rva as u64,
            secondary_function,
        );
        memory.write(unkeyed_function, &frozen_xe_shellcode(false, false));
        memory.write(keyed_function, &frozen_xe_shellcode(true, false));
        memory.write(secondary_function, &frozen_xe_shellcode(true, true));

        let false_hop_0 = 0x5010_0000;
        let false_hop_1 = 0x5010_1000;
        memory.write_u64(
            MODULE_BASE + FALSE_GLOBAL_RVA as u64,
            false_hop_0 ^ PRIMARY_XE_MASK,
        );
        memory.write_u64(false_hop_0, false_hop_1 ^ PRIMARY_XE_MASK);
        memory.write_u64(false_hop_1, ROOT);

        let chunk_size = verified.gnames.chunk_size as u64;
        let element_count = chunk_size * 2 + 1;
        memory.write_u64(
            MODULE_BASE + VERIFIED_GLOBAL_RVA as u64,
            ROOT ^ PRIMARY_XE_MASK,
        );
        memory.write_u64(ROOT, 3 ^ PRIMARY_XE_MASK);
        memory.write_u64(ROOT + 8, element_count ^ PRIMARY_XE_MASK);
        memory.write_u64(ROOT + 0x10, CHUNKS ^ PRIMARY_XE_MASK);
        for (index, block) in [BLOCK_0, BLOCK_1, BLOCK_2].into_iter().enumerate() {
            memory.write_u64(CHUNKS + index as u64 * 8, block);
        }
        for (block, entry_index, entry, name) in [
            (BLOCK_0, 0, ENTRY_NONE, "None"),
            (
                BLOCK_0,
                chunk_size - 1,
                ENTRY_BOUNDARY_0_END,
                "Boundary0End",
            ),
            (BLOCK_1, 0, ENTRY_BOUNDARY_1_START, "Boundary1Start"),
            (
                BLOCK_1,
                chunk_size - 1,
                ENTRY_BOUNDARY_1_END,
                "Boundary1End",
            ),
            (BLOCK_2, 0, ENTRY_BOUNDARY_2_START, "Boundary2Start"),
        ] {
            memory.write_u64(block + entry_index * 8, entry);
            let mut payload = vec![0u8; 16 + 512];
            payload[..8].copy_from_slice(&PRIMARY_XE_MASK.to_le_bytes());
            payload[16..16 + name.len()].copy_from_slice(name.as_bytes());
            memory.write(entry, &payload);
        }
        (module, memory, verified, false_positive)
    }

    #[test]
    fn current_build_semantic_replay_rejects_the_diagnosed_scalar_and_accepts_the_root() {
        let (module, memory, verified, false_positive) = frozen_fixture();
        let error = format!(
            "{:#}",
            replay_gnames(
                &module,
                &memory,
                MODULE_BASE,
                &false_positive,
                "v2607.1.1.101",
                4,
            )
            .unwrap_err()
        );
        println!("known false-positive GNames replay rejected: {error}");
        assert!(error.contains("v2607.1.1.101"));
        assert!(error.contains("PE timestamp 0x6A57791B, image size 0x1A61E000"));
        assert!(error.contains("resolved GNames locator target RVA 0x12937050"));
        assert!(error.contains("keyed root transformation step 3"));
        assert!(error.contains("0x0FEF0FFFE5584919"));

        let report = replay_gnames(
            &module,
            &memory,
            MODULE_BASE,
            &verified,
            "v2607.1.1.101",
            65_536,
        )
        .unwrap();
        println!("verified offline GNames replay accepted: {report:?}");
        assert_eq!(report.locator.target_rva, VERIFIED_GLOBAL_RVA);
        assert_eq!(report.chunk_size, 0x3F30);
        assert_eq!(report.names_reported, 0x3F30 * 2 + 1);
        assert_eq!(report.names_accepted, 5);
        assert_eq!(report.initialization.root_pointer, ROOT);
        assert_eq!(report.initialization.chunks_field_offset, 0x10);
        assert_eq!(report.initialization.chunks_pointer, CHUNKS);
        assert_eq!(report.initialization.root_transformations.len(), 1);
        assert_eq!(
            report
                .initialization
                .xe_decryptions
                .iter()
                .map(|step| (step.key, step.secondary, step.output))
                .collect::<Vec<_>>(),
            vec![
                (Some(0x483E_C435), false, ROOT),
                (Some(0x483E_C41B), false, CHUNKS),
                (Some(0x483E_C5F1), false, (0x3F30 * 2 + 1) as u64),
                (Some(0x483E_C4AC), false, 3),
            ]
        );
        assert_eq!(report.initialization.dereferences.len(), 4);
        assert_eq!(
            report.initialization.entry_header_xe_key,
            Some(crate::engine::GNamesXeKey {
                key: 0x483E_C44D,
                secondary: false,
            })
        );
        assert_eq!(report.boundary_names.len(), 5);
        assert_eq!(report.boundary_names[0].2.as_deref(), Some("None"));
        assert!(report.boundary_names.iter().all(|(_, status, name)| {
            *status == NameWalkStatus::Accepted
                && name.as_deref().is_some_and(|name| !name.is_empty())
        }));

        let mut incomplete = verified.clone();
        incomplete.gnames.root_xe_steps.clear();
        let incomplete_error = format!(
            "{:#}",
            replay_gnames(
                &module,
                &memory,
                MODULE_BASE,
                &incomplete,
                "v2607.1.1.101",
                65_536,
            )
            .unwrap_err()
        );
        assert!(incomplete_error.contains("non-canonical root"));

        let mut non_canonical = verified;
        non_canonical.gnames.root_xe_steps[0].secondary = true;
        let non_canonical_error = format!(
            "{:#}",
            replay_gnames(
                &module,
                &memory,
                MODULE_BASE,
                &non_canonical,
                "v2607.1.1.101",
                65_536,
            )
            .unwrap_err()
        );
        assert!(non_canonical_error.contains("non-canonical root"));
        assert!(non_canonical_error.contains("0x0FEF0FFFE5584919"));
    }

    #[test]
    fn intentionally_wrong_chunk_size_is_rejected_by_the_same_replay() {
        let (module, mut memory, mut engine, _) = frozen_fixture();
        memory.write_u64(ROOT, 2 ^ PRIMARY_XE_MASK);
        memory.write_u64(ROOT + 8, 5 ^ PRIMARY_XE_MASK);
        engine.gnames.chunk_size = 2;
        let error = format!(
            "{:#}",
            replay_gnames(&module, &memory, MODULE_BASE, &engine, "v2607.1.1.101", 4,).unwrap_err()
        );
        println!("wrong-chunk GNames replay rejected: {error}");
        assert!(error.contains("chunk size 0x2"));
        assert!(error.contains("inconsistent"));
    }

    #[test]
    #[ignore = "requires a running current-build TslGame and the explicit kernel driver"]
    fn live_current_build_probe() {
        let tuning = crate::memory::MemoryTuning::default();
        let attached = crate::memory::AttachedProcess::attach(
            crate::memory::MemoryTransport::Driver,
            "TslGame.exe",
            "127.0.0.1:9095",
            tuning,
        )
        .unwrap();
        let game_version =
            crate::game_version::detect_from_memory(&attached.memory, attached.module_base)
                .unwrap();
        let engine = crate::engine::current_engine();
        let module =
            crate::bootstrap::capture_executable_sections(&attached.memory, attached.module_base)
                .unwrap();
        assert_eq!(module.identity, engine.evidenced_module);
        let report = replay_gnames(
            &module,
            &attached.memory,
            attached.module_base,
            &engine,
            &game_version,
            attached.tuning.walk_batch_slots,
        )
        .unwrap();

        println!(
            "GNames live evidence: game_version={}, {}, locator_matches={:X?}, target_rva=0x{:08X}, global=0x{:016X}, initial=0x{:016X}, root=0x{:016X}, chunks_offset=0x{:X}, encrypted_chunks=0x{:016X}, chunks=0x{:016X}, elements={}, chunks_count={}, chunk_size=0x{:X}",
            report.game_version,
            module.identity,
            report.locator.raw_match_rvas,
            report.locator.target_rva,
            report.initialization.global_address,
            report.initialization.initial_global_value,
            report.initialization.root_pointer,
            report.initialization.chunks_field_offset,
            report.initialization.encrypted_chunks_pointer,
            report.initialization.chunks_pointer,
            report.initialization.element_count,
            report.initialization.chunk_count,
            report.initialization.chunk_size,
        );
        for transformation in &report.initialization.root_transformations {
            println!(
                "GNames root transformation: {} input=0x{:016X} decoded=0x{:016X} dereferenced={}",
                transformation.label,
                transformation.input,
                transformation.decoded,
                transformation
                    .dereferenced
                    .map_or_else(|| "none".into(), |value| format!("0x{value:016X}")),
            );
        }
        println!("GNames boundary names: {:?}", report.boundary_names);

        assert_eq!(report.locator.raw_match_rvas, [0x0034_2BAD]);
        assert_eq!(report.locator.target_rva, 0x1293_7030);
        assert_eq!(report.initialization.chunks_field_offset, 0x10);
        assert_eq!(report.chunk_size, 0x3F30);
        assert_eq!(report.initialization.root_transformations.len(), 1);
        assert_eq!(
            report.boundary_names.first().unwrap().2.as_deref(),
            Some("None")
        );
        assert!(
            report
                .boundary_names
                .iter()
                .all(|(_, status, name)| *status == NameWalkStatus::Accepted && name.is_some())
        );
    }
}
