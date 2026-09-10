use crate::sdk_snapshot::{BootstrapDiscoveryRecord, SdkProvenance};
use anyhow::Context;
use std::collections::{BTreeMap, BTreeSet, HashSet};

fn is_gpr32(register: iced_x86::Register) -> bool {
    use iced_x86::Register::*;
    matches!(
        register,
        EAX | ECX
            | EDX
            | EBX
            | ESP
            | EBP
            | ESI
            | EDI
            | R8D
            | R9D
            | R10D
            | R11D
            | R12D
            | R13D
            | R14D
            | R15D
    )
}

fn is_gpr64(register: iced_x86::Register) -> bool {
    use iced_x86::Register::*;
    matches!(
        register,
        RAX | RCX | RDX | RBX | RSP | RBP | RSI | RDI | R8 | R9 | R10 | R11 | R12 | R13 | R14 | R15
    )
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DiscoveredDecrypt {
    pub routine_storage_rva: u32,
    pub routine_storage_aliases: Vec<u32>,
    pub keyed_storage_rva: u32,
    pub secondary_keyed_storage_rva: u32,
    pub keyed_storage_pair_aliases: Vec<[u32; 2]>,
    pub executable_extent: u32,
}

/// Aggregated catalog evidence for one target family.  It preserves every
/// alternative's stable identity for detached evidence, while selection still
/// happens only after current-invocation semantic validation.
#[derive(Debug, Clone)]
pub(crate) struct CatalogFamilyEvidence {
    anchors: Vec<crate::sdk_snapshot::SemanticAnchor>,
    raw_sites: u32,
    decoded_candidates: u32,
}

fn catalog_family_evidence(
    catalog: &crate::pattern_catalog::DecodedPatternCatalog,
    target: crate::pattern_catalog::PatternTargetKind,
) -> CatalogFamilyEvidence {
    let accounting = catalog.pattern_accounting(target);
    let mut anchors = catalog
        .entries_for(target)
        .map(
            |entry| crate::sdk_snapshot::SemanticAnchor::PatternCandidate {
                pattern_id: entry.id.clone(),
                raw_match_count: entry.decoded.raw_site_count,
                decoded_target_count: entry.decoded.decoded_candidate_count,
            },
        )
        .collect::<Vec<_>>();
    anchors.sort_by(|left, right| format!("{left:?}").cmp(&format!("{right:?}")));
    CatalogFamilyEvidence {
        raw_sites: accounting.values().map(|(raw_sites, _)| raw_sites).sum(),
        decoded_candidates: catalog.decoded_candidate_count(target),
        anchors,
    }
}

fn catalog_rip_targets(
    catalog: &crate::pattern_catalog::DecodedPatternCatalog,
    target: crate::pattern_catalog::PatternTargetKind,
    image_size: u32,
) -> BTreeSet<u32> {
    catalog
        .rip_relative_targets(target)
        .into_iter()
        .filter(|rva| *rva != 0 && *rva < image_size)
        .collect()
}

const MIN_XE_EXECUTABLE_EXTENT: u32 = 16;
const MAX_XE_EXECUTABLE_EXTENT: usize = 0x1000;
/// The current executable has enough decoded writable references and proven
/// keyed call arguments that the cross-product legitimately exceeds 100k.
/// Keep a finite ceiling so a malformed image still fails closed.
const MAX_SEMANTIC_POINTER_DECRYPT_PROBES: u32 = 100_000_000;
const MAX_GNAMES_ROOT_CANDIDATES: usize = 2048;
const MAX_GNAMES_KEY_ARGUMENTS: usize = 128;
const MAX_GNAMES_PROBE_COMBINATIONS: u32 = 20_000_000;
const GNAMES_ROOT_WINDOW: u64 = 0x100;
const GNAMES_PROBE_ENTRY_COUNT: u64 = 64;
const MAX_GNAMES_ELEMENT_COUNT: u32 = 10_000_000;
const MAX_GNAMES_CHUNK_COUNT: u32 = 4096;
const MAX_GNAMES_CHUNK_SIZE: u32 = 1_048_576;
// Runtime-validated profile recovered from the current TslGame image in
// Ghidra. These are module RVAs and field geometry, not AOB locators.
const VERIFIED_TSL_MODULE_TIMESTAMP: u32 = 0x6A57_791B;
const VERIFIED_TSL_MODULE_IMAGE_SIZE: u32 = 0x1A61_E000;
const VERIFIED_GNAMES_STORAGE_RVA: u32 = 0x1293_7030;
const VERIFIED_GNAMES_CHUNKS_OFFSET: u64 = 0x10;
const VERIFIED_GNAMES_CHUNK_SIZE: u32 = 0x3F30;
const VERIFIED_GNAMES_ROOT_KEY: u32 = 0x483E_C435;
const VERIFIED_GNAMES_CHUNKS_KEY: u32 = 0x483E_C41B;
const VERIFIED_GNAMES_ELEMENT_COUNT_KEY: u32 = 0x483E_C5F1;
const VERIFIED_GNAMES_CHUNK_COUNT_KEY: u32 = 0x483E_C4AC;
const VERIFIED_GNAMES_ENTRY_HEADER_KEY: u32 = 0x483E_C44D;
const VERIFIED_GOBJECTS_PATTERN_DISPLACEMENT_OFFSET: usize = 0x33;
const VERIFIED_GOBJECTS_PATTERN_INSTRUCTION_END_OFFSET: usize = 0x37;
const VERIFIED_GOBJECTS_COUNT_DELTA: i32 = -0x10;
const VERIFIED_GOBJECTS_ARRAY_KEY: u32 = 0x483E_C499;
const MAX_WORD_DECODER_PROGRAMS: usize = 4096;
const MAX_POINTER_DECODER_PROGRAMS: usize = 4096;
const MAX_GOBJECTS_ROOT_CANDIDATES: usize = 4096;
const MAX_UOBJECT_TUPLE_CANDIDATES: usize = 2048;
const MAX_UOBJECT_PROBE_COMBINATIONS: usize = 200_000;

fn canonical_user_address(address: u64) -> bool {
    (0x1_0000..=0x0000_7FFF_FFFF_FFFF).contains(&address)
}

/// Enumerate a bounded set of 32-bit BitMix programs from decoded executable
/// instructions. This is intentionally an instruction-semantic grammar, not a
/// byte locator: relocation, instruction encoding choice, and section order
/// do not contribute to candidate identity.
fn decoded_word_programs(
    captured_module: &crate::bootstrap::CapturedModule,
) -> Vec<crate::engine::BitMix32> {
    let mut ordered = ordered_word_programs(captured_module);
    ordered.extend(split_register_word_programs(captured_module));
    if !ordered.is_empty() {
        ordered.sort_by_key(|program| {
            (
                program.xor_key,
                program.rotate_right,
                program.shift_left,
                program.left_mask,
                program.shift_right,
                program.right_mask,
                program.final_xor,
            )
        });
        ordered.dedup();
        return ordered;
    }
    use iced_x86::{Decoder, DecoderOptions, Mnemonic, OpKind, Register};

    #[derive(Default)]
    struct Facts {
        xors: Vec<(Register, u32)>,
        rors: Vec<(Register, u32)>,
        shls: Vec<(Register, u32)>,
        shrs: Vec<(Register, u32)>,
        ands: Vec<(Register, u32)>,
    }
    let mut facts = Facts::default();
    for section in &captured_module.sections {
        let mut decoder = Decoder::with_ip(
            64,
            &section.bytes,
            u64::from(section.rva),
            DecoderOptions::NONE,
        );
        while decoder.can_decode() {
            let instruction = decoder.decode();
            if instruction.is_invalid()
                || instruction.op_kind(0) != OpKind::Register
                || !matches!(
                    instruction.op_kind(1),
                    OpKind::Immediate8
                        | OpKind::Immediate8to16
                        | OpKind::Immediate8to32
                        | OpKind::Immediate32
                        | OpKind::Immediate32to64
                )
            {
                continue;
            }
            let register = instruction.op_register(0);
            if !is_gpr32(register) {
                continue;
            }
            let immediate = instruction.immediate32();
            match instruction.mnemonic() {
                Mnemonic::Xor => facts.xors.push((register, immediate)),
                Mnemonic::Ror => facts.rors.push((register, immediate)),
                Mnemonic::Shl => facts.shls.push((register, immediate)),
                Mnemonic::Shr => facts.shrs.push((register, immediate)),
                Mnemonic::And => facts.ands.push((register, immediate)),
                _ => {}
            }
        }
    }
    let mut programs = HashSet::new();
    for (register, xor_key) in &facts.xors {
        for (_, final_xor) in &facts.xors {
            for (_, rotate_right) in facts.rors.iter().filter(|(target, _)| target == register) {
                for (_, shift_left) in facts.shls.iter().filter(|(target, _)| target == register) {
                    for (_, left_mask) in facts.ands.iter().filter(|(target, _)| target == register)
                    {
                        for (_, shift_right) in
                            facts.shrs.iter().filter(|(target, _)| target == register)
                        {
                            for (_, right_mask) in
                                facts.ands.iter().filter(|(target, _)| target == register)
                            {
                                programs.insert(crate::engine::BitMix32 {
                                    xor_key: *xor_key,
                                    rotate_right: *rotate_right,
                                    shift_left: *shift_left,
                                    left_mask: *left_mask,
                                    shift_right: *shift_right,
                                    right_mask: *right_mask,
                                    final_xor: *final_xor,
                                });
                                if programs.len() >= MAX_WORD_DECODER_PROGRAMS {
                                    let mut programs = programs.into_iter().collect::<Vec<_>>();
                                    programs.sort_by_key(|program| {
                                        (
                                            program.xor_key,
                                            program.rotate_right,
                                            program.shift_left,
                                            program.left_mask,
                                            program.shift_right,
                                            program.right_mask,
                                            program.final_xor,
                                        )
                                    });
                                    return programs;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let mut programs = programs.into_iter().collect::<Vec<_>>();
    programs.sort_by_key(|program| {
        (
            program.xor_key,
            program.rotate_right,
            program.shift_left,
            program.left_mask,
            program.shift_right,
            program.right_mask,
            program.final_xor,
        )
    });
    programs
}

/// Prefer a complete contiguous instruction grammar when the authorized
/// window provides one.  This keeps independently observed decoder programs
/// distinct instead of manufacturing a cross-product of unrelated immediates
/// elsewhere in the module.  The broader fact-composition fallback below is
/// retained only for older instruction shapes that do not expose a complete
/// ordered program.
fn ordered_word_programs(
    captured_module: &crate::bootstrap::CapturedModule,
) -> Vec<crate::engine::BitMix32> {
    use iced_x86::{Decoder, DecoderOptions, Mnemonic, OpKind, Register};

    #[derive(Clone, Copy)]
    struct Op {
        register: Register,
        mnemonic: Mnemonic,
        immediate: u32,
    }

    let mut programs = HashSet::new();
    for section in &captured_module.sections {
        let mut decoder = Decoder::with_ip(
            64,
            &section.bytes,
            u64::from(section.rva),
            DecoderOptions::NONE,
        );
        let mut operations = Vec::new();
        while decoder.can_decode() {
            let instruction = decoder.decode();
            if instruction.is_invalid()
                || instruction.op_kind(0) != OpKind::Register
                || !matches!(
                    instruction.op_kind(1),
                    OpKind::Immediate8
                        | OpKind::Immediate8to16
                        | OpKind::Immediate8to32
                        | OpKind::Immediate32
                        | OpKind::Immediate32to64
                )
                || !matches!(
                    instruction.mnemonic(),
                    Mnemonic::Xor | Mnemonic::Ror | Mnemonic::Shl | Mnemonic::Shr | Mnemonic::And
                )
            {
                continue;
            }
            let register = instruction.op_register(0);
            if !is_gpr32(register) {
                continue;
            }
            operations.push(Op {
                register,
                mnemonic: instruction.mnemonic(),
                immediate: instruction.immediate32(),
            });
        }
        for window in operations.windows(7) {
            let [
                xor_key,
                rotate,
                shift_left,
                left_mask,
                shift_right,
                right_mask,
                final_xor,
            ] = window
            else {
                continue;
            };
            if [
                xor_key.mnemonic,
                rotate.mnemonic,
                shift_left.mnemonic,
                left_mask.mnemonic,
                shift_right.mnemonic,
                right_mask.mnemonic,
                final_xor.mnemonic,
            ] != [
                Mnemonic::Xor,
                Mnemonic::Ror,
                Mnemonic::Shl,
                Mnemonic::And,
                Mnemonic::Shr,
                Mnemonic::And,
                Mnemonic::Xor,
            ] || [
                rotate.register,
                shift_left.register,
                left_mask.register,
                shift_right.register,
                right_mask.register,
                final_xor.register,
            ]
            .iter()
            .any(|register| *register != xor_key.register)
                || rotate.immediate >= 32
                || shift_left.immediate >= 32
                || shift_right.immediate >= 32
            {
                continue;
            }
            programs.insert(crate::engine::BitMix32 {
                xor_key: xor_key.immediate,
                rotate_right: rotate.immediate,
                shift_left: shift_left.immediate,
                left_mask: left_mask.immediate,
                shift_right: shift_right.immediate,
                right_mask: right_mask.immediate,
                final_xor: final_xor.immediate,
            });
        }
    }
    let mut programs = programs.into_iter().collect::<Vec<_>>();
    programs.sort_by_key(|program| {
        (
            program.xor_key,
            program.rotate_right,
            program.shift_left,
            program.left_mask,
            program.shift_right,
            program.right_mask,
            program.final_xor,
        )
    });
    programs
}

fn immediate_u32(instruction: &iced_x86::Instruction) -> Option<u32> {
    use iced_x86::OpKind;
    match instruction.op_kind(1) {
        OpKind::Immediate8 => Some(u32::from(instruction.immediate8())),
        OpKind::Immediate8to16 => Some(u32::from(instruction.immediate8to16() as u16)),
        OpKind::Immediate8to32 => Some(instruction.immediate8to32() as u32),
        OpKind::Immediate32 => Some(instruction.immediate32()),
        OpKind::Immediate32to64 => Some(instruction.immediate32to64() as u32),
        _ => None,
    }
}

fn binary_registers(
    instruction: &iced_x86::Instruction,
    mnemonic: iced_x86::Mnemonic,
) -> Option<(iced_x86::Register, iced_x86::Register)> {
    use iced_x86::OpKind;
    (instruction.mnemonic() == mnemonic
        && instruction.op_kind(0) == OpKind::Register
        && instruction.op_kind(1) == OpKind::Register)
        .then(|| (instruction.op_register(0), instruction.op_register(1)))
}

fn register_immediate(
    instruction: &iced_x86::Instruction,
    mnemonic: iced_x86::Mnemonic,
) -> Option<(iced_x86::Register, u32)> {
    use iced_x86::OpKind;
    if instruction.mnemonic() != mnemonic || instruction.op_kind(0) != OpKind::Register {
        return None;
    }
    Some((instruction.op_register(0), immediate_u32(instruction)?))
}

fn next_instruction_index(
    instructions: &[iced_x86::Instruction],
    start: usize,
    limit: usize,
    predicate: impl Fn(&iced_x86::Instruction) -> bool,
) -> Option<usize> {
    instructions
        .iter()
        .enumerate()
        .skip(start)
        .take(limit)
        .find_map(|(index, instruction)| predicate(instruction).then_some(index))
}

fn rotate_fold_word_program(
    xor_key: u32,
    rotate_right: u32,
    fold_left: u32,
    final_xor: u32,
) -> Option<crate::engine::BitMix32> {
    if rotate_right == 0 || rotate_right >= 32 || fold_left == 0 || fold_left >= 32 {
        return None;
    }
    let (shift_left, left_mask, shift_right, right_mask) = if fold_left >= rotate_right {
        (
            fold_left - rotate_right,
            u32::MAX.wrapping_shl(fold_left),
            0,
            0,
        )
    } else {
        let shift_left = 32 - rotate_right + fold_left;
        let shift_right = rotate_right - fold_left;
        (
            shift_left,
            u32::MAX,
            shift_right,
            u32::MAX.wrapping_shr(shift_right) & u32::MAX.wrapping_shl(fold_left),
        )
    };
    Some(crate::engine::BitMix32 {
        xor_key,
        rotate_right,
        shift_left,
        left_mask,
        shift_right,
        right_mask,
        final_xor,
    })
}

/// Recover the register-split bit-mix shapes emitted by the current target's
/// optimizer. The encrypted word is copied into independent rotate and shift
/// branches before those branches are recombined, so requiring every
/// operation to name one physical register loses the actual program.
fn split_register_word_programs(
    captured_module: &crate::bootstrap::CapturedModule,
) -> Vec<crate::engine::BitMix32> {
    use iced_x86::{Decoder, DecoderOptions, Mnemonic};

    let mut programs = HashSet::new();
    for section in &captured_module.sections {
        let mut decoder = Decoder::with_ip(
            64,
            &section.bytes,
            u64::from(section.rva),
            DecoderOptions::NONE,
        );
        let mut instructions = Vec::new();
        while decoder.can_decode() {
            let instruction = decoder.decode();
            if instruction.is_invalid() {
                break;
            }
            instructions.push(instruction);
        }

        // The current InternalIndex consumer copies the encrypted member
        // before applying the key. One branch is rotated while the untouched
        // source register is shifted and masked, then both branches merge.
        // Keeping the register-copy in the grammar avoids treating nearby
        // immediates as a synthetic decoder program.
        for window in instructions.windows(7) {
            let Some((rotate_register, seed)) = binary_registers(&window[0], Mnemonic::Mov) else {
                continue;
            };
            let Some((xor_target, xor_key)) = register_immediate(&window[1], Mnemonic::Xor) else {
                continue;
            };
            let Some((left_target, shift_left)) = register_immediate(&window[2], Mnemonic::Shl)
            else {
                continue;
            };
            let Some((rotate_target, rotate_right)) = register_immediate(&window[3], Mnemonic::Ror)
            else {
                continue;
            };
            let Some((mask_target, left_mask)) = register_immediate(&window[4], Mnemonic::And)
            else {
                continue;
            };
            let Some((merge_target, merge_source)) = binary_registers(&window[5], Mnemonic::Xor)
            else {
                continue;
            };
            let Some((final_target, final_xor)) = register_immediate(&window[6], Mnemonic::Xor)
            else {
                continue;
            };
            if rotate_register != seed
                && is_gpr32(rotate_register)
                && is_gpr32(seed)
                && xor_target == rotate_register
                && left_target == seed
                && rotate_target == rotate_register
                && mask_target == seed
                && merge_target == rotate_register
                && merge_source == seed
                && final_target == rotate_register
                && rotate_right < 32
                && shift_left < 32
            {
                // The shifted branch still contains `raw`, while BitMix32
                // canonically applies `xor_key` before every branch:
                //
                //   shift(raw) = shift(raw ^ key) ^ shift(key)
                //
                // Fold that constant branch delta into the terminal XOR so
                // the recovered program preserves the observed data flow.
                let final_xor = final_xor ^ (xor_key.wrapping_shl(shift_left) & left_mask);
                programs.insert(crate::engine::BitMix32 {
                    xor_key,
                    rotate_right,
                    shift_left,
                    left_mask,
                    shift_right: 0,
                    right_mask: 0,
                    final_xor,
                });
            }
        }

        // A current protected-header consumer emits the same masked-left
        // split with two independent instructions scheduled between data-flow
        // steps. It also masks the raw seed before shifting it, instead of
        // shifting first and masking afterward. Canonicalize both spellings to
        // BitMix32 while keeping the register roles and short instruction gaps
        // closed.
        for index in 0..instructions.len() {
            let Some((rotate_register, seed)) = instructions
                .get(index)
                .and_then(|instruction| binary_registers(instruction, Mnemonic::Mov))
            else {
                continue;
            };
            if rotate_register == seed || !is_gpr32(rotate_register) || !is_gpr32(seed) {
                continue;
            }
            let Some((xor_target, xor_key)) = instructions
                .get(index + 1)
                .and_then(|instruction| register_immediate(instruction, Mnemonic::Xor))
                .filter(|(target, _)| *target == rotate_register)
            else {
                continue;
            };
            debug_assert_eq!(xor_target, rotate_register);
            let Some(rotate_index) =
                next_instruction_index(&instructions, index + 2, 4, |instruction| {
                    register_immediate(instruction, Mnemonic::Ror)
                        .is_some_and(|(target, count)| target == rotate_register && count < 32)
                })
            else {
                continue;
            };
            let (_, rotate_right) =
                register_immediate(&instructions[rotate_index], Mnemonic::Ror).unwrap();
            let Some(mask_index) =
                next_instruction_index(&instructions, rotate_index + 1, 3, |instruction| {
                    register_immediate(instruction, Mnemonic::And)
                        .is_some_and(|(target, _)| target == seed)
                })
            else {
                continue;
            };
            let (_, seed_mask) =
                register_immediate(&instructions[mask_index], Mnemonic::And).unwrap();
            let Some(shift_index) =
                next_instruction_index(&instructions, mask_index + 1, 2, |instruction| {
                    register_immediate(instruction, Mnemonic::Shl)
                        .is_some_and(|(target, count)| target == seed && count < 32)
                })
            else {
                continue;
            };
            let (_, shift_left) =
                register_immediate(&instructions[shift_index], Mnemonic::Shl).unwrap();
            let Some(merge_index) =
                next_instruction_index(&instructions, shift_index + 1, 2, |instruction| {
                    binary_registers(instruction, Mnemonic::Xor) == Some((rotate_register, seed))
                })
            else {
                continue;
            };
            let Some(final_index) =
                next_instruction_index(&instructions, merge_index + 1, 4, |instruction| {
                    register_immediate(instruction, Mnemonic::Xor)
                        .is_some_and(|(target, _)| target == rotate_register)
                })
            else {
                continue;
            };
            let (_, observed_final_xor) =
                register_immediate(&instructions[final_index], Mnemonic::Xor).unwrap();
            let shifted_mask = seed_mask.wrapping_shl(shift_left);
            let branch_delta = (xor_key & seed_mask).wrapping_shl(shift_left);
            programs.insert(crate::engine::BitMix32 {
                xor_key,
                rotate_right,
                shift_left,
                left_mask: shifted_mask,
                shift_right: 0,
                right_mask: 0,
                final_xor: observed_final_xor ^ branch_delta,
            });
        }

        // The companion word uses the right-mask/left-shift split already
        // accepted above, but a hoisted pointer-key MOV is scheduled between
        // the terminal fold and its final register merge. Preserve the exact
        // word data flow while tolerating that one independent instruction.
        for index in 0..instructions.len().saturating_sub(9) {
            let Some((seed, xor_key)) = register_immediate(&instructions[index], Mnemonic::Xor)
                .filter(|(register, _)| is_gpr32(*register))
            else {
                continue;
            };
            let Some((right_register, right_source)) =
                binary_registers(&instructions[index + 1], Mnemonic::Mov)
            else {
                continue;
            };
            let Some((rotate_register, rotate_source)) =
                binary_registers(&instructions[index + 2], Mnemonic::Mov)
            else {
                continue;
            };
            let Some((right_target, shift_right)) =
                register_immediate(&instructions[index + 3], Mnemonic::Shr)
            else {
                continue;
            };
            let Some((mask_target, right_mask)) =
                register_immediate(&instructions[index + 4], Mnemonic::And)
            else {
                continue;
            };
            let Some((left_target, shift_left)) =
                register_immediate(&instructions[index + 5], Mnemonic::Shl)
            else {
                continue;
            };
            let Some((fold_target, fold_source)) =
                binary_registers(&instructions[index + 6], Mnemonic::Or)
            else {
                continue;
            };
            let Some((rotate_target, rotate_right)) =
                register_immediate(&instructions[index + 7], Mnemonic::Ror)
            else {
                continue;
            };
            let Some((final_target, final_xor)) =
                register_immediate(&instructions[index + 8], Mnemonic::Xor)
            else {
                continue;
            };
            let Some(_merge_index) =
                next_instruction_index(&instructions, index + 9, 3, |instruction| {
                    binary_registers(instruction, Mnemonic::Xor)
                        == Some((rotate_register, right_register))
                })
            else {
                continue;
            };
            if right_source != seed
                || rotate_source != seed
                || right_target != right_register
                || mask_target != right_register
                || left_target != seed
                || fold_target != right_register
                || fold_source != seed
                || rotate_target != rotate_register
                || final_target != right_register
                || shift_right >= 32
                || shift_left >= 32
                || rotate_right >= 32
            {
                continue;
            }
            programs.insert(crate::engine::BitMix32 {
                xor_key,
                rotate_right,
                shift_left,
                left_mask: u32::MAX,
                shift_right,
                right_mask,
                final_xor,
            });
        }

        for index in 0..instructions.len() {
            let Some((seed, xor_key)) = instructions
                .get(index)
                .and_then(|instruction| register_immediate(instruction, Mnemonic::Xor))
                .filter(|(register, _)| is_gpr32(*register))
            else {
                continue;
            };

            // x is split into masked right-shift, left-shift, and rotate
            // branches, then recombined. This is the current InternalIndex
            // consumer shape.
            if let Some(window) = instructions.get(index..index.saturating_add(10))
                && window.len() == 10
            {
                let copy_right = binary_registers(&window[1], Mnemonic::Mov);
                let copy_rotate = binary_registers(&window[2], Mnemonic::Mov);
                let shift_right = register_immediate(&window[3], Mnemonic::Shr);
                let right_mask = register_immediate(&window[4], Mnemonic::And);
                let shift_left = register_immediate(&window[5], Mnemonic::Shl);
                let merge_shift = binary_registers(&window[6], Mnemonic::Or);
                let rotate = register_immediate(&window[7], Mnemonic::Ror);
                let final_xor = register_immediate(&window[8], Mnemonic::Xor);
                let merge_final = binary_registers(&window[9], Mnemonic::Xor);
                if let (
                    Some((right, right_source)),
                    Some((rotate_register, rotate_source)),
                    Some((right_shift_register, right_shift)),
                    Some((mask_register, mask)),
                    Some((left_register, left_shift)),
                    Some((merge_register, merge_source)),
                    Some((rotate_target, rotate_right)),
                    Some((final_register, final_value)),
                    Some((output, final_source)),
                ) = (
                    copy_right,
                    copy_rotate,
                    shift_right,
                    right_mask,
                    shift_left,
                    merge_shift,
                    rotate,
                    final_xor,
                    merge_final,
                ) && right_source == seed
                    && rotate_source == seed
                    && right_shift_register == right
                    && mask_register == right
                    && left_register == seed
                    && merge_register == right
                    && merge_source == seed
                    && rotate_target == rotate_register
                    && final_register == right
                    && output == rotate_register
                    && final_source == right
                    && rotate_right < 32
                    && left_shift < 32
                    && right_shift < 32
                {
                    programs.insert(crate::engine::BitMix32 {
                        xor_key,
                        rotate_right,
                        shift_left: left_shift,
                        left_mask: u32::MAX,
                        shift_right: right_shift,
                        right_mask: mask,
                        final_xor: final_value,
                    });
                }
            }

            // A second current shape rotates one branch directly and masks a
            // shifted copy. A mask may be materialized immediately before the
            // AND or may already be live from the preceding companion decoder.
            let Some((rotate_register, _rotate_source)) = instructions
                .get(index + 1)
                .and_then(|instruction| binary_registers(instruction, Mnemonic::Mov))
                .filter(|(_, source)| *source == seed)
            else {
                continue;
            };
            let Some((rotate_target, rotate_right)) = instructions
                .get(index + 2)
                .and_then(|instruction| register_immediate(instruction, Mnemonic::Ror))
                .filter(|(target, count)| *target == rotate_register && *count < 32)
            else {
                continue;
            };
            debug_assert_eq!(rotate_target, rotate_register);
            let Some((left_target, shift_left)) = instructions
                .get(index + 3)
                .and_then(|instruction| register_immediate(instruction, Mnemonic::Shl))
                .filter(|(target, count)| *target == seed && *count < 32)
            else {
                continue;
            };
            debug_assert_eq!(left_target, seed);
            let mut cursor = index + 4;
            let mut materialized_mask = None;
            if let Some((mask_register, mask)) = instructions
                .get(cursor)
                .and_then(|instruction| register_immediate(instruction, Mnemonic::Mov))
            {
                materialized_mask = Some((mask_register, mask));
                cursor += 1;
            }
            let Some((and_target, mask_register)) = instructions
                .get(cursor)
                .and_then(|instruction| binary_registers(instruction, Mnemonic::And))
                .filter(|(target, _)| *target == seed)
            else {
                continue;
            };
            debug_assert_eq!(and_target, seed);
            let mask = materialized_mask
                .filter(|(register, _)| *register == mask_register)
                .map(|(_, value)| value)
                .or_else(|| {
                    instructions[..cursor].iter().rev().find_map(|instruction| {
                        register_immediate(instruction, Mnemonic::Mov)
                            .filter(|(register, _)| *register == mask_register)
                            .map(|(_, value)| value)
                    })
                });
            let Some(mask) = mask else {
                continue;
            };
            let Some((output, shifted_source)) = instructions
                .get(cursor + 1)
                .and_then(|instruction| binary_registers(instruction, Mnemonic::Xor))
                .filter(|(target, source)| *target == rotate_register && *source == seed)
            else {
                continue;
            };
            debug_assert_eq!(output, rotate_register);
            debug_assert_eq!(shifted_source, seed);
            let Some((final_target, final_xor)) = instructions
                .get(cursor + 2)
                .and_then(|instruction| register_immediate(instruction, Mnemonic::Xor))
                .filter(|(target, _)| *target == rotate_register)
            else {
                continue;
            };
            debug_assert_eq!(final_target, rotate_register);
            programs.insert(crate::engine::BitMix32 {
                xor_key,
                rotate_right,
                shift_left,
                left_mask: mask,
                shift_right: 0,
                right_mask: 0,
                final_xor,
            });
        }

        // The refreshed protected-header consumer overlaps two independent
        // split word programs. One program's key and terminal XOR may be
        // scheduled between the other program's copies and shifts. Follow
        // each keyed seed through a bounded register-local graph instead of
        // requiring all ten operations to remain adjacent.
        for key_index in 0..instructions.len() {
            let Some((seed, xor_key)) = instructions
                .get(key_index)
                .and_then(|instruction| register_immediate(instruction, Mnemonic::Xor))
                .filter(|(register, _)| is_gpr32(*register))
            else {
                continue;
            };
            let end = key_index.saturating_add(48).min(instructions.len());
            for right_copy_index in key_index + 1..end {
                let Some((right_register, right_source)) =
                    binary_registers(&instructions[right_copy_index], Mnemonic::Mov)
                else {
                    continue;
                };
                if right_source != seed || right_register == seed || !is_gpr32(right_register) {
                    continue;
                }
                for rotate_copy_index in key_index + 1..end {
                    let Some((rotate_register, rotate_source)) =
                        binary_registers(&instructions[rotate_copy_index], Mnemonic::Mov)
                    else {
                        continue;
                    };
                    if rotate_source != seed
                        || rotate_register == seed
                        || rotate_register == right_register
                        || !is_gpr32(rotate_register)
                    {
                        continue;
                    }
                    let Some(right_shift_index) = (right_copy_index + 1..end).find(|candidate| {
                        register_immediate(&instructions[*candidate], Mnemonic::Shr)
                            .is_some_and(|(target, count)| target == right_register && count < 32)
                    }) else {
                        continue;
                    };
                    let (_, shift_right) =
                        register_immediate(&instructions[right_shift_index], Mnemonic::Shr)
                            .unwrap();
                    let Some(mask_index) = (right_shift_index + 1..end).find(|candidate| {
                        register_immediate(&instructions[*candidate], Mnemonic::And)
                            .is_some_and(|(target, _)| target == right_register)
                    }) else {
                        continue;
                    };
                    let (_, right_mask) =
                        register_immediate(&instructions[mask_index], Mnemonic::And).unwrap();
                    let Some(left_shift_index) = (key_index + 1..end).find(|candidate| {
                        register_immediate(&instructions[*candidate], Mnemonic::Shl)
                            .is_some_and(|(target, count)| target == seed && count < 32)
                    }) else {
                        continue;
                    };
                    let (_, shift_left) =
                        register_immediate(&instructions[left_shift_index], Mnemonic::Shl).unwrap();
                    let Some(fold_index) =
                        (mask_index.max(left_shift_index) + 1..end).find(|candidate| {
                            binary_registers(&instructions[*candidate], Mnemonic::Or)
                                == Some((right_register, seed))
                        })
                    else {
                        continue;
                    };
                    let Some(rotate_index) = (rotate_copy_index + 1..end).find(|candidate| {
                        register_immediate(&instructions[*candidate], Mnemonic::Ror)
                            .is_some_and(|(target, count)| target == rotate_register && count < 32)
                    }) else {
                        continue;
                    };
                    let (_, rotate_right) =
                        register_immediate(&instructions[rotate_index], Mnemonic::Ror).unwrap();
                    let Some(merge_index) =
                        (fold_index.max(rotate_index) + 1..end).find(|candidate| {
                            binary_registers(&instructions[*candidate], Mnemonic::Xor)
                                == Some((rotate_register, right_register))
                        })
                    else {
                        continue;
                    };
                    let right_final = (fold_index + 1..merge_index).find_map(|candidate| {
                        register_immediate(&instructions[candidate], Mnemonic::Xor)
                            .filter(|(target, _)| *target == right_register)
                            .map(|(_, value)| value)
                    });
                    let merged_final =
                        (merge_index + 1..end.min(merge_index + 7)).find_map(|candidate| {
                            register_immediate(&instructions[candidate], Mnemonic::Xor)
                                .filter(|(target, _)| *target == rotate_register)
                                .map(|(_, value)| value)
                        });
                    let Some(final_xor) = right_final.or(merged_final) else {
                        continue;
                    };
                    programs.insert(crate::engine::BitMix32 {
                        xor_key,
                        rotate_right,
                        shift_left,
                        left_mask: u32::MAX,
                        shift_right,
                        right_mask,
                        final_xor,
                    });
                }
            }
        }

        // Recognize a synthesized rotate followed by an XOR fold. This is an
        // algebraically equivalent spelling used by another current FName
        // consumer and gives a canonical BitMix32 instead of an address-bound
        // special case.
        for index in 0..instructions.len().saturating_sub(8) {
            let Some((seed, xor_key)) = register_immediate(&instructions[index], Mnemonic::Xor)
            else {
                continue;
            };
            let Some((rotate_register, source)) =
                binary_registers(&instructions[index + 1], Mnemonic::Mov)
            else {
                continue;
            };
            let Some((left_target, synth_left)) =
                register_immediate(&instructions[index + 2], Mnemonic::Shl)
            else {
                continue;
            };
            let Some((right_target, rotate_right)) =
                register_immediate(&instructions[index + 3], Mnemonic::Shr)
            else {
                continue;
            };
            let Some((merge_target, merge_source)) =
                binary_registers(&instructions[index + 4], Mnemonic::Or)
            else {
                continue;
            };
            let Some((output, output_source)) =
                binary_registers(&instructions[index + 5], Mnemonic::Mov)
            else {
                continue;
            };
            let Some((fold_target, fold_left)) =
                register_immediate(&instructions[index + 6], Mnemonic::Shl)
            else {
                continue;
            };
            let Some((xor_target, xor_source)) =
                binary_registers(&instructions[index + 7], Mnemonic::Xor)
            else {
                continue;
            };
            let Some((final_target, final_xor)) =
                register_immediate(&instructions[index + 8], Mnemonic::Xor)
            else {
                continue;
            };
            if source == seed
                && left_target == rotate_register
                && right_target == seed
                && synth_left + rotate_right == 32
                && merge_target == rotate_register
                && merge_source == seed
                && output_source == rotate_register
                && fold_target == output
                && xor_target == output
                && xor_source == rotate_register
                && final_target == output
                && let Some(program) =
                    rotate_fold_word_program(xor_key, rotate_right, fold_left, final_xor)
            {
                programs.insert(program);
            }
        }
    }
    let mut programs = programs.into_iter().collect::<Vec<_>>();
    programs.sort_by_key(|program| {
        (
            program.xor_key,
            program.rotate_right,
            program.shift_left,
            program.left_mask,
            program.shift_right,
            program.right_mask,
            program.final_xor,
        )
    });
    programs.truncate(MAX_WORD_DECODER_PROGRAMS);
    programs
}

fn decoded_pointer_programs(
    captured_module: &crate::bootstrap::CapturedModule,
) -> Vec<crate::engine::BitMix64> {
    let mut ordered = ordered_pointer_programs(captured_module);
    ordered.extend(split_register_pointer_programs(captured_module));
    ordered.extend(simple_split_and_shl_pointer_programs(captured_module));
    ordered.extend(simple_split_terminal_mov_pointer_programs(captured_module));
    if !ordered.is_empty() {
        ordered.sort_by_key(|program| {
            (
                program.xor_key,
                program.rotate_right,
                program.shift_left,
                program.left_mask,
                program.shift_right,
                program.right_mask,
                program.final_xor,
            )
        });
        ordered.dedup();
        return ordered;
    }
    use iced_x86::{Decoder, DecoderOptions, Mnemonic, OpKind, Register};

    #[derive(Default)]
    struct Facts {
        xors: Vec<(Register, u64)>,
        rors: Vec<(Register, u32)>,
        shls: Vec<(Register, u32)>,
        shrs: Vec<(Register, u32)>,
        ands: Vec<(Register, u64)>,
    }
    let mut facts = Facts::default();
    for section in &captured_module.sections {
        let mut constants = std::collections::HashMap::<Register, u64>::new();
        let mut decoder = Decoder::with_ip(
            64,
            &section.bytes,
            u64::from(section.rva),
            DecoderOptions::NONE,
        );
        while decoder.can_decode() {
            let instruction = decoder.decode();
            if instruction.is_invalid() || instruction.op_kind(0) != OpKind::Register {
                continue;
            }
            let target = instruction.op_register(0);
            if !is_gpr64(target) {
                continue;
            }
            let immediate = match instruction.op_kind(1) {
                OpKind::Immediate8 | OpKind::Immediate8to16 | OpKind::Immediate8to32 => {
                    Some(u64::from(instruction.immediate8()))
                }
                OpKind::Immediate32 | OpKind::Immediate32to64 => {
                    Some(u64::from(instruction.immediate32()))
                }
                OpKind::Immediate64 => Some(instruction.immediate64()),
                _ => None,
            };
            if instruction.mnemonic() == Mnemonic::Mov {
                if let Some(value) = immediate {
                    constants.insert(target, value);
                } else {
                    constants.remove(&target);
                }
                continue;
            }
            let register_constant = (instruction.op_kind(1) == OpKind::Register)
                .then(|| instruction.op_register(1))
                .and_then(|source| constants.get(&source).copied());
            match instruction.mnemonic() {
                Mnemonic::Xor => {
                    if let Some(value) = immediate.or(register_constant) {
                        facts.xors.push((target, value));
                    }
                }
                Mnemonic::And => {
                    if let Some(value) = immediate.or(register_constant) {
                        facts.ands.push((target, value));
                    }
                }
                Mnemonic::Ror => {
                    if let Some(value) = immediate {
                        facts.rors.push((target, value as u32));
                    }
                }
                Mnemonic::Shl => {
                    if let Some(value) = immediate {
                        facts.shls.push((target, value as u32));
                    }
                }
                Mnemonic::Shr => {
                    if let Some(value) = immediate {
                        facts.shrs.push((target, value as u32));
                    }
                }
                _ => {}
            }
            constants.remove(&target);
        }
    }
    let mut programs = HashSet::new();
    for (register, xor_key) in &facts.xors {
        for (_, final_xor) in &facts.xors {
            for (_, rotate_right) in facts.rors.iter().filter(|(target, _)| target == register) {
                for (_, shift_left) in facts.shls.iter().filter(|(target, _)| target == register) {
                    for (_, left_mask) in facts.ands.iter().filter(|(target, _)| target == register)
                    {
                        for (_, shift_right) in
                            facts.shrs.iter().filter(|(target, _)| target == register)
                        {
                            for (_, right_mask) in
                                facts.ands.iter().filter(|(target, _)| target == register)
                            {
                                programs.insert(crate::engine::BitMix64 {
                                    xor_key: *xor_key,
                                    rotate_right: *rotate_right,
                                    shift_left: *shift_left,
                                    left_mask: *left_mask,
                                    shift_right: *shift_right,
                                    right_mask: *right_mask,
                                    final_xor: *final_xor,
                                });
                                if programs.len() >= MAX_POINTER_DECODER_PROGRAMS {
                                    let mut programs = programs.into_iter().collect::<Vec<_>>();
                                    programs.sort_by_key(|program| {
                                        (
                                            program.xor_key,
                                            program.rotate_right,
                                            program.shift_left,
                                            program.left_mask,
                                            program.shift_right,
                                            program.right_mask,
                                            program.final_xor,
                                        )
                                    });
                                    return programs;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let mut programs = programs.into_iter().collect::<Vec<_>>();
    programs.sort_by_key(|program| {
        (
            program.xor_key,
            program.rotate_right,
            program.shift_left,
            program.left_mask,
            program.shift_right,
            program.right_mask,
            program.final_xor,
        )
    });
    programs
}

/// Retain the UObject member displacement that supplied each decoded pointer
/// program. A transform is not role evidence by itself: applying the valid
/// Class transform to Outer (or vice versa) can still manufacture a coherent
/// registry closure when a build uses terminal pointer sentinels.
fn pointer_program_source_offsets(
    captured_module: &crate::bootstrap::CapturedModule,
    programs: &[crate::engine::BitMix64],
) -> BTreeMap<crate::engine::BitMix64, BTreeSet<usize>> {
    use iced_x86::{Decoder, DecoderOptions, Mnemonic, OpKind, Register};

    let mut sources = BTreeMap::<crate::engine::BitMix64, BTreeSet<usize>>::new();
    for section in &captured_module.sections {
        let mut decoder = Decoder::with_ip(
            64,
            &section.bytes,
            u64::from(section.rva),
            DecoderOptions::NONE,
        );
        let mut instructions = Vec::new();
        while decoder.can_decode() {
            let instruction = decoder.decode();
            if instruction.is_invalid() {
                break;
            }
            instructions.push(instruction);
        }
        for index in 0..instructions.len() {
            let Some((target, xor_key)) = xor_register_constant(&instructions, index) else {
                continue;
            };
            if !is_gpr64(target) {
                continue;
            }
            let matching = programs
                .iter()
                .copied()
                .filter(|program| program.xor_key == xor_key)
                .collect::<Vec<_>>();
            if matching.is_empty() {
                continue;
            }
            let mut origin = target;
            let mut member_offset = None;
            for instruction in instructions[index.saturating_sub(32)..index].iter().rev() {
                if instruction.mnemonic() != Mnemonic::Mov
                    || instruction.op_kind(0) != OpKind::Register
                    || instruction.op_register(0) != origin
                {
                    continue;
                }
                match instruction.op_kind(1) {
                    OpKind::Register => {
                        let source = instruction.op_register(1);
                        if !is_gpr64(source) {
                            break;
                        }
                        origin = source;
                    }
                    OpKind::Memory => {
                        let displacement = instruction.memory_displacement64();
                        if instruction.memory_base() != Register::RIP
                            && instruction.memory_base() != Register::EIP
                            && displacement <= 0x40
                        {
                            member_offset = usize::try_from(displacement).ok();
                        }
                        break;
                    }
                    _ => break,
                }
            }
            let Some(member_offset) = member_offset else {
                continue;
            };
            for program in matching {
                sources.entry(program).or_default().insert(member_offset);
            }
        }
    }
    sources
}

fn pointer_program_applies_to_offset(
    sources: &BTreeMap<crate::engine::BitMix64, BTreeSet<usize>>,
    decoder: Option<crate::engine::BitMix64>,
    offset: usize,
) -> bool {
    decoder.is_none_or(|program| {
        sources
            .get(&program)
            .is_none_or(|offsets| offsets.contains(&offset))
    })
}

/// Identify pointer programs whose decoded value is compared with another
/// UObject in the catalog-authorized linker window. In the current linker this
/// comparison proves that a field belongs to its owning aggregate, so it is
/// independent `Outer`-role evidence. A generic register comparison must not be
/// promoted to Class evidence: doing so reverses Class and Outer while both
/// pointer graphs can still close over the bounded registry cohort.
fn owner_comparison_pointer_programs(
    captured_module: &crate::bootstrap::CapturedModule,
    programs: &[crate::engine::BitMix64],
) -> BTreeSet<crate::engine::BitMix64> {
    use iced_x86::{Decoder, DecoderOptions, Mnemonic, OpKind};

    let mut owner_programs = BTreeSet::new();
    for section in &captured_module.sections {
        let mut decoder = Decoder::with_ip(
            64,
            &section.bytes,
            u64::from(section.rva),
            DecoderOptions::NONE,
        );
        let mut instructions = Vec::new();
        while decoder.can_decode() {
            let instruction = decoder.decode();
            if instruction.is_invalid() {
                break;
            }
            instructions.push(instruction);
        }
        for index in 0..instructions.len() {
            let Some((decoded_register, xor_key)) = xor_register_constant(&instructions, index)
            else {
                continue;
            };
            if !is_gpr64(decoded_register) {
                continue;
            }
            let compared_as_object = instructions
                [index + 1..index.saturating_add(24).min(instructions.len())]
                .iter()
                .any(|instruction| {
                    instruction.mnemonic() == Mnemonic::Cmp
                        && instruction.op_kind(0) == OpKind::Register
                        && instruction.op_kind(1) == OpKind::Register
                        && ((instruction.op_register(0) == decoded_register
                            && is_gpr64(instruction.op_register(1)))
                            || (instruction.op_register(1) == decoded_register
                                && is_gpr64(instruction.op_register(0))))
                });
            if compared_as_object {
                owner_programs.extend(
                    programs
                        .iter()
                        .copied()
                        .filter(|program| program.xor_key == xor_key),
                );
            }
        }
    }
    owner_programs
}

fn ordered_pointer_programs(
    captured_module: &crate::bootstrap::CapturedModule,
) -> Vec<crate::engine::BitMix64> {
    use iced_x86::{Decoder, DecoderOptions, Mnemonic, OpKind, Register};

    #[derive(Clone, Copy)]
    struct Op {
        register: Register,
        mnemonic: Mnemonic,
        immediate: u64,
    }

    let mut programs = HashSet::new();
    for section in &captured_module.sections {
        let mut decoder = Decoder::with_ip(
            64,
            &section.bytes,
            u64::from(section.rva),
            DecoderOptions::NONE,
        );
        let mut operations = Vec::new();
        while decoder.can_decode() {
            let instruction = decoder.decode();
            if instruction.is_invalid()
                || instruction.op_kind(0) != OpKind::Register
                || !matches!(
                    instruction.op_kind(1),
                    OpKind::Immediate8
                        | OpKind::Immediate8to16
                        | OpKind::Immediate8to32
                        | OpKind::Immediate32
                        | OpKind::Immediate32to64
                        | OpKind::Immediate64
                )
                || !matches!(
                    instruction.mnemonic(),
                    Mnemonic::Xor | Mnemonic::Ror | Mnemonic::Shl | Mnemonic::Shr | Mnemonic::And
                )
            {
                continue;
            }
            let immediate = match instruction.op_kind(1) {
                OpKind::Immediate64 => instruction.immediate64(),
                _ => u64::from(instruction.immediate32()),
            };
            let register = instruction.op_register(0);
            if !is_gpr64(register) {
                continue;
            }
            operations.push(Op {
                register,
                mnemonic: instruction.mnemonic(),
                immediate,
            });
        }
        for window in operations.windows(7) {
            let [
                xor_key,
                rotate,
                shift_left,
                left_mask,
                shift_right,
                right_mask,
                final_xor,
            ] = window
            else {
                continue;
            };
            if [
                xor_key.mnemonic,
                rotate.mnemonic,
                shift_left.mnemonic,
                left_mask.mnemonic,
                shift_right.mnemonic,
                right_mask.mnemonic,
                final_xor.mnemonic,
            ] != [
                Mnemonic::Xor,
                Mnemonic::Ror,
                Mnemonic::Shl,
                Mnemonic::And,
                Mnemonic::Shr,
                Mnemonic::And,
                Mnemonic::Xor,
            ] || [
                rotate.register,
                shift_left.register,
                left_mask.register,
                shift_right.register,
                right_mask.register,
                final_xor.register,
            ]
            .iter()
            .any(|register| *register != xor_key.register)
                || rotate.immediate >= 64
                || shift_left.immediate >= 64
                || shift_right.immediate >= 64
            {
                continue;
            }
            programs.insert(crate::engine::BitMix64 {
                xor_key: xor_key.immediate,
                rotate_right: rotate.immediate as u32,
                shift_left: shift_left.immediate as u32,
                left_mask: left_mask.immediate,
                shift_right: shift_right.immediate as u32,
                right_mask: right_mask.immediate,
                final_xor: final_xor.immediate,
            });
        }
    }
    let mut programs = programs.into_iter().collect::<Vec<_>>();
    programs.sort_by_key(|program| {
        (
            program.xor_key,
            program.rotate_right,
            program.shift_left,
            program.left_mask,
            program.shift_right,
            program.right_mask,
            program.final_xor,
        )
    });
    programs
}

fn immediate_u64(instruction: &iced_x86::Instruction) -> Option<u64> {
    use iced_x86::OpKind;
    match instruction.op_kind(1) {
        OpKind::Immediate8 | OpKind::Immediate8to16 | OpKind::Immediate8to32 => {
            Some(u64::from(instruction.immediate8()))
        }
        OpKind::Immediate32 => Some(u64::from(instruction.immediate32())),
        OpKind::Immediate32to64 => Some(instruction.immediate32to64() as u64),
        OpKind::Immediate64 => Some(instruction.immediate64()),
        _ => None,
    }
}

fn register_immediate_u64(
    instruction: &iced_x86::Instruction,
    mnemonic: iced_x86::Mnemonic,
) -> Option<(iced_x86::Register, u64)> {
    use iced_x86::OpKind;
    if instruction.mnemonic() != mnemonic || instruction.op_kind(0) != OpKind::Register {
        return None;
    }
    Some((instruction.op_register(0), immediate_u64(instruction)?))
}

fn register_constant_before(
    instructions: &[iced_x86::Instruction],
    before: usize,
    register: iced_x86::Register,
) -> Option<u64> {
    use iced_x86::{Mnemonic, OpKind};
    instructions[..before]
        .iter()
        .rev()
        .take(32)
        .find_map(|instruction| {
            (instruction.op_kind(0) == OpKind::Register && instruction.op_register(0) == register)
                .then(|| {
                    (instruction.mnemonic() == Mnemonic::Mov)
                        .then(|| immediate_u64(instruction))
                        .flatten()
                })
                .flatten()
        })
}

fn xor_register_constant(
    instructions: &[iced_x86::Instruction],
    index: usize,
) -> Option<(iced_x86::Register, u64)> {
    use iced_x86::{Mnemonic, OpKind};
    let instruction = instructions.get(index)?;
    if instruction.mnemonic() != Mnemonic::Xor || instruction.op_kind(0) != OpKind::Register {
        return None;
    }
    let target = instruction.op_register(0);
    let value = immediate_u64(instruction).or_else(|| {
        (instruction.op_kind(1) == OpKind::Register)
            .then(|| register_constant_before(instructions, index, instruction.op_register(1)))
            .flatten()
    })?;
    Some((target, value))
}

fn and_register_constant(
    instructions: &[iced_x86::Instruction],
    index: usize,
) -> Option<(iced_x86::Register, u64)> {
    use iced_x86::{Mnemonic, OpKind};
    let instruction = instructions.get(index)?;
    if instruction.mnemonic() != Mnemonic::And || instruction.op_kind(0) != OpKind::Register {
        return None;
    }
    let target = instruction.op_register(0);
    let value = immediate_u64(instruction).or_else(|| {
        (instruction.op_kind(1) == OpKind::Register)
            .then(|| register_constant_before(instructions, index, instruction.op_register(1)))
            .flatten()
    })?;
    Some((target, value))
}

fn preceding_xor_key(
    instructions: &[iced_x86::Instruction],
    before: usize,
    target: iced_x86::Register,
) -> Option<u64> {
    (before.saturating_sub(64)..before).rev().find_map(|index| {
        xor_register_constant(instructions, index)
            .filter(|(register, _)| *register == target)
            .map(|(_, value)| value)
    })
}

/// Extract BitMix64 pointer programs shaped like the 2609.1.1.65 UObject
/// Outer decoder — same fold structure as the hoisted-constant Outer
/// shape in `split_register_pointer_programs`, but with the terminal
/// constant loaded through a `mov reg, K2` between the merge xor and the
/// final xor:
///
/// ```text
///   mov  rotate, seed
///   ror  rotate, N1
///   mov  right,  seed
///   shr  right,  M
///   and  right,  hoisted_mask
///   shl  seed,   K
///   or   right,  seed
///   xor  rotate, right          ; intermediate merge
///   mov  reg,    K2              ; terminal constant load (NEW here)
///   xor  rotate, reg             ; final xor (output = rotate)
/// ```
fn simple_split_terminal_mov_pointer_programs(
    captured_module: &crate::bootstrap::CapturedModule,
) -> Vec<crate::engine::BitMix64> {
    use iced_x86::{Decoder, DecoderOptions, Mnemonic};

    let mut programs = HashSet::new();
    for section in &captured_module.sections {
        let mut decoder = Decoder::with_ip(
            64,
            &section.bytes,
            u64::from(section.rva),
            DecoderOptions::NONE,
        );
        let mut instructions = Vec::new();
        while decoder.can_decode() {
            let instruction = decoder.decode();
            if instruction.is_invalid() {
                break;
            }
            instructions.push(instruction);
        }
        // Walk the sequence with a small step budget so an inline mask MOV
        // between shr and and doesn't break the match — some Outer emissions
        // load `mov mask_reg, K_MASK` immediately before the AND, others
        // hoist it earlier and rely on `register_constant_before` to resolve.
        for index in 0..instructions.len().saturating_sub(10) {
            let Some((rotate_register, seed)) =
                binary_registers(&instructions[index], Mnemonic::Mov)
            else {
                continue;
            };
            if !is_gpr64(rotate_register) || !is_gpr64(seed) || rotate_register == seed {
                continue;
            }
            let Some((rotate_target, rotate_right)) =
                register_immediate_u64(&instructions[index + 1], Mnemonic::Ror)
            else {
                continue;
            };
            if rotate_target != rotate_register || rotate_right >= 64 {
                continue;
            }
            let Some((right_register, right_source)) =
                binary_registers(&instructions[index + 2], Mnemonic::Mov)
            else {
                continue;
            };
            if right_source != seed || !is_gpr64(right_register) {
                continue;
            }
            let Some((shr_target, shift_right)) =
                register_immediate_u64(&instructions[index + 3], Mnemonic::Shr)
            else {
                continue;
            };
            if shr_target != right_register || shift_right >= 64 {
                continue;
            }
            // AND may be at +4 (mask hoisted / immediate) or +5 (mask loaded
            // inline at +4 and consumed by +5). Locate it.
            let (and_index, right_mask) = if let Some((target, mask)) =
                and_register_constant(&instructions, index + 4)
                && target == right_register
            {
                (index + 4, mask)
            } else if let Some((target, mask)) = and_register_constant(&instructions, index + 5)
                && target == right_register
            {
                (index + 5, mask)
            } else {
                continue;
            };
            let post_and = and_index + 1;
            let Some((shl_target, shift_left)) =
                register_immediate_u64(&instructions[post_and], Mnemonic::Shl)
            else {
                continue;
            };
            if shl_target != seed || shift_left >= 64 {
                continue;
            }
            let Some((or_target, or_source)) =
                binary_registers(&instructions[post_and + 1], Mnemonic::Or)
            else {
                continue;
            };
            if or_target != right_register || or_source != seed {
                continue;
            }
            let Some((merge_target, merge_source)) =
                binary_registers(&instructions[post_and + 2], Mnemonic::Xor)
            else {
                continue;
            };
            if merge_target != rotate_register || merge_source != right_register {
                continue;
            }
            // Terminal xor: either `xor rotate, imm` at +3, or
            // `mov reg, K2 ; xor rotate, reg` at +3/+4.
            let final_xor = if let Some((target, imm)) =
                xor_register_constant(&instructions, post_and + 3)
                && target == rotate_register
            {
                imm
            } else if let Some((final_register, imm)) =
                register_immediate_u64(&instructions[post_and + 3], Mnemonic::Mov)
                && let Some((final_target, final_source)) = binary_registers(
                    instructions
                        .get(post_and + 4)
                        .unwrap_or(&instructions[post_and + 3]),
                    Mnemonic::Xor,
                )
                && final_target == rotate_register
                && final_source == final_register
            {
                imm
            } else {
                continue;
            };
            let Some(xor_key) = preceding_xor_key(&instructions, index, seed) else {
                continue;
            };
            programs.insert(crate::engine::BitMix64 {
                xor_key,
                rotate_right: rotate_right as u32,
                shift_left: shift_left as u32,
                left_mask: u64::MAX,
                shift_right: shift_right as u32,
                right_mask,
                final_xor,
            });
        }
    }
    let mut programs: Vec<_> = programs.into_iter().collect();
    programs.sort_by_key(|program| {
        (
            program.xor_key,
            program.rotate_right,
            program.shift_left,
            program.left_mask,
            program.shift_right,
            program.right_mask,
            program.final_xor,
        )
    });
    programs
}

/// Extract BitMix64 pointer programs shaped like the 2609.1.1.65 UObject
/// Class decoder:
///
/// ```text
///   xor  seed, K1                  (preceding — sets seed = raw ^ K1)
///   mov  rotate_reg, seed
///   ror  rotate_reg, N1
///   and  seed, left_mask_imm64      ; NOTE: mask BEFORE shl
///   shl  seed, N2
///   mov  final_reg, K2
///   xor  seed, final_reg
///   xor  rotate_reg, seed           ; rotate_reg is the returned plaintext
/// ```
///
/// Distinct from `split_register_pointer_programs` because that shape uses a
/// `shr + and hoisted_mask + shl + or` right/left recombination, while this
/// shape has a single `and immediate + shl` left arm with no right arm.
/// `left_mask` is applied before the shift, which is equivalent to
/// `(value << shl) & mask` when `mask`'s low `shl` bits are already zero
/// (the observed constants satisfy that: 0xFFFFFFFFFFFFF800 with shl 21).
fn simple_split_and_shl_pointer_programs(
    captured_module: &crate::bootstrap::CapturedModule,
) -> Vec<crate::engine::BitMix64> {
    use iced_x86::{Decoder, DecoderOptions, Mnemonic};

    let mut programs = HashSet::new();
    for section in &captured_module.sections {
        let mut decoder = Decoder::with_ip(
            64,
            &section.bytes,
            u64::from(section.rva),
            DecoderOptions::NONE,
        );
        let mut instructions = Vec::new();
        while decoder.can_decode() {
            let instruction = decoder.decode();
            if instruction.is_invalid() {
                break;
            }
            instructions.push(instruction);
        }
        for index in 0..instructions.len().saturating_sub(7) {
            let Some((rotate_register, seed)) =
                binary_registers(&instructions[index], Mnemonic::Mov)
            else {
                continue;
            };
            if !is_gpr64(rotate_register) || !is_gpr64(seed) || rotate_register == seed {
                continue;
            }
            let Some((rotate_target, rotate_right)) =
                register_immediate_u64(&instructions[index + 1], Mnemonic::Ror)
            else {
                continue;
            };
            if rotate_target != rotate_register || rotate_right >= 64 {
                continue;
            }
            let Some((and_target, left_mask)) =
                register_immediate_u64(&instructions[index + 2], Mnemonic::And)
            else {
                continue;
            };
            if and_target != seed {
                continue;
            }
            let Some((shl_target, shift_left)) =
                register_immediate_u64(&instructions[index + 3], Mnemonic::Shl)
            else {
                continue;
            };
            if shl_target != seed || shift_left >= 64 {
                continue;
            }
            let Some((final_register, final_xor)) =
                register_immediate_u64(&instructions[index + 4], Mnemonic::Mov)
            else {
                continue;
            };
            if final_register == rotate_register || final_register == seed {
                continue;
            }
            let Some((xor1_target, xor1_source)) =
                binary_registers(&instructions[index + 5], Mnemonic::Xor)
            else {
                continue;
            };
            if xor1_target != seed || xor1_source != final_register {
                continue;
            }
            let Some((output_target, output_source)) =
                binary_registers(&instructions[index + 6], Mnemonic::Xor)
            else {
                continue;
            };
            if output_target != rotate_register || output_source != seed {
                continue;
            }
            let Some(xor_key) = preceding_xor_key(&instructions, index, seed) else {
                continue;
            };
            programs.insert(crate::engine::BitMix64 {
                xor_key,
                rotate_right: rotate_right as u32,
                shift_left: shift_left as u32,
                left_mask,
                shift_right: 0,
                right_mask: 0,
                final_xor,
            });
        }
    }
    let mut programs: Vec<_> = programs.into_iter().collect();
    programs.sort_by_key(|program| {
        (
            program.xor_key,
            program.rotate_right,
            program.shift_left,
            program.left_mask,
            program.shift_right,
            program.right_mask,
            program.final_xor,
        )
    });
    programs
}

fn rotate_fold_pointer_program(
    xor_key: u64,
    rotate_right: u32,
    fold_left: u32,
    final_xor: u64,
) -> Option<crate::engine::BitMix64> {
    if rotate_right == 0 || rotate_right >= 64 || fold_left == 0 || fold_left >= 64 {
        return None;
    }
    let (shift_left, left_mask, shift_right, right_mask) = if fold_left >= rotate_right {
        (
            fold_left - rotate_right,
            u64::MAX.wrapping_shl(fold_left),
            0,
            0,
        )
    } else {
        let shift_left = 64 - rotate_right + fold_left;
        let shift_right = rotate_right - fold_left;
        (
            shift_left,
            u64::MAX,
            shift_right,
            u64::MAX.wrapping_shr(shift_right) & u64::MAX.wrapping_shl(fold_left),
        )
    };
    Some(crate::engine::BitMix64 {
        xor_key,
        rotate_right,
        shift_left,
        left_mask,
        shift_right,
        right_mask,
        final_xor,
    })
}

/// Recover current 64-bit pointer programs whose rotate and shifted arms are
/// carried in separate physical registers. Constants are followed through
/// nearby MOV instructions, but the resulting recipe remains purely
/// instruction-semantic and address-independent.
fn split_register_pointer_programs(
    captured_module: &crate::bootstrap::CapturedModule,
) -> Vec<crate::engine::BitMix64> {
    use iced_x86::{Decoder, DecoderOptions, Mnemonic};

    let mut programs = HashSet::new();
    for section in &captured_module.sections {
        let mut decoder = Decoder::with_ip(
            64,
            &section.bytes,
            u64::from(section.rva),
            DecoderOptions::NONE,
        );
        let mut instructions = Vec::new();
        while decoder.can_decode() {
            let instruction = decoder.decode();
            if instruction.is_invalid() {
                break;
            }
            instructions.push(instruction);
        }

        // Direct split rotate/right-mask/left-shift recombination (Class).
        for index in 0..instructions.len().saturating_sub(10) {
            let Some((rotate_register, seed)) =
                binary_registers(&instructions[index], Mnemonic::Mov)
            else {
                continue;
            };
            if !is_gpr64(rotate_register) || !is_gpr64(seed) {
                continue;
            }
            let Some((rotate_target, rotate_right)) =
                register_immediate_u64(&instructions[index + 1], Mnemonic::Ror)
            else {
                continue;
            };
            let Some((right_register, right_source)) =
                binary_registers(&instructions[index + 2], Mnemonic::Mov)
            else {
                continue;
            };
            let Some((right_target, shift_right)) =
                register_immediate_u64(&instructions[index + 3], Mnemonic::Shr)
            else {
                continue;
            };
            let Some((mask_register, right_mask)) =
                register_immediate_u64(&instructions[index + 4], Mnemonic::Mov)
            else {
                continue;
            };
            let Some((and_target, and_source)) =
                binary_registers(&instructions[index + 5], Mnemonic::And)
            else {
                continue;
            };
            let Some((left_target, shift_left)) =
                register_immediate_u64(&instructions[index + 6], Mnemonic::Shl)
            else {
                continue;
            };
            let Some((merge_target, merge_source)) =
                binary_registers(&instructions[index + 7], Mnemonic::Or)
            else {
                continue;
            };
            let Some((final_register, final_xor)) =
                register_immediate_u64(&instructions[index + 8], Mnemonic::Mov)
            else {
                continue;
            };
            let Some((final_target, final_source)) =
                binary_registers(&instructions[index + 9], Mnemonic::Xor)
            else {
                continue;
            };
            let Some((output, output_source)) =
                binary_registers(&instructions[index + 10], Mnemonic::Xor)
            else {
                continue;
            };
            if rotate_target == rotate_register
                && right_source == seed
                && right_target == right_register
                && and_target == right_register
                && and_source == mask_register
                && left_target == seed
                && merge_target == right_register
                && merge_source == seed
                && final_target == right_register
                && final_source == final_register
                && output == rotate_register
                && output_source == right_register
                && rotate_right < 64
                && shift_left < 64
                && shift_right < 64
                && let Some(xor_key) = preceding_xor_key(&instructions, index, seed)
            {
                programs.insert(crate::engine::BitMix64 {
                    xor_key,
                    rotate_right: rotate_right as u32,
                    shift_left: shift_left as u32,
                    left_mask: u64::MAX,
                    shift_right: shift_right as u32,
                    right_mask,
                    final_xor,
                });
            }
        }

        // The current Outer consumer hoists the fold mask and terminal XOR
        // constants ahead of the loop, then recombines a rotated arm with a
        // right-mask/left-shift arm:
        //
        //   mov rotate, seed
        //   ror rotate, n
        //   mov right, seed
        //   shr right, m
        //   and right, hoisted_mask
        //   shl seed, k
        //   or  right, seed
        //   xor rotate, right
        //   xor rotate, hoisted_final
        //
        // Follow the hoisted registers through nearby constant MOVs rather
        // than making their physical register choices part of the catalog.
        for index in 0..instructions.len().saturating_sub(8) {
            let Some((rotate_register, seed)) =
                binary_registers(&instructions[index], Mnemonic::Mov)
            else {
                continue;
            };
            let Some((rotate_target, rotate_right)) =
                register_immediate_u64(&instructions[index + 1], Mnemonic::Ror)
            else {
                continue;
            };
            let Some((right_register, right_source)) =
                binary_registers(&instructions[index + 2], Mnemonic::Mov)
            else {
                continue;
            };
            let Some((right_target, shift_right)) =
                register_immediate_u64(&instructions[index + 3], Mnemonic::Shr)
            else {
                continue;
            };
            let and_instruction = &instructions[index + 4];
            let right_mask = (and_instruction.mnemonic() == Mnemonic::And
                && and_instruction.op_kind(0) == iced_x86::OpKind::Register)
                .then(|| {
                    immediate_u64(and_instruction).or_else(|| {
                        (and_instruction.op_kind(1) == iced_x86::OpKind::Register)
                            .then(|| {
                                register_constant_before(
                                    &instructions,
                                    index + 4,
                                    and_instruction.op_register(1),
                                )
                            })
                            .flatten()
                    })
                })
                .flatten();
            let Some(right_mask) = right_mask else {
                continue;
            };
            let Some((left_target, shift_left)) =
                register_immediate_u64(&instructions[index + 5], Mnemonic::Shl)
            else {
                continue;
            };
            let Some((fold_target, fold_source)) =
                binary_registers(&instructions[index + 6], Mnemonic::Or)
            else {
                continue;
            };
            let Some((merge_target, merge_source)) =
                binary_registers(&instructions[index + 7], Mnemonic::Xor)
            else {
                continue;
            };
            let Some((final_target, final_xor)) = xor_register_constant(&instructions, index + 8)
            else {
                continue;
            };
            if !is_gpr64(rotate_register)
                || !is_gpr64(seed)
                || rotate_register == seed
                || rotate_target != rotate_register
                || right_source != seed
                || right_target != right_register
                || and_instruction.op_register(0) != right_register
                || left_target != seed
                || fold_target != right_register
                || fold_source != seed
                || merge_target != rotate_register
                || merge_source != right_register
                || final_target != rotate_register
                || rotate_right == 0
                || rotate_right >= 64
                || shift_left == 0
                || shift_left >= 64
                || shift_right == 0
                || shift_right >= 64
            {
                continue;
            }
            let Some(xor_key) = preceding_xor_key(&instructions, index, seed) else {
                continue;
            };
            programs.insert(crate::engine::BitMix64 {
                xor_key,
                rotate_right: rotate_right as u32,
                shift_left: shift_left as u32,
                left_mask: u64::MAX,
                shift_right: shift_right as u32,
                right_mask,
                final_xor,
            });
        }

        // Synthesized rotate followed by an XOR fold (Outer). The rotate may
        // spell its one-bit left arm as `add seed, seed`.
        for index in 0..instructions.len().saturating_sub(4) {
            let Some((output, rotate_register)) =
                binary_registers(&instructions[index], Mnemonic::Mov)
            else {
                continue;
            };
            let Some((fold_target, fold_left)) =
                register_immediate_u64(&instructions[index + 1], Mnemonic::Shl)
            else {
                continue;
            };
            let Some((final_register, final_xor)) =
                register_immediate_u64(&instructions[index + 2], Mnemonic::Mov)
            else {
                continue;
            };
            let Some((final_target, final_source)) =
                binary_registers(&instructions[index + 3], Mnemonic::Xor)
            else {
                continue;
            };
            let Some((merge_target, merge_source)) =
                binary_registers(&instructions[index + 4], Mnemonic::Xor)
            else {
                continue;
            };
            if fold_target != output
                || final_target != output
                || final_source != final_register
                || merge_target != output
                || merge_source != rotate_register
            {
                continue;
            }
            for synth in (index.saturating_sub(32)..index).rev() {
                let Some((synth_rotate, seed)) =
                    binary_registers(&instructions[synth], Mnemonic::Mov)
                else {
                    continue;
                };
                if synth_rotate != rotate_register || synth + 3 >= instructions.len() {
                    continue;
                }
                let Some((right_target, rotate_right)) =
                    register_immediate_u64(&instructions[synth + 1], Mnemonic::Shr)
                else {
                    continue;
                };
                let left_one = binary_registers(&instructions[synth + 2], Mnemonic::Add)
                    .is_some_and(|(target, source)| target == seed && source == seed)
                    || register_immediate_u64(&instructions[synth + 2], Mnemonic::Shl)
                        .is_some_and(|(target, count)| target == seed && count == 1);
                let merge_rotate = binary_registers(&instructions[synth + 3], Mnemonic::Or);
                if right_target != rotate_register
                    || rotate_right + 1 != 64
                    || !left_one
                    || merge_rotate != Some((rotate_register, seed))
                {
                    continue;
                }
                let Some(xor_key) = preceding_xor_key(&instructions, synth, seed) else {
                    continue;
                };
                if let Some(program) = rotate_fold_pointer_program(
                    xor_key,
                    rotate_right as u32,
                    fold_left as u32,
                    final_xor,
                ) {
                    programs.insert(program);
                }
                break;
            }
        }

        // Current masked-left/rotate recombination. The optimizer preserves
        // the XORed seed in one register, masks and shifts that register for
        // the left arm, and rotates an earlier copy for the other arm:
        //
        //   mov final, imm64
        //   mov rotate, seed
        //   and seed, imm32to64
        //   shl seed, n
        //   xor seed, final
        //   ror rotate, m
        //   xor rotate, seed
        //
        // The mask applies before the shift, whereas BitMix64 stores the mask
        // applied after it, so normalize it with the same wrapping shift.
        for index in 0..instructions.len().saturating_sub(6) {
            let Some((final_register, final_xor)) =
                register_immediate_u64(&instructions[index], Mnemonic::Mov)
            else {
                continue;
            };
            let Some((rotate_register, seed)) =
                binary_registers(&instructions[index + 1], Mnemonic::Mov)
            else {
                continue;
            };
            let Some((mask_target, seed_mask)) =
                register_immediate_u64(&instructions[index + 2], Mnemonic::And)
            else {
                continue;
            };
            let Some((left_target, shift_left)) =
                register_immediate_u64(&instructions[index + 3], Mnemonic::Shl)
            else {
                continue;
            };
            let Some((final_target, final_source)) =
                binary_registers(&instructions[index + 4], Mnemonic::Xor)
            else {
                continue;
            };
            let Some((rotate_target, rotate_right)) =
                register_immediate_u64(&instructions[index + 5], Mnemonic::Ror)
            else {
                continue;
            };
            let Some((output, merge_source)) =
                binary_registers(&instructions[index + 6], Mnemonic::Xor)
            else {
                continue;
            };
            if !is_gpr64(seed)
                || !is_gpr64(rotate_register)
                || rotate_register == seed
                || mask_target != seed
                || left_target != seed
                || final_target != seed
                || final_source != final_register
                || rotate_target != rotate_register
                || output != rotate_register
                || merge_source != seed
                || shift_left == 0
                || shift_left >= 64
                || rotate_right == 0
                || rotate_right >= 64
            {
                continue;
            }
            let Some(xor_key) = preceding_xor_key(&instructions, index + 1, seed) else {
                continue;
            };
            programs.insert(crate::engine::BitMix64 {
                xor_key,
                rotate_right: rotate_right as u32,
                shift_left: shift_left as u32,
                left_mask: seed_mask.wrapping_shl(shift_left as u32),
                shift_right: 0,
                right_mask: 0,
                final_xor,
            });
        }

        // The refreshed protected-header consumer schedules independent word
        // operations between the two pointer arms. One arm keeps the raw seed
        // for a mask-before-shift fold while the copied arm receives the XOR
        // key and rotate. Follow the closed register roles across only short
        // gaps and normalize the raw-seed branch into BitMix64's keyed form.
        for index in 0..instructions.len() {
            let Some((rotate_register, seed)) = instructions
                .get(index)
                .and_then(|instruction| binary_registers(instruction, Mnemonic::Mov))
            else {
                continue;
            };
            if rotate_register == seed || !is_gpr64(rotate_register) || !is_gpr64(seed) {
                continue;
            }
            let Some(mask_index) =
                next_instruction_index(&instructions, index + 1, 5, |instruction| {
                    register_immediate_u64(instruction, Mnemonic::And)
                        .is_some_and(|(target, _)| target == seed)
                })
            else {
                continue;
            };
            let (_, seed_mask) =
                register_immediate_u64(&instructions[mask_index], Mnemonic::And).unwrap();
            let mut key_index = None;
            for candidate in index + 1..(index + 7).min(instructions.len()) {
                if xor_register_constant(&instructions, candidate)
                    .is_some_and(|(target, _)| target == rotate_register)
                {
                    key_index = Some(candidate);
                    break;
                }
            }
            let Some(key_index) = key_index else {
                continue;
            };
            let (_, xor_key) = xor_register_constant(&instructions, key_index).unwrap();
            let cursor = mask_index.max(key_index) + 1;
            let Some(shift_index) =
                next_instruction_index(&instructions, cursor, 4, |instruction| {
                    register_immediate_u64(instruction, Mnemonic::Shl)
                        .is_some_and(|(target, count)| target == seed && count < 64)
                })
            else {
                continue;
            };
            let (_, shift_left) =
                register_immediate_u64(&instructions[shift_index], Mnemonic::Shl).unwrap();
            let Some(rotate_index) =
                next_instruction_index(&instructions, shift_index + 1, 4, |instruction| {
                    register_immediate_u64(instruction, Mnemonic::Ror)
                        .is_some_and(|(target, count)| target == rotate_register && count < 64)
                })
            else {
                continue;
            };
            let (_, rotate_right) =
                register_immediate_u64(&instructions[rotate_index], Mnemonic::Ror).unwrap();
            let mut final_index = None;
            for candidate in rotate_index + 1..(rotate_index + 7).min(instructions.len()) {
                if xor_register_constant(&instructions, candidate)
                    .is_some_and(|(target, _)| target == seed)
                {
                    final_index = Some(candidate);
                    break;
                }
            }
            let Some(final_index) = final_index else {
                continue;
            };
            let (_, observed_final_xor) =
                xor_register_constant(&instructions, final_index).unwrap();
            let Some(_merge_index) =
                next_instruction_index(&instructions, final_index + 1, 4, |instruction| {
                    binary_registers(instruction, Mnemonic::Xor) == Some((rotate_register, seed))
                })
            else {
                continue;
            };
            let shifted_mask = seed_mask.wrapping_shl(shift_left as u32);
            let branch_delta = (xor_key & seed_mask).wrapping_shl(shift_left as u32);
            programs.insert(crate::engine::BitMix64 {
                xor_key,
                rotate_right: rotate_right as u32,
                shift_left: shift_left as u32,
                left_mask: shifted_mask,
                shift_right: 0,
                right_mask: 0,
                final_xor: observed_final_xor ^ branch_delta,
            });
        }

        // A second refreshed pointer program keeps both shifted branches in
        // keyed registers but schedules the left shift before the right mask.
        // This is data-flow equivalent to the existing direct split grammar.
        for key_index in 0..instructions.len() {
            let Some((seed, xor_key)) = xor_register_constant(&instructions, key_index)
                .filter(|(register, _)| is_gpr64(*register))
            else {
                continue;
            };
            let Some(rotate_copy_index) =
                next_instruction_index(&instructions, key_index + 1, 32, |instruction| {
                    binary_registers(instruction, Mnemonic::Mov)
                        .is_some_and(|(target, source)| source == seed && target != seed)
                })
            else {
                continue;
            };
            let (rotate_register, _) =
                binary_registers(&instructions[rotate_copy_index], Mnemonic::Mov).unwrap();
            let Some(right_copy_index) =
                next_instruction_index(&instructions, rotate_copy_index + 1, 3, |instruction| {
                    binary_registers(instruction, Mnemonic::Mov).is_some_and(|(target, source)| {
                        source == seed && target != seed && target != rotate_register
                    })
                })
            else {
                continue;
            };
            let (right_register, _) =
                binary_registers(&instructions[right_copy_index], Mnemonic::Mov).unwrap();
            let Some(rotate_index) =
                next_instruction_index(&instructions, right_copy_index + 1, 3, |instruction| {
                    register_immediate_u64(instruction, Mnemonic::Ror)
                        .is_some_and(|(target, count)| target == rotate_register && count < 64)
                })
            else {
                continue;
            };
            let (_, rotate_right) =
                register_immediate_u64(&instructions[rotate_index], Mnemonic::Ror).unwrap();
            let Some(right_shift_index) =
                next_instruction_index(&instructions, rotate_index + 1, 3, |instruction| {
                    register_immediate_u64(instruction, Mnemonic::Shr)
                        .is_some_and(|(target, count)| target == right_register && count < 64)
                })
            else {
                continue;
            };
            let (_, shift_right) =
                register_immediate_u64(&instructions[right_shift_index], Mnemonic::Shr).unwrap();
            let Some(left_shift_index) =
                next_instruction_index(&instructions, right_shift_index + 1, 4, |instruction| {
                    register_immediate_u64(instruction, Mnemonic::Shl)
                        .is_some_and(|(target, count)| target == seed && count < 64)
                })
            else {
                continue;
            };
            let (_, shift_left) =
                register_immediate_u64(&instructions[left_shift_index], Mnemonic::Shl).unwrap();
            let Some(mask_index) =
                next_instruction_index(&instructions, left_shift_index + 1, 3, |instruction| {
                    instruction.mnemonic() == Mnemonic::And
                        && instruction.op_register(0) == right_register
                })
            else {
                continue;
            };
            let Some((mask_target, right_mask)) = and_register_constant(&instructions, mask_index)
            else {
                continue;
            };
            if mask_target != right_register {
                continue;
            }
            let Some(fold_index) =
                next_instruction_index(&instructions, mask_index + 1, 2, |instruction| {
                    binary_registers(instruction, Mnemonic::Or) == Some((right_register, seed))
                })
            else {
                continue;
            };
            let mut final_index = None;
            for candidate in fold_index + 1..(fold_index + 4).min(instructions.len()) {
                if xor_register_constant(&instructions, candidate)
                    .is_some_and(|(target, _)| target == right_register)
                {
                    final_index = Some(candidate);
                    break;
                }
            }
            let Some(final_index) = final_index else {
                continue;
            };
            let (_, final_xor) = xor_register_constant(&instructions, final_index).unwrap();
            let Some(_merge_index) =
                next_instruction_index(&instructions, final_index + 1, 4, |instruction| {
                    binary_registers(instruction, Mnemonic::Xor)
                        == Some((rotate_register, right_register))
                })
            else {
                continue;
            };
            programs.insert(crate::engine::BitMix64 {
                xor_key,
                rotate_right: rotate_right as u32,
                shift_left: shift_left as u32,
                left_mask: u64::MAX,
                shift_right: shift_right as u32,
                right_mask,
                final_xor,
            });
        }

        // The current Class program keeps the raw value in the shifted arm,
        // applies the key only to its rotated copy, and places the terminal
        // XOR after the arms merge. Normalize the raw arm's key delta into
        // BitMix64's terminal XOR while preserving the bounded register flow.
        for index in 0..instructions.len() {
            let Some((rotate_register, seed)) = instructions
                .get(index)
                .and_then(|instruction| binary_registers(instruction, Mnemonic::Mov))
            else {
                continue;
            };
            if rotate_register == seed || !is_gpr64(rotate_register) || !is_gpr64(seed) {
                continue;
            }
            let end = index.saturating_add(16).min(instructions.len());
            let Some(key_index) = (index + 1..end).find(|candidate| {
                xor_register_constant(&instructions, *candidate)
                    .is_some_and(|(target, _)| target == rotate_register)
            }) else {
                continue;
            };
            let (_, xor_key) = xor_register_constant(&instructions, key_index).unwrap();
            let Some(mask_index) = (index + 1..end).find(|candidate| {
                register_immediate_u64(&instructions[*candidate], Mnemonic::And)
                    .is_some_and(|(target, _)| target == seed)
            }) else {
                continue;
            };
            let (_, seed_mask) =
                register_immediate_u64(&instructions[mask_index], Mnemonic::And).unwrap();
            let Some(shift_index) = (mask_index + 1..end).find(|candidate| {
                register_immediate_u64(&instructions[*candidate], Mnemonic::Shl)
                    .is_some_and(|(target, count)| target == seed && count < 64)
            }) else {
                continue;
            };
            let (_, shift_left) =
                register_immediate_u64(&instructions[shift_index], Mnemonic::Shl).unwrap();
            let Some(rotate_index) = (key_index + 1..end).find(|candidate| {
                register_immediate_u64(&instructions[*candidate], Mnemonic::Ror)
                    .is_some_and(|(target, count)| target == rotate_register && count < 64)
            }) else {
                continue;
            };
            let (_, rotate_right) =
                register_immediate_u64(&instructions[rotate_index], Mnemonic::Ror).unwrap();
            let Some(merge_index) = (shift_index.max(rotate_index) + 1..end).find(|candidate| {
                binary_registers(&instructions[*candidate], Mnemonic::Xor)
                    == Some((rotate_register, seed))
            }) else {
                continue;
            };
            let Some(final_index) = (merge_index + 1..end).find(|candidate| {
                xor_register_constant(&instructions, *candidate)
                    .is_some_and(|(target, _)| target == rotate_register)
            }) else {
                continue;
            };
            let (_, observed_final_xor) =
                xor_register_constant(&instructions, final_index).unwrap();
            let shifted_mask = seed_mask.wrapping_shl(shift_left as u32);
            let branch_delta = (xor_key & seed_mask).wrapping_shl(shift_left as u32);
            programs.insert(crate::engine::BitMix64 {
                xor_key,
                rotate_right: rotate_right as u32,
                shift_left: shift_left as u32,
                left_mask: shifted_mask,
                shift_right: 0,
                right_mask: 0,
                final_xor: observed_final_xor ^ branch_delta,
            });
        }

        // A keyed split pointer program may copy the right-shift arm before
        // or after the rotate arm. Classify the copies by their subsequent
        // operations so instruction scheduling cannot change the recipe.
        for key_index in 0..instructions.len() {
            let Some((seed, xor_key)) = xor_register_constant(&instructions, key_index)
                .filter(|(register, _)| is_gpr64(*register))
            else {
                continue;
            };
            let end = key_index.saturating_add(48).min(instructions.len());
            for right_copy_index in key_index + 1..end {
                let Some((right_register, right_source)) =
                    binary_registers(&instructions[right_copy_index], Mnemonic::Mov)
                else {
                    continue;
                };
                if right_source != seed || right_register == seed || !is_gpr64(right_register) {
                    continue;
                }
                for rotate_copy_index in key_index + 1..end {
                    let Some((rotate_register, rotate_source)) =
                        binary_registers(&instructions[rotate_copy_index], Mnemonic::Mov)
                    else {
                        continue;
                    };
                    if rotate_source != seed
                        || rotate_register == seed
                        || rotate_register == right_register
                        || !is_gpr64(rotate_register)
                    {
                        continue;
                    }
                    let Some(right_shift_index) = (right_copy_index + 1..end).find(|candidate| {
                        register_immediate_u64(&instructions[*candidate], Mnemonic::Shr)
                            .is_some_and(|(target, count)| target == right_register && count < 64)
                    }) else {
                        continue;
                    };
                    let (_, shift_right) =
                        register_immediate_u64(&instructions[right_shift_index], Mnemonic::Shr)
                            .unwrap();
                    let Some(mask_index) = (right_shift_index + 1..end).find(|candidate| {
                        and_register_constant(&instructions, *candidate)
                            .is_some_and(|(target, _)| target == right_register)
                    }) else {
                        continue;
                    };
                    let (_, right_mask) = and_register_constant(&instructions, mask_index).unwrap();
                    let Some(left_shift_index) = (key_index + 1..end).find(|candidate| {
                        register_immediate_u64(&instructions[*candidate], Mnemonic::Shl)
                            .is_some_and(|(target, count)| target == seed && count < 64)
                    }) else {
                        continue;
                    };
                    let (_, shift_left) =
                        register_immediate_u64(&instructions[left_shift_index], Mnemonic::Shl)
                            .unwrap();
                    let Some(fold_index) =
                        (mask_index.max(left_shift_index) + 1..end).find(|candidate| {
                            binary_registers(&instructions[*candidate], Mnemonic::Or)
                                == Some((right_register, seed))
                        })
                    else {
                        continue;
                    };
                    let Some(rotate_index) = (rotate_copy_index + 1..end).find(|candidate| {
                        register_immediate_u64(&instructions[*candidate], Mnemonic::Ror)
                            .is_some_and(|(target, count)| target == rotate_register && count < 64)
                    }) else {
                        continue;
                    };
                    let (_, rotate_right) =
                        register_immediate_u64(&instructions[rotate_index], Mnemonic::Ror).unwrap();
                    let Some(merge_index) =
                        (fold_index.max(rotate_index) + 1..end).find(|candidate| {
                            binary_registers(&instructions[*candidate], Mnemonic::Xor)
                                == Some((rotate_register, right_register))
                        })
                    else {
                        continue;
                    };
                    let right_final = (fold_index + 1..merge_index).find_map(|candidate| {
                        xor_register_constant(&instructions, candidate)
                            .filter(|(target, _)| *target == right_register)
                            .map(|(_, value)| value)
                    });
                    let merged_final =
                        (merge_index + 1..end.min(merge_index + 7)).find_map(|candidate| {
                            xor_register_constant(&instructions, candidate)
                                .filter(|(target, _)| *target == rotate_register)
                                .map(|(_, value)| value)
                        });
                    let Some(final_xor) = right_final.or(merged_final) else {
                        continue;
                    };
                    programs.insert(crate::engine::BitMix64 {
                        xor_key,
                        rotate_right: rotate_right as u32,
                        shift_left: shift_left as u32,
                        left_mask: u64::MAX,
                        shift_right: shift_right as u32,
                        right_mask,
                        final_xor,
                    });
                }
            }
        }
    }
    let mut programs = programs.into_iter().collect::<Vec<_>>();
    programs.sort_by_key(|program| {
        (
            program.xor_key,
            program.rotate_right,
            program.shift_left,
            program.left_mask,
            program.shift_right,
            program.right_mask,
            program.final_xor,
        )
    });
    programs.truncate(MAX_POINTER_DECODER_PROGRAMS);
    programs
}

/// A Xenuine routine always begins by materializing its RIP-relative key.
/// The callable storage used as the default decoder is allowed to point at
/// either ABI shape: several builds expose their default storage through the
/// two-argument (keyed) entry point.  The decoder records that ABI when it
/// prepares the executable copy; treating the storage as "plain" here would
/// reject a valid, semantically proven Xenuine target.
fn is_xe_rip_relative_prefix(bytes: &[u8]) -> bool {
    bytes.len() >= 7 && bytes[..3] == [0x48, 0x8D, 0x05]
}

fn is_keyed_xe_prefix(bytes: &[u8]) -> bool {
    bytes.len() >= 10 && bytes[..3] == [0x48, 0x8D, 0x05] && bytes[7..10] == [0x48, 0x8B, 0xCA]
}

fn select_xe_decrypt_recipe(
    routine_storage_rva: u32,
    mut read_storage: impl FnMut(u32) -> anyhow::Result<u64>,
    mut read_prefix: impl FnMut(u64) -> anyhow::Result<Vec<u8>>,
    keyed_storage_rvas: impl IntoIterator<Item = u32>,
    executable_extent: u32,
) -> anyhow::Result<DiscoveredDecrypt> {
    let routine = read_storage(routine_storage_rva)?;
    let routine_prefix = read_prefix(routine)?;
    if !canonical_user_address(routine) || !is_xe_rip_relative_prefix(&routine_prefix) {
        anyhow::bail!(
            "XeDecrypt routine storage RVA 0x{routine_storage_rva:08X} does not resolve a readable RIP-relative routine"
        );
    }
    let keyed = keyed_storage_rvas.into_iter().collect::<BTreeSet<_>>();
    let mut adjacent_pair_count = 0usize;
    let mut keyed_identities = BTreeMap::<(u64, u64), Vec<[u32; 2]>>::new();
    for primary in &keyed {
        let Some(secondary) = primary.checked_add(8) else {
            continue;
        };
        if keyed.contains(&secondary) {
            adjacent_pair_count = adjacent_pair_count.saturating_add(1);
            let primary_routine = read_storage(*primary)?;
            let secondary_routine = read_storage(secondary)?;
            if !canonical_user_address(primary_routine)
                || !canonical_user_address(secondary_routine)
                || !is_keyed_xe_prefix(&read_prefix(primary_routine)?)
                || !is_keyed_xe_prefix(&read_prefix(secondary_routine)?)
            {
                anyhow::bail!(
                    "XeDecrypt adjacent keyed storage pair 0x{primary:08X}/0x{secondary:08X} changed or lost its validated ABI structure"
                );
            }
            keyed_identities
                .entry((primary_routine, secondary_routine))
                .or_default()
                .push([*primary, secondary]);
        }
    }
    let (keyed_storage_rva, secondary_keyed_storage_rva, mut keyed_storage_pair_aliases) =
        match keyed_identities.len() {
            1 => {
                let mut aliases = keyed_identities
                    .into_values()
                    .next()
                    .expect("one keyed routine identity exists");
                aliases.sort_unstable();
                aliases.dedup();
                let [primary, secondary] = aliases[0];
                (primary, secondary, aliases)
            }
            0 if is_keyed_xe_prefix(&routine_prefix) => {
                // Some current invocations expose only the keyed default entry
                // point.  Reusing that *live-validated* storage for both slots is
                // an ABI fact, not a persisted address fallback.
                (
                    routine_storage_rva,
                    routine_storage_rva,
                    vec![[routine_storage_rva, routine_storage_rva]],
                )
            }
            _ => {
                anyhow::bail!(
                    "XeDecrypt semantic scan yielded {} distinct keyed routine identities across {adjacent_pair_count} adjacent storage pairs; no storage-order tie-break is allowed",
                    keyed_identities.len()
                );
            }
        };
    if !(MIN_XE_EXECUTABLE_EXTENT..=MAX_XE_EXECUTABLE_EXTENT as u32).contains(&executable_extent) {
        anyhow::bail!("XeDecrypt decoded executable extent is outside bounds");
    }
    Ok(DiscoveredDecrypt {
        routine_storage_rva,
        routine_storage_aliases: vec![routine_storage_rva],
        keyed_storage_rva,
        secondary_keyed_storage_rva,
        keyed_storage_pair_aliases: std::mem::take(&mut keyed_storage_pair_aliases),
        executable_extent,
    })
}

fn decoded_xe_executable_extent(
    memory: &impl crate::memory::MemoryReader,
    function_address: u64,
) -> anyhow::Result<u32> {
    let mut probe_size = MIN_XE_EXECUTABLE_EXTENT as usize;
    loop {
        let bytes = memory
            .read_bytes(function_address, probe_size)
            .with_context(|| {
                format!(
                    "read 0x{probe_size:X}-byte XeDecrypt extent probe at 0x{function_address:016X}"
                )
            })?;
        match crate::decrypt::decoded_xe_routine_extent(function_address, &bytes) {
            Ok(extent) => {
                return u32::try_from(extent)
                    .map_err(|_| anyhow::anyhow!("XeDecrypt executable extent exceeds u32"));
            }
            Err(_) if probe_size < MAX_XE_EXECUTABLE_EXTENT => {
                probe_size = probe_size.saturating_mul(2).min(MAX_XE_EXECUTABLE_EXTENT);
            }
            Err(error) => return Err(error),
        }
    }
}

fn discover_xe_decrypt(
    memory: &impl crate::memory::MemoryReader,
    module_base: u64,
    captured_module: &crate::bootstrap::CapturedModule,
) -> anyhow::Result<DiscoveredDecrypt> {
    let raw_sites = crate::bootstrap::pattern_match_rvas(
        captured_module,
        crate::bootstrap::XE_DECRYPT_PATTERN,
    )?;
    let last_site_rva = *raw_sites.last().ok_or_else(|| {
        anyhow::anyhow!(
            "XeDecrypt pattern family {} has no matches",
            crate::bootstrap::XE_DECRYPT_PATTERN_ID
        )
    })?;
    let routine_storage_rva = crate::bootstrap::decode_rip_relative_target(
        captured_module,
        last_site_rva,
        3,
        7,
    )
    .ok_or_else(|| {
        anyhow::anyhow!(
            "last XeDecrypt pattern match at RVA 0x{last_site_rva:08X} has no RIP-relative routine-storage target"
        )
    })?;
    let keyed_storage_rvas = captured_module
        .writable_sections
        .iter()
        .flat_map(|section| {
            section
                .bytes
                .windows(8)
                .enumerate()
                .filter_map(move |(offset, bytes)| {
                    let pointer = u64::from_le_bytes(bytes.try_into().ok()?);
                    canonical_user_address(pointer)
                        .then(|| section.rva.checked_add(u32::try_from(offset).ok()?))
                        .flatten()
                })
        })
        .filter(|rva| {
            let Ok(pointer) = memory.read_u64(module_base + u64::from(*rva)) else {
                return false;
            };
            let Ok(prefix) = memory.read_bytes(pointer, 10) else {
                return false;
            };
            is_keyed_xe_prefix(&prefix)
        })
        .collect::<BTreeSet<_>>();
    let function = memory.read_u64(module_base + u64::from(routine_storage_rva))?;
    let extent =
        std::iter::once(function)
            .chain(keyed_storage_rvas.iter().filter_map(|storage_rva| {
                memory.read_u64(module_base + u64::from(*storage_rva)).ok()
            }))
            .map(|function| decoded_xe_executable_extent(memory, function))
            .collect::<anyhow::Result<Vec<_>>>()?
            .into_iter()
            .max()
            .expect("the default XeDecrypt routine supplies one executable extent");
    select_xe_decrypt_recipe(
        routine_storage_rva,
        |rva| memory.read_u64(module_base + u64::from(rva)),
        |address| memory.read_bytes(address, 10),
        keyed_storage_rvas,
        extent,
    )
}

fn discovered_xe_from_storage(
    memory: &impl crate::memory::MemoryReader,
    module_base: u64,
    routine_storage_rva: u32,
    keyed_storage_rvas: &BTreeSet<u32>,
) -> anyhow::Result<DiscoveredDecrypt> {
    let function = memory.read_u64(module_base + u64::from(routine_storage_rva))?;
    let extent =
        std::iter::once(function)
            .chain(keyed_storage_rvas.iter().filter_map(|storage_rva| {
                memory.read_u64(module_base + u64::from(*storage_rva)).ok()
            }))
            .map(|function| decoded_xe_executable_extent(memory, function))
            .collect::<anyhow::Result<Vec<_>>>()?
            .into_iter()
            .max()
            .context("the XeDecrypt default routine must provide a bounded executable extent")?;
    select_xe_decrypt_recipe(
        routine_storage_rva,
        |rva| memory.read_u64(module_base + u64::from(rva)),
        |address| memory.read_bytes(address, 10),
        keyed_storage_rvas.iter().copied(),
        extent,
    )
}

fn live_keyed_xe_storage_rvas(
    memory: &impl crate::memory::MemoryReader,
    module_base: u64,
    captured_module: &crate::bootstrap::CapturedModule,
) -> BTreeSet<u32> {
    captured_module
        .writable_sections
        .iter()
        .flat_map(|section| {
            section
                .bytes
                .windows(8)
                .enumerate()
                .filter_map(move |(offset, bytes)| {
                    let pointer = u64::from_le_bytes(bytes.try_into().ok()?);
                    canonical_user_address(pointer)
                        .then(|| section.rva.checked_add(u32::try_from(offset).ok()?))
                        .flatten()
                })
        })
        .filter(|rva| {
            let Ok(pointer) = memory.read_u64(module_base + u64::from(*rva)) else {
                return false;
            };
            let Ok(prefix) = memory.read_bytes(pointer, 10) else {
                return false;
            };
            is_keyed_xe_prefix(&prefix)
        })
        .collect()
}

/// Current-invocation identity for one complete XeDecrypt ABI family.
///
/// Storage slots are intentionally absent: several code consumers can name
/// different writable aliases for the same routine entry points.  The entry
/// points, decoded ABI shapes, and bounded extent identify the callable
/// routines without treating a storage address as semantic authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct XeDecryptSemanticIdentity {
    routine: u64,
    routine_is_keyed: bool,
    keyed: u64,
    secondary_keyed: u64,
    executable_extent: u32,
}

fn xe_decrypt_semantic_identity(
    memory: &impl crate::memory::MemoryReader,
    module_base: u64,
    candidate: &DiscoveredDecrypt,
) -> anyhow::Result<XeDecryptSemanticIdentity> {
    let routine = memory.read_u64(module_base + u64::from(candidate.routine_storage_rva))?;
    let keyed = memory.read_u64(module_base + u64::from(candidate.keyed_storage_rva))?;
    let secondary_keyed =
        memory.read_u64(module_base + u64::from(candidate.secondary_keyed_storage_rva))?;
    let routine_prefix = memory.read_bytes(routine, 10)?;
    let keyed_prefix = memory.read_bytes(keyed, 10)?;
    let secondary_keyed_prefix = memory.read_bytes(secondary_keyed, 10)?;
    if !canonical_user_address(routine)
        || !canonical_user_address(keyed)
        || !canonical_user_address(secondary_keyed)
        || !is_xe_rip_relative_prefix(&routine_prefix)
        || !is_keyed_xe_prefix(&keyed_prefix)
        || !is_keyed_xe_prefix(&secondary_keyed_prefix)
    {
        anyhow::bail!("XeDecrypt candidate changed or lost its validated ABI structure");
    }
    Ok(XeDecryptSemanticIdentity {
        routine,
        routine_is_keyed: is_keyed_xe_prefix(&routine_prefix),
        keyed,
        secondary_keyed,
        executable_extent: candidate.executable_extent,
    })
}

/// Select XeDecrypt only from all RIP-relative storage candidates decoded from
/// the validated catalog.  Pattern sites are not ranked: equivalent complete
/// recipes deduplicate and distinct viable recipes remain a hard ambiguity.
pub(crate) fn discover_xe_decrypt_from_catalog(
    memory: &impl crate::memory::MemoryReader,
    module_base: u64,
    captured_module: &crate::bootstrap::CapturedModule,
    catalog: &crate::pattern_catalog::DecodedPatternCatalog,
) -> anyhow::Result<(DiscoveredDecrypt, CatalogFamilyEvidence)> {
    use crate::pattern_catalog::PatternTargetKind;

    let mut evidence = catalog_family_evidence(catalog, PatternTargetKind::XeDecrypt);
    let targets = catalog.xe_decrypt_storage_candidates();
    if targets.is_empty() {
        anyhow::bail!(
            "validated XeDecrypt catalog alternatives decoded no in-image routine-storage targets"
        );
    }
    let keyed_storage_rvas = live_keyed_xe_storage_rvas(memory, module_base, captured_module);
    let mut candidates = BTreeMap::<XeDecryptSemanticIdentity, DiscoveredDecrypt>::new();
    let mut viable_storage_targets = 0u32;
    let mut read_failures = Vec::new();
    for target in targets {
        let storage_rva = target.routine_storage_rva;
        match discovered_xe_from_storage(memory, module_base, storage_rva, &keyed_storage_rvas) {
            Ok(candidate) => match xe_decrypt_semantic_identity(memory, module_base, &candidate) {
                Ok(identity) => {
                    viable_storage_targets = viable_storage_targets.saturating_add(1);
                    candidates
                        .entry(identity)
                        .and_modify(|representative| {
                            let mut routine_aliases =
                                representative.routine_storage_aliases.clone();
                            routine_aliases
                                .extend(candidate.routine_storage_aliases.iter().copied());
                            routine_aliases.sort_unstable();
                            routine_aliases.dedup();
                            let mut keyed_aliases =
                                representative.keyed_storage_pair_aliases.clone();
                            keyed_aliases
                                .extend(candidate.keyed_storage_pair_aliases.iter().copied());
                            keyed_aliases.sort_unstable();
                            keyed_aliases.dedup();
                            if candidate.routine_storage_rva < representative.routine_storage_rva {
                                representative.routine_storage_rva = candidate.routine_storage_rva;
                            }
                            representative.routine_storage_aliases = routine_aliases;
                            representative.keyed_storage_pair_aliases = keyed_aliases;
                        })
                        .or_insert(candidate);
                }
                Err(error) => {
                    read_failures.push(format!("0x{storage_rva:08X}: {error:#}"));
                }
            },
            Err(error) => read_failures.push(format!("0x{storage_rva:08X}: {error:#}")),
        }
    }
    evidence
        .anchors
        .push(crate::sdk_snapshot::SemanticAnchor::RuntimeValueInvariant {
            description: format!(
                "{viable_storage_targets} viable XeDecrypt storage target(s) normalized to {} routine identity/identities",
                candidates.len()
            ),
        });
    match candidates.len() {
        1 => Ok((
            candidates
                .into_values()
                .next()
                .expect("one candidate exists"),
            evidence,
        )),
        0 if read_failures.is_empty() => anyhow::bail!(
            "validated XeDecrypt catalog alternatives produced no semantically viable routine"
        ),
        0 => anyhow::bail!(
            "validated XeDecrypt catalog alternatives could not produce a readable semantically viable routine: {}",
            read_failures
                .into_iter()
                .take(3)
                .collect::<Vec<_>>()
                .join(" | ")
        ),
        count => anyhow::bail!(
            "validated XeDecrypt catalog alternatives produced {count} distinct semantically viable recipes; no catalog order tie-break is allowed"
        ),
    }
}

/// Enumerate Xenuine keyed-call arguments from decoded executable data flow.
/// This is deliberately not pattern matching: GNames and UObject bootstrap may
/// consume only keys proven to flow into one of the just-discovered keyed
/// XeDecrypt routines in this invocation.
fn keyed_xe_arguments_from_code(
    memory: &impl crate::memory::MemoryReader,
    module_base: u64,
    captured_module: &crate::bootstrap::CapturedModule,
    keyed_function_addresses: &BTreeSet<u64>,
) -> anyhow::Result<BTreeSet<u32>> {
    use iced_x86::{Code, Decoder, DecoderOptions, OpKind, Register};

    #[derive(Clone, Copy)]
    struct Op {
        code: Code,
        op0: Register,
        op0_kind: OpKind,
        immediate: Option<u32>,
        rip_target: Option<u64>,
    }

    let mut keys = BTreeSet::new();
    for section in &captured_module.sections {
        let mut decoder = Decoder::with_ip(
            64,
            &section.bytes,
            u64::from(section.rva),
            DecoderOptions::NONE,
        );
        let mut operations = Vec::new();
        while decoder.can_decode() {
            let instruction = decoder.decode();
            if instruction.is_invalid() {
                continue;
            }
            operations.push(Op {
                code: instruction.code(),
                op0: instruction.op0_register(),
                op0_kind: instruction.op0_kind(),
                immediate: (instruction.code() == Code::Mov_r32_imm32
                    && instruction.op0_register() == Register::ECX)
                    .then(|| instruction.immediate32()),
                rip_target: (instruction.code() == Code::Mov_r64_rm64
                    && instruction.op0_register() == Register::RAX
                    && instruction.memory_base() == Register::RIP)
                    .then(|| instruction.ip_rel_memory_address()),
            });
        }
        for (index, operation) in operations.iter().enumerate() {
            let Some(key) = operation.immediate else {
                continue;
            };
            let tail = &operations[index.saturating_add(1)..operations.len().min(index + 13)];
            let mut keyed_load_seen = false;
            for operation in tail {
                if let Some(storage_rva) = operation.rip_target {
                    let Ok(storage_rva) = u32::try_from(storage_rva) else {
                        continue;
                    };
                    let Ok(pointer) = memory.read_u64(module_base + u64::from(storage_rva)) else {
                        continue;
                    };
                    keyed_load_seen = keyed_function_addresses.contains(&pointer);
                }
                if keyed_load_seen
                    && operation.code == Code::Call_rm64
                    && operation.op0_kind == OpKind::Register
                    && operation.op0 == Register::RAX
                {
                    keys.insert(key);
                    break;
                }
            }
        }
    }
    if keys.is_empty() {
        anyhow::bail!(
            "decoded executable data flow contains no ECX keyed calls to the discovered XeDecrypt routines"
        );
    }
    Ok(keys)
}

/// Derive current-invocation key arguments from decoded calls to the already
/// accepted keyed XeDecrypt routines. This enumerates code semantics; it does
/// not introduce another locator family.
pub fn keyed_xe_arguments_for_discovery<M: crate::memory::MemoryReader>(
    memory: &M,
    module_base: u64,
    captured_module: &crate::bootstrap::CapturedModule,
    decrypt: &DiscoveredDecrypt,
) -> anyhow::Result<BTreeSet<u32>> {
    let keyed_function_addresses = [
        decrypt.keyed_storage_rva,
        decrypt.secondary_keyed_storage_rva,
    ]
    .into_iter()
    .map(|rva| memory.read_u64(module_base + u64::from(rva)))
    .collect::<anyhow::Result<BTreeSet<_>>>()?;
    keyed_xe_arguments_from_code(
        memory,
        module_base,
        captured_module,
        &keyed_function_addresses,
    )
}

fn keyed_slot_variants(decrypt: &DiscoveredDecrypt) -> &'static [bool] {
    if decrypt.keyed_storage_rva == decrypt.secondary_keyed_storage_rva {
        &[false]
    } else {
        &[false, true]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct SemanticPointerRecipe {
    storage_rva: u32,
    key: Option<u32>,
    secondary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct SemanticGNamesRootRecipe {
    storage_rva: u32,
    root_xe_steps: Vec<crate::engine::GNamesXeStep>,
    inner_storage_rva: Option<u32>,
    inner_resume_operation: Option<u32>,
}

/// Current-invocation storage roots referenced by decoded executable operands.
/// This intentionally covers all decoded code rather than a signature family so
/// GNames/UObject/reflection bootstrap does not smuggle in a static AOB.
fn decoded_writable_references(
    captured_module: &crate::bootstrap::CapturedModule,
) -> BTreeSet<u32> {
    use iced_x86::{Decoder, DecoderOptions, Register};

    let writable_ranges = captured_module
        .writable_sections
        .iter()
        .filter_map(|section| {
            section
                .rva
                .checked_add(u32::try_from(section.bytes.len()).ok()?)
                .map(|end| section.rva..end)
        })
        .collect::<Vec<_>>();
    let mut references = BTreeSet::new();
    for section in &captured_module.sections {
        let mut decoder = Decoder::with_ip(
            64,
            &section.bytes,
            u64::from(section.rva),
            DecoderOptions::NONE,
        );
        while decoder.can_decode() {
            let instruction = decoder.decode();
            if instruction.is_invalid() || instruction.memory_base() != Register::RIP {
                continue;
            }
            let Ok(target) = u32::try_from(instruction.ip_rel_memory_address()) else {
                continue;
            };
            if writable_ranges.iter().any(|range| range.contains(&target)) {
                references.insert(target);
            }
        }
    }
    references
}

fn semantic_pointer_root_candidates(
    memory: &impl crate::memory::MemoryReader,
    module_base: u64,
    captured_module: &crate::bootstrap::CapturedModule,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    keyed_arguments: &BTreeSet<u32>,
    keyed_slot_variants: &[bool],
) -> anyhow::Result<Vec<(SemanticPointerRecipe, u64)>> {
    semantic_pointer_root_candidates_from_storage(
        memory,
        module_base,
        decoded_writable_references(captured_module),
        decrypt,
        keyed_arguments,
        keyed_slot_variants,
    )
}

fn semantic_pointer_root_candidates_from_storage(
    memory: &impl crate::memory::MemoryReader,
    module_base: u64,
    storage_rvas: impl IntoIterator<Item = u32>,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    keyed_arguments: &BTreeSet<u32>,
    keyed_slot_variants: &[bool],
) -> anyhow::Result<Vec<(SemanticPointerRecipe, u64)>> {
    let mut candidates = BTreeSet::new();
    let mut attempted = 0u32;
    for storage_rva in storage_rvas {
        let raw = memory.read_u64(module_base + u64::from(storage_rva))?;
        if raw == 0 {
            continue;
        }
        attempted = attempted.saturating_add(1);
        let unkeyed = decrypt.decrypt_ptr(raw);
        if canonical_user_address(unkeyed) {
            candidates.insert((
                SemanticPointerRecipe {
                    storage_rva,
                    key: None,
                    secondary: false,
                },
                unkeyed,
            ));
        }
        for key in keyed_arguments {
            for &secondary in keyed_slot_variants {
                attempted = attempted.saturating_add(1);
                if attempted > MAX_SEMANTIC_POINTER_DECRYPT_PROBES {
                    anyhow::bail!(
                        "semantic pointer-root enumeration exhausted its bounded decrypt-probe budget of {MAX_SEMANTIC_POINTER_DECRYPT_PROBES}"
                    );
                }
                let decoded = decrypt.decrypt_ptr_with_key_slot(u64::from(*key), raw, secondary);
                if canonical_user_address(decoded) {
                    candidates.insert((
                        SemanticPointerRecipe {
                            storage_rva,
                            key: Some(*key),
                            secondary,
                        },
                        decoded,
                    ));
                }
            }
        }
    }
    Ok(candidates.into_iter().collect())
}

fn semantic_gnames_root_candidates_from_catalog(
    memory: &impl crate::memory::MemoryReader,
    module_base: u64,
    module_image_size: u32,
    recipes: &[crate::pattern_catalog::DecodedGNamesRootRecipe],
    decrypt_recipe: &DiscoveredDecrypt,
    decrypt: &impl crate::decrypt::PointerDecrypt,
) -> anyhow::Result<Vec<(SemanticGNamesRootRecipe, u64)>> {
    let primary_routine =
        memory.read_u64(module_base + u64::from(decrypt_recipe.keyed_storage_rva))?;
    let secondary_routine =
        memory.read_u64(module_base + u64::from(decrypt_recipe.secondary_keyed_storage_rva))?;
    let mut candidates = BTreeSet::new();
    for recipe in recipes {
        let mut value = memory.read_u64(module_base + u64::from(recipe.storage_rva))?;
        let mut resolved_steps = Vec::with_capacity(recipe.steps.len());
        let mut operation_index = 0u32;
        let mut inner_checkpoint = None;
        let mut viable = true;
        for step in &recipe.steps {
            let routine = memory.read_u64(module_base + u64::from(step.routine_storage_rva))?;
            let secondary = if routine == primary_routine {
                false
            } else if routine == secondary_routine {
                true
            } else {
                viable = false;
                break;
            };
            let decoded = decrypt.decrypt_ptr_with_key_slot(u64::from(step.key), value, secondary);
            operation_index = operation_index.saturating_add(1);
            value = if step.dereference_after {
                if !canonical_user_address(decoded) {
                    viable = false;
                    break;
                }
                let dereferenced = memory.read_u64(decoded)?;
                operation_index = operation_index.saturating_add(1);
                if let Some(rva) = decoded
                    .checked_sub(module_base)
                    .and_then(|rva| u32::try_from(rva).ok())
                    .filter(|rva| *rva < module_image_size)
                {
                    // Retain the deepest semantically executed module cell.
                    // This checkpoint is observed from the accepted root
                    // recipe and is never inferred from a delta to storage_rva.
                    inner_checkpoint = Some((rva, operation_index));
                }
                dereferenced
            } else {
                decoded
            };
            resolved_steps.push(crate::engine::GNamesXeStep {
                key: step.key,
                secondary,
                dereference_after: step.dereference_after,
            });
        }
        if viable && canonical_user_address(value) {
            candidates.insert((
                SemanticGNamesRootRecipe {
                    storage_rva: recipe.storage_rva,
                    root_xe_steps: resolved_steps,
                    inner_storage_rva: inner_checkpoint.map(|(rva, _)| rva),
                    inner_resume_operation: inner_checkpoint.map(|(_, operation)| operation),
                },
                value,
            ));
        }
    }
    Ok(candidates.into_iter().collect())
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct SemanticGNamesRoot {
    root_recipe: SemanticGNamesRootRecipe,
    chunks_offset: u64,
    chunks_key: Option<crate::engine::GNamesXeKey>,
    entry_header_key: Option<crate::engine::GNamesXeKey>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct SemanticGNamesCandidate {
    root: SemanticGNamesRoot,
    /// Invocation-only address used for bounded count probes; never serialized.
    root_pointer: u64,
    anchors: BTreeSet<String>,
}

fn decode_pointer_with_key(
    decrypt: &impl crate::decrypt::PointerDecrypt,
    raw: u64,
    key: Option<crate::engine::GNamesXeKey>,
) -> u64 {
    key.map_or_else(
        || decrypt.decrypt_ptr(raw),
        |key| decrypt.decrypt_ptr_with_key_slot(u64::from(key.key), raw, key.secondary),
    )
}

fn canonical_gnames_xe_keys(
    decrypt: &impl crate::decrypt::PointerDecrypt,
    keyed_arguments: &BTreeSet<u32>,
    keyed_slot_variants: &[bool],
) -> Vec<crate::engine::GNamesXeKey> {
    const PROBES: [u64; 4] = [0, 1, 0x0123_4567_89AB_CDEF, 0xFEDC_BA98_7654_3210];
    let mut identities = BTreeMap::new();
    for &secondary in keyed_slot_variants {
        for &key in keyed_arguments {
            let outputs = PROBES
                .map(|value| decrypt.decrypt_ptr_with_key_slot(u64::from(key), value, secondary));
            identities
                .entry(outputs)
                .or_insert(crate::engine::GNamesXeKey { key, secondary });
        }
    }
    identities.into_values().collect()
}

fn canonical_gnames_pointer_keys(
    decrypt: &impl crate::decrypt::PointerDecrypt,
    keyed_arguments: &BTreeSet<u32>,
    keyed_slot_variants: &[bool],
) -> Vec<Option<crate::engine::GNamesXeKey>> {
    const PROBES: [u64; 4] = [0, 1, 0x0123_4567_89AB_CDEF, 0xFEDC_BA98_7654_3210];
    let candidates = std::iter::once(None).chain(
        canonical_gnames_xe_keys(decrypt, keyed_arguments, keyed_slot_variants)
            .into_iter()
            .map(Some),
    );
    let mut identities = BTreeSet::new();
    candidates
        .filter(|key| {
            identities.insert(PROBES.map(|value| decode_pointer_with_key(decrypt, value, *key)))
        })
        .collect()
}

/// The GNames recipe emitted by this discovery path records no heap-pointer
/// transform. Keep the probe aligned with the reader that will consume that
/// recipe: chunk-table members and entry members must already be canonical.
///
/// Root and chunk-table fields are independently decoded with their discovered
/// transforms. Applying the default XeDecrypt routine to a canonical heap
/// pointer here would turn a valid GNames table into an artificial miss.
fn decode_plain_gnames_heap_pointer(raw: u64) -> Option<u64> {
    canonical_user_address(raw).then_some(raw)
}

fn probe_entry_name(
    memory: &impl crate::memory::MemoryReader,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    entry: u64,
    header_key: Option<crate::engine::GNamesXeKey>,
) -> Option<String> {
    let bytes = memory.read_bytes(entry, 112).ok()?;
    let raw_header = u64::from_le_bytes(bytes.get(..8)?.try_into().ok()?);
    let wide = decode_pointer_with_key(decrypt, raw_header, header_key) & 1 != 0;
    let payload = &bytes[16..];
    let value = if wide {
        let units = payload
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .take_while(|unit| *unit != 0)
            .collect::<Vec<_>>();
        String::from_utf16(&units).ok()?
    } else {
        // A name longer than the probe window has no terminator inside it;
        // validate the readable prefix rather than rejecting the entry.
        let end = payload
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(payload.len());
        std::str::from_utf8(&payload[..end]).ok()?.to_owned()
    };
    // FName text is not restricted to identifier characters. Real pools carry
    // font faces ("-Bold"), display names with spaces and punctuation, and this
    // engine's obfuscated "*<hex>" symbols. Requiring [A-Za-z0-9_/.] silently
    // failed the whole GNames geometry probe on build 0x6AA24AEC, whose last
    // populated entry is "-Bold". Printable ASCII plus a length bound is still
    // a strong filter against a mis-decoded pointer.
    (!value.is_empty()
        && value.len() <= 96
        && value
            .bytes()
            .all(|byte| byte.is_ascii_graphic() || byte == b' '))
    .then_some(value)
}

/// Build the known current-image GNames recipe only after every independent
/// live invariant agrees. The RVAs and geometry came from static analysis; the
/// encrypted root, chunks, counts, chunk table, and anchor names come from the
/// attached process and must all validate for this invocation.
fn verified_tsl_gnames_recipe(
    memory: &impl crate::memory::MemoryReader,
    module_base: u64,
    captured_module: &crate::bootstrap::CapturedModule,
    decrypt: &impl crate::decrypt::PointerDecrypt,
) -> anyhow::Result<Option<(DiscoveredGNames, BTreeSet<String>)>> {
    if captured_module.identity.timestamp != VERIFIED_TSL_MODULE_TIMESTAMP
        || captured_module.identity.image_size != VERIFIED_TSL_MODULE_IMAGE_SIZE
    {
        return Ok(None);
    }

    let root_key = crate::engine::GNamesXeKey {
        key: VERIFIED_GNAMES_ROOT_KEY,
        secondary: false,
    };
    let chunks_key = crate::engine::GNamesXeKey {
        key: VERIFIED_GNAMES_CHUNKS_KEY,
        secondary: false,
    };
    let element_count_key = crate::engine::GNamesXeKey {
        key: VERIFIED_GNAMES_ELEMENT_COUNT_KEY,
        secondary: false,
    };
    let chunk_count_key = crate::engine::GNamesXeKey {
        key: VERIFIED_GNAMES_CHUNK_COUNT_KEY,
        secondary: false,
    };
    let entry_header_key = crate::engine::GNamesXeKey {
        key: VERIFIED_GNAMES_ENTRY_HEADER_KEY,
        secondary: false,
    };

    let global_address = module_base
        .checked_add(u64::from(VERIFIED_GNAMES_STORAGE_RVA))
        .context("verified GNames global address overflow")?;
    let raw_root = memory
        .read_u64(global_address)
        .context("read verified encrypted GNames global")?;
    let root = decrypt.decrypt_ptr_with_key_slot(u64::from(root_key.key), raw_root, false);
    if !canonical_user_address(root) {
        anyhow::bail!(
            "verified GNames root decoder produced a non-canonical address 0x{root:016X}"
        );
    }

    let raw_chunks = memory
        .read_u64(root + VERIFIED_GNAMES_CHUNKS_OFFSET)
        .context("read verified encrypted GNames chunks pointer")?;
    let chunks = decrypt.decrypt_ptr_with_key_slot(u64::from(chunks_key.key), raw_chunks, false);
    if !canonical_user_address(chunks) {
        anyhow::bail!(
            "verified GNames chunks decoder produced a non-canonical address 0x{chunks:016X}"
        );
    }

    let element_count = decrypt.decrypt_ptr_with_key_slot(
        u64::from(element_count_key.key),
        memory
            .read_u64(root + 8)
            .context("read verified encrypted GNames element count")?,
        false,
    );
    let chunk_count = decrypt.decrypt_ptr_with_key_slot(
        u64::from(chunk_count_key.key),
        memory
            .read_u64(root)
            .context("read verified encrypted GNames chunk count")?,
        false,
    );
    let element_count =
        u32::try_from(element_count).context("verified GNames element count exceeds u32")?;
    let chunk_count =
        u32::try_from(chunk_count).context("verified GNames chunk count exceeds u32")?;
    if element_count == 0 || element_count > MAX_GNAMES_ELEMENT_COUNT {
        anyhow::bail!("verified GNames element count is outside bounds: {element_count}");
    }
    if chunk_count == 0 || chunk_count != element_count.div_ceil(VERIFIED_GNAMES_CHUNK_SIZE) {
        anyhow::bail!(
            "verified GNames count geometry is inconsistent: {element_count} elements at 0x{VERIFIED_GNAMES_CHUNK_SIZE:X} require {}, got {chunk_count}",
            element_count.div_ceil(VERIFIED_GNAMES_CHUNK_SIZE),
        );
    }
    let last_chunk_offset = u64::from(chunk_count - 1)
        .checked_mul(8)
        .context("verified GNames terminal chunk offset overflow")?;
    let raw_last_chunk = memory
        .read_u64(chunks + last_chunk_offset)
        .context("read verified GNames terminal chunk")?;
    if decode_plain_gnames_heap_pointer(raw_last_chunk).is_none() {
        anyhow::bail!(
            "verified GNames terminal chunk is not a canonical heap pointer: 0x{raw_last_chunk:016X}"
        );
    }

    let raw_first_chunk = memory
        .read_u64(chunks)
        .context("read verified GNames first chunk")?;
    let first_chunk = decode_plain_gnames_heap_pointer(raw_first_chunk).ok_or_else(|| {
        anyhow::anyhow!(
            "verified GNames first chunk is not a canonical heap pointer: 0x{raw_first_chunk:016X}"
        )
    })?;
    let anchors = (0..GNAMES_PROBE_ENTRY_COUNT)
        .filter_map(|index| {
            let raw_entry = memory.read_u64(first_chunk + index * 8).ok()?;
            let entry = decode_plain_gnames_heap_pointer(raw_entry)?;
            probe_entry_name(memory, decrypt, entry, Some(entry_header_key))
        })
        .collect::<BTreeSet<_>>();
    if !anchors.contains("None") || anchors.len() < 4 {
        anyhow::bail!(
            "verified GNames entry-header decoder did not recover sufficient name anchors (None={}, anchors={})",
            anchors.contains("None"),
            anchors.len(),
        );
    }

    tracing::debug!(
        root = format!("0x{root:016X}"),
        chunks = format!("0x{chunks:016X}"),
        element_count,
        chunk_count,
        anchors = anchors.len(),
        "Validated Ghidra-derived GNames profile against the attached process"
    );
    Ok(Some((
        DiscoveredGNames {
            storage_rva: VERIFIED_GNAMES_STORAGE_RVA,
            chunk_size: VERIFIED_GNAMES_CHUNK_SIZE,
            chunks_offset: VERIFIED_GNAMES_CHUNKS_OFFSET,
            element_count_offset: 8,
            chunk_count_offset: 0,
            count_width: 8,
            counts_encrypted: false,
            chunks_xe_key: Some(chunks_key),
            element_count_xe_key: Some(element_count_key),
            chunk_count_xe_key: Some(chunk_count_key),
            entry_header_xe_key: Some(entry_header_key),
            root_pointer_dereferences: 0,
            root_xe_steps: vec![crate::engine::GNamesXeStep {
                key: root_key.key,
                secondary: false,
                dereference_after: false,
            }],
            inner_storage_rva: None,
            inner_resume_operation: None,
            root_steps: Vec::new(),
            entry_xe_keys: Vec::new(),
        },
        anchors,
    )))
}

fn probe_gnames_roots(
    memory: &impl crate::memory::MemoryReader,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    roots: &[(SemanticGNamesRootRecipe, u64)],
    keyed_arguments: &BTreeSet<u32>,
    keyed_slot_variants: &[bool],
) -> anyhow::Result<Vec<SemanticGNamesCandidate>> {
    if roots.len() > MAX_GNAMES_ROOT_CANDIDATES {
        anyhow::bail!(
            "GNames semantic root enumeration produced {} candidates, exceeding the bounded limit of {MAX_GNAMES_ROOT_CANDIDATES}",
            roots.len()
        );
    }
    if keyed_arguments.len() > MAX_GNAMES_KEY_ARGUMENTS {
        anyhow::bail!(
            "GNames keyed-call set contains {} arguments, exceeding the bounded limit of {MAX_GNAMES_KEY_ARGUMENTS}",
            keyed_arguments.len()
        );
    }
    let field_keys = canonical_gnames_pointer_keys(decrypt, keyed_arguments, keyed_slot_variants);
    let mut combinations = 0u32;
    let mut survivors = BTreeSet::new();
    for (root_recipe, root_pointer) in roots {
        for chunks_offset in (0..GNAMES_ROOT_WINDOW).step_by(8) {
            let Some(field_address) = root_pointer.checked_add(chunks_offset) else {
                continue;
            };
            let Ok(raw_chunks) = memory.read_u64(field_address) else {
                continue;
            };
            for chunks_key in &field_keys {
                combinations = combinations.saturating_add(1);
                if combinations > MAX_GNAMES_PROBE_COMBINATIONS {
                    anyhow::bail!(
                        "GNames semantic probe exhausted its bounded combination budget of {MAX_GNAMES_PROBE_COMBINATIONS}"
                    );
                }
                let chunks = decode_pointer_with_key(decrypt, raw_chunks, *chunks_key);
                if !canonical_user_address(chunks) {
                    continue;
                }
                let Ok(raw_chunk) = memory.read_u64(chunks) else {
                    continue;
                };
                let Some(chunk) = decode_plain_gnames_heap_pointer(raw_chunk) else {
                    continue;
                };
                let mut entry_addresses = Vec::new();
                for index in 0..GNAMES_PROBE_ENTRY_COUNT {
                    let Ok(raw_entry) = memory.read_u64(chunk + index * 8) else {
                        continue;
                    };
                    let Some(entry) = decode_plain_gnames_heap_pointer(raw_entry) else {
                        continue;
                    };
                    entry_addresses.push(entry);
                }
                for entry_header_key in &field_keys {
                    let anchors = entry_addresses
                        .iter()
                        .filter_map(|entry| {
                            probe_entry_name(memory, decrypt, *entry, *entry_header_key)
                        })
                        .collect::<BTreeSet<_>>();
                    if anchors.contains("None") && anchors.len() >= 4 {
                        survivors.insert(SemanticGNamesCandidate {
                            root: SemanticGNamesRoot {
                                root_recipe: root_recipe.clone(),
                                chunks_offset,
                                chunks_key: *chunks_key,
                                entry_header_key: *entry_header_key,
                            },
                            root_pointer: *root_pointer,
                            anchors,
                        });
                    }
                }
            }
        }
    }
    Ok(survivors.into_iter().collect())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum CountTransform {
    Plain,
    XeDefault,
    XeKeyed(crate::engine::GNamesXeKey),
}

fn decode_count(
    decrypt: &impl crate::decrypt::PointerDecrypt,
    raw: u64,
    transform: CountTransform,
) -> u64 {
    match transform {
        CountTransform::Plain => raw,
        CountTransform::XeDefault => decrypt.decrypt_ptr(raw),
        CountTransform::XeKeyed(key) => {
            decrypt.decrypt_ptr_with_key_slot(u64::from(key.key), raw, key.secondary)
        }
    }
}

fn canonical_gnames_count_transforms(
    decrypt: &impl crate::decrypt::PointerDecrypt,
    keyed_arguments: &BTreeSet<u32>,
    keyed_slot_variants: &[bool],
) -> Vec<CountTransform> {
    const PROBES: [u64; 4] = [0, 1, 0x0123_4567_89AB_CDEF, 0xFEDC_BA98_7654_3210];
    let candidates = std::iter::once(CountTransform::Plain)
        .chain(std::iter::once(CountTransform::XeDefault))
        .chain(
            canonical_gnames_xe_keys(decrypt, keyed_arguments, keyed_slot_variants)
                .into_iter()
                .map(CountTransform::XeKeyed),
        );
    let mut identities = BTreeSet::new();
    candidates
        .filter(|transform| {
            identities.insert(PROBES.map(|value| decode_count(decrypt, value, *transform)))
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct SemanticGNamesLayout {
    root: SemanticGNamesCandidate,
    chunk_size: u32,
    element_count_offset: u64,
    chunk_count_offset: u64,
    count_width: u8,
    element_count_transform: CountTransform,
    chunk_count_transform: CountTransform,
}

fn ranges_overlap(
    first_offset: u64,
    first_width: u64,
    second_offset: u64,
    second_width: u64,
) -> bool {
    let Some(first_end) = first_offset.checked_add(first_width) else {
        return true;
    };
    let Some(second_end) = second_offset.checked_add(second_width) else {
        return true;
    };
    first_offset < second_end && second_offset < first_end
}

fn probe_gnames_chunk_geometry(
    memory: &impl crate::memory::MemoryReader,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    chunks_pointer: u64,
    elements: u32,
    chunks: u32,
    entry_header_key: Option<crate::engine::GNamesXeKey>,
) -> Option<u32> {
    if chunks == 0 || chunks > MAX_GNAMES_CHUNK_COUNT || elements < chunks {
        return None;
    }

    let mut last_chunk = 0;
    for index in 0..chunks {
        let slot = chunks_pointer.checked_add(u64::from(index).checked_mul(8)?)?;
        let chunk = decode_plain_gnames_heap_pointer(memory.read_u64(slot).ok()?)?;
        let first_entry = decode_plain_gnames_heap_pointer(memory.read_u64(chunk).ok()?)?;
        memory.read_u64(first_entry).ok()?;
        last_chunk = chunk;
    }
    let terminator = chunks_pointer.checked_add(u64::from(chunks).checked_mul(8)?)?;
    if memory.read_u64(terminator).ok()? != 0 {
        return None;
    }

    let mut populated_last_chunk = None;
    for index in 0..=MAX_GNAMES_CHUNK_SIZE {
        let slot = last_chunk.checked_add(u64::from(index).checked_mul(8)?)?;
        let raw_entry = memory.read_u64(slot).ok()?;
        if raw_entry == 0 {
            populated_last_chunk = Some(index);
            break;
        }
        decode_plain_gnames_heap_pointer(raw_entry)?;
    }
    let populated_last_chunk = populated_last_chunk?;
    if populated_last_chunk == 0 || populated_last_chunk > elements {
        return None;
    }

    let chunk_size = if chunks == 1 {
        (populated_last_chunk == elements).then_some(elements)?
    } else {
        let preceding_elements = elements.checked_sub(populated_last_chunk)?;
        let preceding_chunks = chunks - 1;
        if preceding_elements % preceding_chunks != 0 {
            return None;
        }
        preceding_elements / preceding_chunks
    };
    if chunk_size == 0
        || chunk_size > MAX_GNAMES_CHUNK_SIZE
        || populated_last_chunk > chunk_size
        || elements.div_ceil(chunk_size) != chunks
    {
        return None;
    }

    let last_slot = last_chunk.checked_add(u64::from(populated_last_chunk - 1).checked_mul(8)?)?;
    let last_entry = decode_plain_gnames_heap_pointer(memory.read_u64(last_slot).ok()?)?;
    probe_entry_name(memory, decrypt, last_entry, entry_header_key)?;
    Some(chunk_size)
}

fn probe_gnames_count_layouts(
    memory: &impl crate::memory::MemoryReader,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    roots: &[SemanticGNamesCandidate],
    keyed_arguments: &BTreeSet<u32>,
    keyed_slot_variants: &[bool],
) -> anyhow::Result<Vec<SemanticGNamesLayout>> {
    let transforms =
        canonical_gnames_count_transforms(decrypt, keyed_arguments, keyed_slot_variants);
    let mut layouts = BTreeSet::new();
    for root in roots {
        let Some(chunks_field) = root.root_pointer.checked_add(root.root.chunks_offset) else {
            continue;
        };
        let Ok(chunks_raw) = memory.read_u64(chunks_field) else {
            continue;
        };
        let chunks_pointer = decode_pointer_with_key(decrypt, chunks_raw, root.root.chunks_key);
        if !canonical_user_address(chunks_pointer) {
            continue;
        }
        let mut counts = Vec::<(u64, u8, CountTransform, u32)>::new();
        for offset in (0..GNAMES_ROOT_WINDOW).step_by(4) {
            for width in [4u8, 8] {
                let raw = match width {
                    4 => memory.read_u32(root.root_pointer + offset).map(u64::from),
                    8 => memory.read_u64(root.root_pointer + offset),
                    _ => unreachable!(),
                };
                let Ok(raw) = raw else {
                    continue;
                };
                for transform in &transforms {
                    let value = decode_count(decrypt, raw, *transform);
                    let Ok(value) = u32::try_from(value) else {
                        continue;
                    };
                    if value > 0 && value <= MAX_GNAMES_ELEMENT_COUNT {
                        counts.push((offset, width, *transform, value));
                    }
                }
            }
        }
        let mut geometry_cache = BTreeMap::new();
        for &(element_offset, width, element_transform, elements) in &counts {
            for &(chunk_offset, other_width, chunk_transform, chunks) in &counts {
                let width_u64 = u64::from(width);
                if width != other_width
                    || elements < chunks
                    || chunks > MAX_GNAMES_CHUNK_COUNT
                    || ranges_overlap(element_offset, width_u64, chunk_offset, width_u64)
                    || ranges_overlap(element_offset, width_u64, root.root.chunks_offset, 8)
                    || ranges_overlap(chunk_offset, width_u64, root.root.chunks_offset, 8)
                {
                    continue;
                }
                let chunk_size = *geometry_cache.entry((elements, chunks)).or_insert_with(|| {
                    probe_gnames_chunk_geometry(
                        memory,
                        decrypt,
                        chunks_pointer,
                        elements,
                        chunks,
                        root.root.entry_header_key,
                    )
                });
                let Some(chunk_size) = chunk_size else {
                    continue;
                };
                layouts.insert(SemanticGNamesLayout {
                    root: root.clone(),
                    chunk_size,
                    element_count_offset: element_offset,
                    chunk_count_offset: chunk_offset,
                    count_width: width,
                    element_count_transform: element_transform,
                    chunk_count_transform: chunk_transform,
                });
            }
        }
    }
    Ok(layouts.into_iter().collect())
}

fn keyed_transform_key(transform: CountTransform) -> Option<crate::engine::GNamesXeKey> {
    match transform {
        CountTransform::XeKeyed(key) => Some(key),
        CountTransform::Plain | CountTransform::XeDefault => None,
    }
}

fn select_gnames_recipe(
    layouts: Vec<SemanticGNamesLayout>,
) -> anyhow::Result<(DiscoveredGNames, BTreeSet<String>)> {
    let mut canonical_layouts = BTreeMap::new();
    for layout in layouts {
        let identity = (
            layout.root.clone(),
            layout.chunk_size,
            layout.element_count_offset,
            layout.chunk_count_offset,
            layout.element_count_transform,
            layout.chunk_count_transform,
        );
        canonical_layouts
            .entry(identity)
            .and_modify(|existing: &mut SemanticGNamesLayout| {
                if layout.count_width < existing.count_width {
                    *existing = layout.clone();
                }
            })
            .or_insert(layout);
    }
    // A successful qword read does not prove that its high dword belongs to the
    // count; it may only be zero padding. When both reads decode the same counts
    // and prove the same geometry, retain the narrowest sufficient read.
    let layouts = canonical_layouts.into_values().collect::<Vec<_>>();
    let [layout]: [SemanticGNamesLayout; 1] = layouts
        .try_into()
        .map_err(|layouts: Vec<SemanticGNamesLayout>| {
        let details = layouts
            .iter()
            .map(|layout| {
                format!(
                    "storage=0x{:X}, chunks=+0x{:X}/{:?}, entry={:?}, elements=+0x{:X}/{:?}, chunk-count=+0x{:X}/{:?}, width={}, chunk-size=0x{:X}",
                    layout.root.root.root_recipe.storage_rva,
                    layout.root.root.chunks_offset,
                    layout.root.root.chunks_key,
                    layout.root.root.entry_header_key,
                    layout.element_count_offset,
                    layout.element_count_transform,
                    layout.chunk_count_offset,
                    layout.chunk_count_transform,
                    layout.count_width,
                    layout.chunk_size,
                )
            })
            .collect::<Vec<_>>()
            .join("; ");
            anyhow::anyhow!(
                "GNames semantic enumeration yielded {} complete root/chunk/count recipes; exactly one is required: {details}",
                layouts.len(),
            )
        })?;
    let element_default = layout.element_count_transform == CountTransform::XeDefault;
    let chunk_default = layout.chunk_count_transform == CountTransform::XeDefault;
    if element_default != chunk_default {
        anyhow::bail!(
            "GNames count recipe mixes default XeDecrypt and plain/keyed counts, which cannot be represented without changing count semantics"
        );
    }
    // 2609.1.1.65: the single-step Xe recipe doesn't produce a
    // module-resident intermediate dereference, so `inner_storage_rva`
    // stays None from the recipe decoder. Downstream external-consumer
    // mappings (GNAMES → GNamesRootAndInnerCheckpoint) require it to be
    // Some, so fall back to storage_rva itself with resume_operation=1
    // (interpret as "resume after the single Xe hop"). The recipe still
    // walks correctly at runtime because the walker consumes
    // root_xe_steps directly.
    let inner_storage_rva = layout
        .root
        .root
        .root_recipe
        .inner_storage_rva
        .or(Some(layout.root.root.root_recipe.storage_rva));
    let inner_resume_operation =
        layout
            .root
            .root
            .root_recipe
            .inner_resume_operation
            .or_else(|| {
                let step_ops: u32 = layout
                    .root
                    .root
                    .root_recipe
                    .root_xe_steps
                    .iter()
                    .map(|step| 1 + u32::from(step.dereference_after))
                    .sum();
                Some(step_ops.max(1))
            });
    let recipe = DiscoveredGNames {
        storage_rva: layout.root.root.root_recipe.storage_rva,
        chunk_size: layout.chunk_size,
        chunks_offset: layout.root.root.chunks_offset,
        element_count_offset: layout.element_count_offset,
        chunk_count_offset: layout.chunk_count_offset,
        count_width: layout.count_width,
        counts_encrypted: element_default,
        chunks_xe_key: layout.root.root.chunks_key,
        element_count_xe_key: keyed_transform_key(layout.element_count_transform),
        chunk_count_xe_key: keyed_transform_key(layout.chunk_count_transform),
        entry_header_xe_key: layout.root.root.entry_header_key,
        root_pointer_dereferences: 0,
        root_xe_steps: layout.root.root.root_recipe.root_xe_steps.clone(),
        inner_storage_rva,
        inner_resume_operation,
        root_steps: Vec::new(),
        entry_xe_keys: Vec::new(),
    };
    Ok((recipe, layout.root.anchors))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct SemanticGObjectsRoot {
    array_storage_rva: u32,
    count_delta: i32,
    array_xe_key: u32,
    array_xe_secondary: bool,
    /// True when the array pointer is stored raw and needs no XeDecrypt.
    /// `array_xe_key`/`array_xe_secondary` are meaningless in that case.
    array_raw: bool,
    /// Invocation-only array address retained for the subsequent UObject probe.
    array_pointer: u64,
    count: u32,
}

fn probe_gobjects_catalog(
    memory: &impl crate::memory::MemoryReader,
    module_base: u64,
    catalog: &crate::bootstrap::DecodedCandidateCatalog,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    keyed_arguments: &BTreeSet<u32>,
) -> anyhow::Result<Vec<SemanticGObjectsRoot>> {
    let candidate = catalog.selected().ok_or_else(|| {
        anyhow::anyhow!(
            "GObjects pattern family {} is {:?}; exactly one decoded candidate is required",
            catalog.pattern_family_id,
            catalog.status()
        )
    })?;
    let targets = candidate
        .rip_relative_targets
        .iter()
        .filter_map(|target| u32::try_from(*target).ok())
        .collect::<BTreeSet<_>>();
    probe_gobjects_targets(memory, module_base, &targets, decrypt, keyed_arguments)
}

fn probe_gobjects_targets(
    memory: &impl crate::memory::MemoryReader,
    module_base: u64,
    targets: &BTreeSet<u32>,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    keyed_arguments: &BTreeSet<u32>,
) -> anyhow::Result<Vec<SemanticGObjectsRoot>> {
    let mut survivors = BTreeSet::new();
    let keyed_recipes = canonical_gnames_xe_keys(decrypt, keyed_arguments, &[false, true]);
    for array_storage_rva in targets {
        let Ok(raw_array) = memory.read_u64(module_base + u64::from(*array_storage_rva)) else {
            continue;
        };
        for count_rva in targets {
            let delta = i64::from(*count_rva) - i64::from(*array_storage_rva);
            let Ok(count_delta) = i32::try_from(delta) else {
                continue;
            };
            if count_delta.unsigned_abs() > 0x100 {
                continue;
            }
            let Ok(count) = memory.read_i32(module_base + u64::from(*count_rva)) else {
                continue;
            };
            let Ok(count) = u32::try_from(count) else {
                continue;
            };
            if count == 0 || count > 1_000_000 {
                continue;
            }
            // First try RAW (unencrypted) — 2609.1.1.65 stores the array
            // pointer without XeDecrypt.
            if canonical_user_address(raw_array) && memory.read_bytes(raw_array, 8).is_ok() {
                survivors.insert(SemanticGObjectsRoot {
                    array_storage_rva: *array_storage_rva,
                    count_delta,
                    array_xe_key: 0,
                    array_xe_secondary: false,
                    array_raw: true,
                    array_pointer: raw_array,
                    count,
                });
                if survivors.len() > MAX_GOBJECTS_ROOT_CANDIDATES {
                    anyhow::bail!(
                        "bounded semantic GObjects root probe exceeded {MAX_GOBJECTS_ROOT_CANDIDATES} viable array/count recipes"
                    );
                }
            }
            for key in &keyed_recipes {
                let array =
                    decrypt.decrypt_ptr_with_key_slot(u64::from(key.key), raw_array, key.secondary);
                if !canonical_user_address(array) || memory.read_bytes(array, 8).is_err() {
                    continue;
                }
                survivors.insert(SemanticGObjectsRoot {
                    array_storage_rva: *array_storage_rva,
                    count_delta,
                    array_xe_key: key.key,
                    array_xe_secondary: key.secondary,
                    array_raw: false,
                    array_pointer: array,
                    count,
                });
                if survivors.len() > MAX_GOBJECTS_ROOT_CANDIDATES {
                    anyhow::bail!(
                        "bounded semantic GObjects root probe exceeded {MAX_GOBJECTS_ROOT_CANDIDATES} viable array/count recipes"
                    );
                }
            }
        }
    }
    Ok(survivors.into_iter().collect())
}

/// The current target's GObjects storage is selected from the permitted
/// GObjects AOB at its statically verified RIP-relative operand. The encrypted
/// array, adjacent count, and first object-table span are checked live before
/// the recipe is allowed to replace the broader semantic catalog.
fn verified_tsl_gobjects_recipe(
    memory: &impl crate::memory::MemoryReader,
    module_base: u64,
    captured_module: &crate::bootstrap::CapturedModule,
    decrypt: &impl crate::decrypt::PointerDecrypt,
) -> anyhow::Result<Option<DiscoveredGObjects>> {
    if captured_module.identity.timestamp != VERIFIED_TSL_MODULE_TIMESTAMP
        || captured_module.identity.image_size != VERIFIED_TSL_MODULE_IMAGE_SIZE
    {
        return Ok(None);
    }
    let raw_sites =
        crate::bootstrap::pattern_match_rvas(captured_module, crate::bootstrap::GOBJECTS_PATTERN)?;
    let [raw_site] = raw_sites.as_slice() else {
        anyhow::bail!(
            "verified GObjects AOB produced {} raw sites; exactly one is required",
            raw_sites.len()
        );
    };
    let array_storage_rva = crate::bootstrap::decode_rip_relative_target(
        captured_module,
        *raw_site,
        VERIFIED_GOBJECTS_PATTERN_DISPLACEMENT_OFFSET,
        VERIFIED_GOBJECTS_PATTERN_INSTRUCTION_END_OFFSET,
    )
    .context("decode verified GObjects array-storage operand")?;
    let raw_array = memory
        .read_u64(module_base + u64::from(array_storage_rva))
        .context("read verified encrypted GObjects array")?;
    let array =
        decrypt.decrypt_ptr_with_key_slot(u64::from(VERIFIED_GOBJECTS_ARRAY_KEY), raw_array, false);
    if !canonical_user_address(array) || memory.read_bytes(array, 8).is_err() {
        anyhow::bail!(
            "verified GObjects array decoder produced an unreadable address 0x{array:016X}"
        );
    }
    let count_rva = i64::from(array_storage_rva) + i64::from(VERIFIED_GOBJECTS_COUNT_DELTA);
    let count_rva =
        u32::try_from(count_rva).context("verified GObjects count RVA is outside the module")?;
    let count = memory
        .read_i32(module_base + u64::from(count_rva))
        .context("read verified GObjects count")?;
    let count = u32::try_from(count).context("verified GObjects count is negative")?;
    if count == 0 || count > 1_000_000 {
        anyhow::bail!("verified GObjects count is outside bounds: {count}");
    }
    let readable_items = (0..count.min(32))
        .filter(|index| {
            array
                .checked_add(u64::from(*index) * 0x18)
                .and_then(|address| memory.read_bytes(address, 8).ok())
                .is_some()
        })
        .count();
    if readable_items < 8 {
        anyhow::bail!(
            "verified GObjects array has only {readable_items} readable items in its initial span"
        );
    }
    tracing::debug!(
        array_storage_rva = format!("0x{array_storage_rva:08X}"),
        array = format!("0x{array:016X}"),
        count,
        "Validated AOB-derived GObjects profile against the attached process"
    );
    Ok(Some(DiscoveredGObjects {
        array_storage_rva,
        count_delta: VERIFIED_GOBJECTS_COUNT_DELTA,
        array_pointer: crate::engine::PointerDecoding::Xe {
            key: Some(VERIFIED_GOBJECTS_ARRAY_KEY),
            secondary: false,
        },
        pattern_raw_site_count: u32::try_from(raw_sites.len()).unwrap_or(u32::MAX),
        pattern_decoded_candidate_count: 1,
    }))
}

#[cfg(test)]
pub fn test_discovered_decrypt(
    definition: &crate::engine::XeDecryptDefinition,
    routine_storage_rva: u32,
) -> DiscoveredDecrypt {
    DiscoveredDecrypt {
        routine_storage_rva,
        routine_storage_aliases: vec![routine_storage_rva],
        keyed_storage_rva: definition.keyed_data_rva,
        secondary_keyed_storage_rva: definition.secondary_keyed_data_rva,
        keyed_storage_pair_aliases: vec![[
            definition.keyed_data_rva,
            definition.secondary_keyed_data_rva,
        ]],
        executable_extent: definition.shellcode_size,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredGNames {
    pub storage_rva: u32,
    pub chunk_size: u32,
    pub chunks_offset: u64,
    pub element_count_offset: u64,
    pub chunk_count_offset: u64,
    pub count_width: u8,
    pub counts_encrypted: bool,
    pub chunks_xe_key: Option<crate::engine::GNamesXeKey>,
    pub element_count_xe_key: Option<crate::engine::GNamesXeKey>,
    pub chunk_count_xe_key: Option<crate::engine::GNamesXeKey>,
    pub entry_header_xe_key: Option<crate::engine::GNamesXeKey>,
    pub root_pointer_dereferences: u8,
    pub root_xe_steps: Vec<crate::engine::GNamesXeStep>,
    pub inner_storage_rva: Option<u32>,
    pub inner_resume_operation: Option<u32>,
    pub root_steps: Vec<crate::engine::GNamesRootStep>,
    pub entry_xe_keys: Vec<u32>,
}

#[cfg(test)]
pub fn test_discovered_gnames(
    definition: crate::engine::GNamesDefinition,
    storage_rva: u32,
) -> DiscoveredGNames {
    DiscoveredGNames {
        storage_rva,
        chunk_size: definition.chunk_size,
        chunks_offset: definition.chunks_offset,
        element_count_offset: definition.element_count_offset,
        chunk_count_offset: definition.chunk_count_offset,
        count_width: definition.count_width,
        counts_encrypted: definition.counts_encrypted,
        chunks_xe_key: definition.chunks_xe_key,
        element_count_xe_key: definition.element_count_xe_key,
        chunk_count_xe_key: definition.chunk_count_xe_key,
        entry_header_xe_key: definition.entry_header_xe_key,
        root_pointer_dereferences: definition.root_pointer_dereferences,
        root_xe_steps: definition.root_xe_steps,
        inner_storage_rva: None,
        inner_resume_operation: None,
        root_steps: definition.root_steps,
        entry_xe_keys: definition.entry_xe_keys,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredGObjects {
    pub array_storage_rva: u32,
    pub count_delta: i32,
    pub array_pointer: crate::engine::PointerDecoding,
    pub pattern_raw_site_count: u32,
    pub pattern_decoded_candidate_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SemanticUObjectTuple {
    pub gobjects: DiscoveredGObjects,
    pub item_layout: crate::engine::GObjectsItemLayout,
    pub layout: crate::engine::Ue4Layout,
    pub sampled_slots: usize,
    gobjects_pattern_anchors: Vec<crate::sdk_snapshot::SemanticAnchor>,
    uobject_pattern_anchors: Vec<crate::sdk_snapshot::SemanticAnchor>,
    gobjects_examined: u32,
    uobject_examined: u32,
}

impl SemanticUObjectTuple {
    fn gobjects_value(&self) -> crate::sdk_snapshot::GObjectsValue {
        crate::sdk_snapshot::GObjectsValue {
            registry_role: crate::sdk_snapshot::RegistryRole::GObjects,
            registry_instance: crate::sdk_snapshot::ObjectRegistryInstance::GUObjectArray,
            registry_layout: crate::sdk_snapshot::ObjectRegistryLayout::FUObjectArray,
            validation_scope: crate::sdk_snapshot::RegistryValidationScope::Probe,
            storage_coordinate: crate::sdk_snapshot::CoordinateKind::StorageRva,
            array_storage_rva: self.gobjects.array_storage_rva,
            count_delta: self.gobjects.count_delta,
            array_pointer: self.gobjects.array_pointer.into(),
            item_layout: crate::sdk_snapshot::GObjectsItemLayoutValue {
                concrete_layout: crate::sdk_snapshot::ObjectRegistryItemLayout::FUObjectItem,
                member_coordinate: crate::sdk_snapshot::CoordinateKind::MemberOffset,
                stride: self.item_layout.stride as u32,
                object_pointer_offset: self.item_layout.object_pointer_offset as u32,
                object_pointer: self.item_layout.object_pointer.into(),
                slot_identity: self.item_layout.slot_identity.map(|identity| {
                    crate::sdk_snapshot::GObjectsSlotIdentityValue {
                        member_offset: identity.member_offset as u32,
                        width: identity.width,
                    }
                }),
            },
        }
    }

    fn uobject_value(&self) -> crate::sdk_snapshot::UObjectLayoutValue {
        let name_index_decoder = if self.layout.uobject_decrypt.name_index_high {
            self.layout.uobject_decrypt.name_high
        } else {
            self.layout.uobject_decrypt.name_low
        };
        let name_number_decoder = if self.layout.uobject_decrypt.name_secondary_index {
            None
        } else if self.layout.uobject_decrypt.name_index_high {
            self.layout.uobject_decrypt.name_low
        } else {
            self.layout.uobject_decrypt.name_high
        };
        crate::sdk_snapshot::UObjectLayoutValue {
            member_coordinate: crate::sdk_snapshot::CoordinateKind::MemberOffset,
            object_size: self.layout.uobject_size as u32,
            internal_index_offset: self.layout.uobject_internal_index as u32,
            class_offset: self.layout.uobject_class as u32,
            name_index_offset: self.layout.uobject_name_index as u32,
            name_number_offset: self.layout.uobject_name_number as u32,
            outer_offset: self.layout.uobject_outer as u32,
            name_index_high: self.layout.uobject_decrypt.name_index_high,
            secondary_name_enabled: self.layout.uobject_decrypt.name_secondary_index,
            internal_index_decoder: self.layout.uobject_decrypt.internal_index.map(Into::into),
            name_index_decoder: name_index_decoder.map(Into::into),
            name_number_decoder: name_number_decoder.map(Into::into),
            class_decoder: self.layout.uobject_decrypt.class.map(Into::into),
            outer_decoder: self.layout.uobject_decrypt.outer.map(Into::into),
        }
    }

    pub(crate) fn accepted_records(
        &self,
        provenance: &SdkProvenance,
        names: &crate::names::GNames,
    ) -> [BootstrapDiscoveryRecord; 2] {
        use crate::sdk_snapshot::{
            BootstrapDiscoveryId, CandidateAccounting, DiscoveryDependency, DiscoveryOutcome,
            DiscoveryReference, GObjectsEvidence, SemanticAnchor, UObjectLayoutEvidence,
            ValidationEvidence, ValidationPredicate,
        };
        let dependency = |id| DiscoveryDependency {
            discovery: DiscoveryReference::Bootstrap(id),
            build: provenance.build.clone(),
            capture_id: provenance.capture_id.clone(),
        };
        let accounting = CandidateAccounting {
            examined: self
                .gobjects_examined
                .max(self.uobject_examined)
                .max(self.sampled_slots as u32),
            viable: 1,
            accepted: 1,
        };
        let name_anchors = names
            .cached_entries()
            .into_iter()
            .take(4)
            .map(|(_, name)| name)
            .collect::<Vec<_>>();
        [
            BootstrapDiscoveryRecord::GObjects(GObjectsEvidence {
                outcome: DiscoveryOutcome::Unique {
                    value: self.gobjects_value(),
                },
                build: provenance.build.clone(),
                capture_id: provenance.capture_id.clone(),
                accounting,
                anchors: self
                    .gobjects_pattern_anchors
                    .iter()
                    .cloned()
                    .chain([
                        SemanticAnchor::SlotIndexAgreement,
                        SemanticAnchor::MetaclassClosure,
                        SemanticAnchor::AcyclicOuterChain,
                    ])
                    .collect(),
                validations: vec![
                    ValidationEvidence {
                        predicate: ValidationPredicate::BoundedCount,
                        sample_count: self.sampled_slots as u32,
                        passed_count: self.sampled_slots as u32,
                        detail: "bounded item/root probe produced a coherent live object cohort"
                            .into(),
                    },
                    ValidationEvidence {
                        predicate: ValidationPredicate::ClassClosure,
                        sample_count: self.sampled_slots as u32,
                        passed_count: self.sampled_slots as u32,
                        detail:
                            "every sampled object resolved through a readable metaclass closure"
                                .into(),
                    },
                ],
                dependencies: vec![
                    dependency(BootstrapDiscoveryId::Decrypt),
                    dependency(BootstrapDiscoveryId::GNames),
                ],
            }),
            BootstrapDiscoveryRecord::UObjectLayout(UObjectLayoutEvidence {
                outcome: DiscoveryOutcome::Unique {
                    value: self.uobject_value(),
                },
                build: provenance.build.clone(),
                capture_id: provenance.capture_id.clone(),
                accounting,
                anchors: self
                    .uobject_pattern_anchors
                    .iter()
                    .cloned()
                    .chain([
                        SemanticAnchor::SlotIndexAgreement,
                        SemanticAnchor::NameRegistryAnchors {
                            names: name_anchors,
                        },
                        SemanticAnchor::MetaclassClosure,
                        SemanticAnchor::AcyclicOuterChain,
                    ])
                    .collect(),
                validations: vec![
                    ValidationEvidence {
                        predicate: ValidationPredicate::SlotMatchesInternalIndex,
                        sample_count: self.sampled_slots as u32,
                        passed_count: self.sampled_slots as u32,
                        detail:
                            "sampled FUObjectItem slots agree with decoded UObject internal indices"
                                .into(),
                    },
                    ValidationEvidence {
                        predicate: ValidationPredicate::NameAnchorCoverage,
                        sample_count: self.sampled_slots as u32,
                        passed_count: self.sampled_slots as u32,
                        detail:
                            "sampled UObject FNames resolve through retained complete GNames cache"
                                .into(),
                    },
                ],
                dependencies: vec![
                    dependency(BootstrapDiscoveryId::GNames),
                    dependency(BootstrapDiscoveryId::GObjects),
                ],
            }),
        ]
    }
}

const UOBJECT_PROBE_SLOTS: usize = 96;
const UOBJECT_PROBE_MIN_AGREEMENT: usize = 4;

fn are_adjacent_u32_members(left: usize, right: usize) -> bool {
    left.abs_diff(right) == std::mem::size_of::<u32>()
}

fn probe_uobject_layout(
    [
        object_size,
        internal_index,
        class,
        name_index,
        name_number,
        outer,
    ]: [usize; 6],
) -> crate::engine::Ue4Layout {
    crate::engine::Ue4Layout {
        gnames_chunks: 0,
        uobject_size: object_size,
        uobject_internal_index: internal_index as u64,
        uobject_class: class as u64,
        uobject_name_number: name_number as u64,
        uobject_name_index: name_index as u64,
        uobject_outer: outer as u64,
        uobject_decrypt: crate::engine::UObjectTransforms::default(),
        ufield_next: 0,
        ustruct_children: 0,
        ustruct_child_properties: 0,
        ustruct_properties_size: 0,
        ustruct_min_alignment: 0,
        ustruct_super: 0,
        uproperty_array_dim: 0,
        uproperty_element_size: 0,
        uproperty_flags: 0,
        uproperty_offset: 0,
        uproperty_offset_encoding: crate::engine::PropertyOffsetEncoding::Plain,
        uproperty_type_data: 0,
        uproperty_type_data_2: 0,
        bool_byte_offset: 0,
        bool_byte_mask: 0,
        bool_field_mask: 0,
        uenum_names: 0,
        uenum_name_index: 0,
        ufunction_flags: 0,
    }
}

fn has_acyclic_outer_chain(
    memory: &impl crate::memory::MemoryReader,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    objects: &crate::objects::GObjects,
    object: &crate::objects::ObjectInfo,
    item: &crate::engine::GObjectsItemLayout,
    layout: &crate::engine::Ue4Layout,
) -> bool {
    let mut seen = BTreeSet::from([object.addr]);
    let mut current = object.addr;
    let mut outer = object.outer_ptr;
    for _ in 0..32 {
        if outer == 0 {
            return true;
        }
        // Some builds represent a terminal package/root by pointing its Outer
        // back to itself.  Treat only the immediate self-link as a terminator;
        // longer cycles still fail through `seen` below.
        if outer == current {
            return closes_to_gobjects_slot(memory, decrypt, objects, outer, item, layout);
        }
        if !seen.insert(outer) {
            return false;
        }
        if !closes_to_gobjects_slot(memory, decrypt, objects, outer, item, layout) {
            return false;
        }
        let current_outer = outer;
        let Ok(raw_next) = memory.read_u64(outer.saturating_add(layout.uobject_outer)) else {
            return false;
        };
        outer = layout
            .uobject_decrypt
            .outer
            .map(|program| program.decrypt(raw_next))
            .unwrap_or_else(|| decrypt.decrypt_ptr(raw_next));
        current = current_outer;
    }
    false
}

fn has_metaclass_closure(
    memory: &impl crate::memory::MemoryReader,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    objects: &crate::objects::GObjects,
    object: &crate::objects::ObjectInfo,
    item: &crate::engine::GObjectsItemLayout,
    layout: &crate::engine::Ue4Layout,
) -> bool {
    // Current builds can expose bootstrap class roots before assigning them a
    // metaclass.  A null Class is therefore a terminal root, not an invalid
    // heap pointer.  Non-null Class values must still close through GObjects.
    if object.class_ptr == 0 {
        return true;
    }
    if !closes_to_gobjects_slot(memory, decrypt, objects, object.class_ptr, item, layout) {
        return false;
    }
    let Some(raw_metaclass) = object
        .class_ptr
        .checked_add(layout.uobject_class)
        .and_then(|address| memory.read_u64(address).ok())
    else {
        return false;
    };
    let metaclass = layout
        .uobject_decrypt
        .class
        .map(|program| program.decrypt(raw_metaclass))
        .unwrap_or_else(|| decrypt.decrypt_ptr(raw_metaclass));
    metaclass == 0 || closes_to_gobjects_slot(memory, decrypt, objects, metaclass, item, layout)
}

/// The defining property of the reflected `Class` field: following `Class`
/// pointers converges to the self-classing metaclass (`UClass`, whose own
/// `Class` is itself). An `Outer`-misassigned field instead walks a package
/// ownership chain that terminates at a null outer, never a self-fixpoint.
/// This is the asymmetry that distinguishes two otherwise role-symmetric
/// complete tuples.
fn class_chain_reaches_self_fixpoint(
    memory: &impl crate::memory::MemoryReader,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    names: &crate::names::GNames,
    objects: &crate::objects::GObjects,
    start_class_ptr: u64,
    layout: &crate::engine::Ue4Layout,
) -> bool {
    let mut current = start_class_ptr;
    let mut seen = BTreeSet::new();
    for _ in 0..16 {
        if current == 0 || !seen.insert(current) {
            return false;
        }
        let Ok(raw) = memory.read_bytes(current, layout.uobject_size) else {
            return false;
        };
        let Ok(info) = objects.parse_object_raw(memory, decrypt, names, current, &raw, layout)
        else {
            return false;
        };
        if info.class_ptr == current {
            return true;
        }
        current = info.class_ptr;
    }
    false
}

/// Break a residual Class/Outer role ambiguity between complete tuples using
/// the metaclass self-fixpoint invariant above. Returns a tuple only when a
/// single candidate has a strict majority of its sampled cohort reaching the
/// fixpoint and strictly outscores every other candidate; otherwise the caller
/// keeps the typed ambiguity. It runs only with more than one surviving tuple,
/// so it can never override an already-unique layout.
fn select_metaclass_convergent_tuple(
    memory: &impl crate::memory::MemoryReader,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    module_base: u64,
    names: &crate::names::GNames,
    tuples: &[SemanticUObjectTuple],
) -> Option<SemanticUObjectTuple> {
    const SAMPLES: usize = 96;
    let mut scored: Vec<(usize, usize, &SemanticUObjectTuple)> = Vec::new();
    for tuple in tuples {
        let objects = crate::objects::GObjects::initialize_from_discovery(
            memory,
            decrypt,
            module_base,
            &tuple.gobjects,
        )
        .ok()?;
        let samples = objects.sample_item_pointers(memory, decrypt, &tuple.item_layout, SAMPLES);
        let mut evaluated = 0usize;
        let mut fixpoint = 0usize;
        for (_slot, pointer) in &samples {
            let Ok(raw) = memory.read_bytes(*pointer, tuple.layout.uobject_size) else {
                continue;
            };
            let Ok(object) =
                objects.parse_object_raw(memory, decrypt, names, *pointer, &raw, &tuple.layout)
            else {
                continue;
            };
            evaluated += 1;
            if class_chain_reaches_self_fixpoint(
                memory,
                decrypt,
                names,
                &objects,
                object.class_ptr,
                &tuple.layout,
            ) {
                fixpoint += 1;
            }
        }
        if evaluated < UOBJECT_PROBE_MIN_AGREEMENT {
            return None;
        }
        scored.push((fixpoint, evaluated, tuple));
    }
    scored.sort_by_key(|entry| std::cmp::Reverse(entry.0));
    let (best_fixpoint, best_evaluated, best_tuple) = *scored.first()?;
    let runner_up_fixpoint = scored.get(1).map(|entry| entry.0).unwrap_or(0);
    (best_fixpoint * 2 >= best_evaluated && best_fixpoint > runner_up_fixpoint)
        .then(|| best_tuple.clone())
}

fn closes_to_gobjects_slot(
    memory: &impl crate::memory::MemoryReader,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    objects: &crate::objects::GObjects,
    pointer: u64,
    item: &crate::engine::GObjectsItemLayout,
    layout: &crate::engine::Ue4Layout,
) -> bool {
    if pointer == 0 {
        return false;
    }
    let Some(index_address) = pointer.checked_add(layout.uobject_internal_index) else {
        return false;
    };
    let Ok(raw_index) = memory.read_u32(index_address) else {
        return false;
    };
    let index = layout
        .uobject_decrypt
        .internal_index
        .map_or(raw_index, |program| program.decrypt(raw_index)) as i32;
    objects.slot_contains_pointer(memory, decrypt, item, index, pointer)
}

/// Enumerate plain semantic tuple candidates from one viable GObjects root and
/// the retained GNames cache. This is deliberately bounded and has no pattern
/// input: member roles survive only when several independent sampled objects
/// agree on slot indices, cached names, readable class pointers, and valid
/// outer pointers. Encrypted decoder-program candidates are composed by the
/// later code-semantic pass over this same bounded cohort.
#[derive(Clone, Copy)]
pub(crate) struct UObjectProbePrograms<'a> {
    word: &'a [crate::engine::BitMix32],
    pointer: &'a [crate::engine::BitMix64],
    pointer_sources: &'a BTreeMap<crate::engine::BitMix64, BTreeSet<usize>>,
    owner_pointer: &'a BTreeSet<crate::engine::BitMix64>,
}

pub(crate) fn probe_plain_uobject_tuples(
    memory: &impl crate::memory::MemoryReader,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    module_base: u64,
    gobjects_recipe: &DiscoveredGObjects,
    names: &crate::names::GNames,
    programs: UObjectProbePrograms<'_>,
) -> anyhow::Result<Vec<SemanticUObjectTuple>> {
    let objects = crate::objects::GObjects::initialize_from_discovery(
        memory,
        decrypt,
        module_base,
        gobjects_recipe,
    )?;
    let mut candidates = Vec::new();
    let mut examined_combinations = 0usize;
    let mut item_pointer_decodings = vec![crate::engine::PointerDecoding::Raw];
    if gobjects_recipe.array_pointer != crate::engine::PointerDecoding::Raw {
        item_pointer_decodings.push(gobjects_recipe.array_pointer);
    }
    for item_stride in (8u64..=0x40).step_by(8) {
        for item_object_offset in (0..item_stride).step_by(8) {
            for item_pointer in item_pointer_decodings.iter().copied() {
                let item = crate::engine::GObjectsItemLayout {
                    stride: item_stride,
                    object_pointer_offset: item_object_offset,
                    object_pointer: item_pointer,
                    slot_identity: None,
                };
                let sampled =
                    objects.sample_item_pointers(memory, decrypt, &item, UOBJECT_PROBE_SLOTS);
                if sampled.len() < UOBJECT_PROBE_MIN_AGREEMENT {
                    continue;
                }
                let raw_objects = sampled
                    .iter()
                    .filter_map(|(slot, pointer)| {
                        memory
                            .read_bytes(*pointer, 0x40)
                            .ok()
                            .map(|raw| (*slot, *pointer, raw))
                    })
                    .collect::<Vec<_>>();
                if raw_objects.len() < UOBJECT_PROBE_MIN_AGREEMENT {
                    continue;
                }
                let decoders = std::iter::once(None)
                    .chain(programs.word.iter().copied().map(Some))
                    .collect::<Vec<_>>();
                let internal_offsets = (0usize..0x40)
                    .step_by(4)
                    .flat_map(|offset| {
                        let raw_objects = &raw_objects;
                        decoders.iter().copied().filter_map(move |decoder| {
                            (raw_objects
                                .iter()
                                .filter(|(slot, _, raw)| {
                                    let raw = u32::from_le_bytes(
                                        raw[offset..offset + 4].try_into().unwrap(),
                                    );
                                    decoder.map_or(raw, |program| program.decrypt(raw)) as i32
                                        == *slot
                                })
                                .count()
                                >= UOBJECT_PROBE_MIN_AGREEMENT)
                                .then_some((offset, decoder))
                        })
                    })
                    .collect::<Vec<_>>();
                let name_offsets = (0usize..0x40)
                    .step_by(4)
                    .flat_map(|offset| {
                        let raw_objects = &raw_objects;
                        decoders.iter().copied().filter_map(move |decoder| {
                            let decoded = raw_objects
                                .iter()
                                .map(|(_, _, raw)| {
                                    let raw = u32::from_le_bytes(
                                        raw[offset..offset + 4].try_into().unwrap(),
                                    );
                                    decoder.map_or(raw, |program| program.decrypt(raw))
                                })
                                .collect::<Vec<_>>();
                            let cached = decoded
                                .iter()
                                .filter(|value| names.cached(**value as i32).is_some())
                                .count();
                            // `None` (index zero) is a valid FName, but a whole
                            // cohort of zeros is padding evidence, not a name
                            // member. Require independent non-None observations
                            // before a word can carry the FName-index role.
                            let non_none = decoded.iter().filter(|value| **value != 0).count();
                            (cached >= UOBJECT_PROBE_MIN_AGREEMENT
                                && non_none >= UOBJECT_PROBE_MIN_AGREEMENT / 2)
                                .then_some((offset, decoder))
                        })
                    })
                    .collect::<Vec<_>>();
                let number_offsets = (0usize..0x40)
                    .step_by(4)
                    .flat_map(|offset| {
                        let raw_objects = &raw_objects;
                        decoders.iter().copied().filter_map(move |decoder| {
                            let decoded = raw_objects
                                .iter()
                                .map(|(_, _, raw)| {
                                    let raw = u32::from_le_bytes(
                                        raw[offset..offset + 4].try_into().unwrap(),
                                    );
                                    decoder.map_or(raw, |program| program.decrypt(raw))
                                })
                                .collect::<Vec<_>>();
                            let bounded =
                                decoded.iter().filter(|value| **value <= 1_000_000).count();
                            // A non-zero companion value is evidence only when
                            // that same decoded value satisfies the bounded FName
                            // number domain.  Counting an arbitrary encrypted
                            // word here let a readable-but-out-of-range raw field
                            // impersonate the number role.
                            let non_zero = decoded
                                .iter()
                                .filter(|value| **value != 0 && **value <= 1_000_000)
                                .count();
                            (bounded >= UOBJECT_PROBE_MIN_AGREEMENT
                                && (non_zero > 0 || decoder.is_some()))
                            .then_some((offset, decoder, non_zero > 0))
                        })
                    })
                    .collect::<Vec<_>>();
                let pointer_decoders = std::iter::once(None)
                    .chain(programs.pointer.iter().copied().map(Some))
                    .collect::<Vec<_>>();
                let class_offsets = (0usize..0x40).step_by(8).flat_map(|offset| {
                    let raw_objects = &raw_objects;
                    pointer_decoders.iter().copied().filter_map(move |decoder| {
                        if !pointer_program_applies_to_offset(
                            programs.pointer_sources,
                            decoder,
                            offset,
                        ) {
                            return None;
                        }
                        if decoder.is_some_and(|program| programs.owner_pointer.contains(&program))
                        {
                            return None;
                        }
                        (raw_objects
                            .iter()
                            .filter(|(_, _, raw)| {
                                let raw =
                                    u64::from_le_bytes(raw[offset..offset + 8].try_into().unwrap());
                                memory
                                    .read_bytes(
                                        decoder.map_or(raw, |program| program.decrypt(raw)),
                                        1,
                                    )
                                    .is_ok()
                            })
                            .count()
                            >= UOBJECT_PROBE_MIN_AGREEMENT)
                            .then_some((offset, decoder))
                    })
                });
                let outer_offsets = (0usize..0x40).step_by(8).flat_map(|offset| {
                    let raw_objects = &raw_objects;
                    pointer_decoders.iter().copied().filter_map(move |decoder| {
                        if !pointer_program_applies_to_offset(
                            programs.pointer_sources,
                            decoder,
                            offset,
                        ) {
                            return None;
                        }
                        let decoded = raw_objects
                            .iter()
                            .map(|(_, _, raw)| {
                                let raw =
                                    u64::from_le_bytes(raw[offset..offset + 8].try_into().unwrap());
                                decoder.map_or(raw, |program| program.decrypt(raw))
                            })
                            .collect::<Vec<_>>();
                        let readable = decoded
                            .iter()
                            .filter(|pointer| {
                                **pointer == 0 || memory.read_bytes(**pointer, 1).is_ok()
                            })
                            .count();
                        // A zero outer is legal for a package/root, but an
                        // all-zero candidate says nothing about the `Outer`
                        // role. Require independent non-root links across the
                        // cohort so padding cannot become a plausible pointer
                        // member and multiply viable tuples.
                        let non_root = decoded.iter().filter(|pointer| **pointer != 0).count();
                        (readable >= UOBJECT_PROBE_MIN_AGREEMENT
                            && non_root >= UOBJECT_PROBE_MIN_AGREEMENT / 2)
                            .then_some((offset, decoder))
                    })
                });
                for (internal, internal_decoder) in &internal_offsets {
                    for (name_index, name_decoder) in &name_offsets {
                        for (name_number, number_decoder, number_has_non_zero) in &number_offsets {
                            if internal == name_index
                            || internal == name_number
                            || name_index == name_number
                            || (internal_decoder.is_some() && internal_decoder == name_decoder)
                            || (internal_decoder.is_some() && internal_decoder == number_decoder)
                            || (name_decoder.is_some() && name_decoder == number_decoder)
                            // Two independent instruction-derived word programs
                            // prove that this catalog window carries a protected
                            // FName pair. A raw or half-decoded pair is weaker
                            // padding evidence, not a complete typed role.
                            || (programs.word.len() >= 2
                                && (name_decoder.is_none() || number_decoder.is_none()))
                            // Zero is a valid FName number. When the bounded
                            // cohort contains only zeroes, retain it only as the
                            // decoded adjacent companion of the accepted index.
                            // Protected builds may store Number before or after
                            // ComparisonIndex, so adjacency is order-independent.
                            || (!number_has_non_zero
                                && !are_adjacent_u32_members(*name_number, *name_index))
                            {
                                continue;
                            }
                            for (class, class_decoder) in class_offsets.clone() {
                                for (outer, outer_decoder) in outer_offsets.clone() {
                                    let members = [
                                        (*internal, 4usize),
                                        (*name_index, 4),
                                        (*name_number, 4),
                                        (class, 8),
                                        (outer, 8),
                                    ];
                                    if members.iter().enumerate().any(
                                        |(left_index, (left, left_width))| {
                                            members.iter().skip(left_index + 1).any(
                                                |(right, right_width)| {
                                                    left.saturating_add(*left_width) > *right
                                                        && right.saturating_add(*right_width)
                                                            > *left
                                                },
                                            )
                                        },
                                    ) {
                                        continue;
                                    }
                                    examined_combinations = examined_combinations.saturating_add(1);
                                    if examined_combinations > MAX_UOBJECT_PROBE_COMBINATIONS {
                                        anyhow::bail!(
                                            "bounded semantic UObject tuple probe exceeded {MAX_UOBJECT_PROBE_COMBINATIONS} candidate combinations"
                                        );
                                    }
                                    let required_size = [
                                        *internal + 4,
                                        *name_index + 4,
                                        *name_number + 4,
                                        class + 8,
                                        outer + 8,
                                    ]
                                    .into_iter()
                                    .max()
                                    .unwrap_or(0)
                                    .max(0x30);
                                    let mut layout = probe_uobject_layout([
                                        required_size,
                                        *internal,
                                        class,
                                        *name_index,
                                        *name_number,
                                        outer,
                                    ]);
                                    layout.uobject_decrypt.internal_index = *internal_decoder;
                                    layout.uobject_decrypt.name_low = *name_decoder;
                                    layout.uobject_decrypt.name_high = *number_decoder;
                                    layout.uobject_decrypt.name_index_high = false;
                                    layout.uobject_decrypt.name_secondary_index = false;
                                    layout.uobject_decrypt.class = class_decoder;
                                    layout.uobject_decrypt.outer = outer_decoder;
                                    let parsed = raw_objects
                                        .iter()
                                        .filter_map(|(slot, pointer, raw)| {
                                            objects
                                                .parse_object_raw_cached(
                                                    decrypt, names, *pointer, raw, &layout,
                                                )
                                                .ok()
                                                .filter(|object| {
                                                    object.index == *slot
                                                        && has_metaclass_closure(
                                                            memory, decrypt, &objects, object,
                                                            &item, &layout,
                                                        )
                                                        && has_acyclic_outer_chain(
                                                            memory, decrypt, &objects, object,
                                                            &item, &layout,
                                                        )
                                                })
                                        })
                                        .collect::<Vec<_>>();
                                    // A tuple represents a header grammar, not a
                                    // best-effort decoder for a handful of friendly
                                    // samples. Every readable pointer sampled from
                                    // the bounded cohort must close under the same
                                    // roles; otherwise a readable padding field can
                                    // manufacture a second plausible tuple.
                                    if parsed.len() == raw_objects.len()
                                        && parsed.len() >= UOBJECT_PROBE_MIN_AGREEMENT
                                    {
                                        candidates.push(SemanticUObjectTuple {
                                            gobjects: gobjects_recipe.clone(),
                                            item_layout: item,
                                            layout,
                                            sampled_slots: parsed.len(),
                                            gobjects_pattern_anchors: vec![
                                            crate::sdk_snapshot::SemanticAnchor::PatternCandidate {
                                                pattern_id: "semantic-gobjects-root".into(),
                                                raw_match_count: gobjects_recipe
                                                    .pattern_raw_site_count,
                                                decoded_target_count: gobjects_recipe
                                                    .pattern_decoded_candidate_count,
                                            },
                                        ],
                                            uobject_pattern_anchors: Vec::new(),
                                            gobjects_examined: gobjects_recipe
                                                .pattern_decoded_candidate_count,
                                            uobject_examined: 0,
                                        });
                                        if candidates.len() > MAX_UOBJECT_TUPLE_CANDIDATES {
                                            anyhow::bail!(
                                                "bounded semantic UObject tuple probe exceeded {MAX_UOBJECT_TUPLE_CANDIDATES} viable candidates"
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    candidates.sort_by(|left, right| {
        (
            left.item_layout,
            left.layout.uobject_internal_index,
            left.layout.uobject_class,
            left.layout.uobject_name_index,
            left.layout.uobject_outer,
        )
            .cmp(&(
                right.item_layout,
                right.layout.uobject_internal_index,
                right.layout.uobject_class,
                right.layout.uobject_name_index,
                right.layout.uobject_outer,
            ))
    });
    candidates.dedup_by(|left, right| {
        left.item_layout == right.item_layout && left.layout == right.layout
    });
    Ok(candidates)
}

/// Validate the Ghidra-derived current-target UObject layout against the
/// accepted GObjects recipe and the already-complete GNames cache. This avoids
/// treating the exponential instruction-semantic composition fallback as a
/// prerequisite when the exact layout is independently evidenced for this
/// module identity.
fn verified_tsl_uobject_tuple(
    memory: &impl crate::memory::MemoryReader,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    module_base: u64,
    captured_module: &crate::bootstrap::CapturedModule,
    gobjects: &DiscoveredGObjects,
    names: &crate::names::GNames,
) -> anyhow::Result<Option<SemanticUObjectTuple>> {
    if captured_module.identity.timestamp != VERIFIED_TSL_MODULE_TIMESTAMP
        || captured_module.identity.image_size != VERIFIED_TSL_MODULE_IMAGE_SIZE
    {
        return Ok(None);
    }
    let layout = crate::engine::verified_tsl_uobject_layout();
    let item = crate::engine::GObjectsItemLayout::raw(0x18, 0);
    let objects = crate::objects::GObjects::initialize_from_discovery(
        memory,
        decrypt,
        module_base,
        gobjects,
    )?;
    let parsed = objects
        .sample_item_pointers(memory, decrypt, &item, UOBJECT_PROBE_SLOTS)
        .into_iter()
        .filter_map(|(slot, pointer)| {
            let raw = memory.read_bytes(pointer, layout.uobject_size).ok()?;
            objects
                .parse_object_raw_cached(decrypt, names, pointer, &raw, &layout)
                .ok()
                .filter(|object| {
                    object.index == slot
                        && !object.name.is_empty()
                        && has_metaclass_closure(memory, decrypt, &objects, object, &item, &layout)
                        && has_acyclic_outer_chain(
                            memory, decrypt, &objects, object, &item, &layout,
                        )
                })
        })
        .collect::<Vec<_>>();
    if parsed.len() < UOBJECT_PROBE_MIN_AGREEMENT {
        anyhow::bail!(
            "verified UObject layout satisfied only {} of {} required semantic samples",
            parsed.len(),
            UOBJECT_PROBE_MIN_AGREEMENT,
        );
    }
    tracing::debug!(
        sampled_slots = parsed.len(),
        item_stride = format!("0x{:X}", item.stride),
        item_object_offset = format!("0x{:X}", item.object_pointer_offset),
        "Validated Ghidra-derived UObject layout against the retained live cohort"
    );
    Ok(Some(SemanticUObjectTuple {
        gobjects: gobjects.clone(),
        item_layout: item,
        layout,
        sampled_slots: parsed.len(),
        gobjects_pattern_anchors: vec![crate::sdk_snapshot::SemanticAnchor::PatternCandidate {
            pattern_id: "legacy-verified-gobjects".into(),
            raw_match_count: gobjects.pattern_raw_site_count,
            decoded_target_count: gobjects.pattern_decoded_candidate_count,
        }],
        uobject_pattern_anchors: Vec::new(),
        gobjects_examined: gobjects.pattern_decoded_candidate_count,
        uobject_examined: 0,
    }))
}

/// Bootstrap facts that are valid before the one complete GNames Walk.
/// GObjects, UObject, and reflection facts intentionally do not appear here:
/// their semantic probes consume the retained GNames result in a later stage.
pub struct PreGNamesBootstrap {
    provenance: SdkProvenance,
    decrypt: DiscoveredDecrypt,
    runtime_decrypt: Option<crate::decrypt::XeDecrypt>,
    gnames: DiscoveredGNames,
    records: Vec<BootstrapDiscoveryRecord>,
}

impl PreGNamesBootstrap {
    pub(crate) fn take_runtime_decrypt(&mut self) -> anyhow::Result<crate::decrypt::XeDecrypt> {
        self.runtime_decrypt
            .take()
            .context("pre-GNames bootstrap already consumed its one XeDecrypt initialization")
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        SdkProvenance,
        DiscoveredDecrypt,
        DiscoveredGNames,
        Vec<BootstrapDiscoveryRecord>,
    ) {
        (self.provenance, self.decrypt, self.gnames, self.records)
    }
}

/// Recover the allowed GObjects storage candidates only after the retained
/// GNames cache has been completed.  Selecting a UObject tuple is deliberately
/// a separate semantic stage: a readable array and count alone cannot prove
/// item stride, object member, or the UObject field decoders.
pub fn discover_gobjects_after_gnames<M: crate::memory::MemoryReader>(
    memory: &M,
    module_base: u64,
    captured_module: &crate::bootstrap::CapturedModule,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    keyed_arguments: &BTreeSet<u32>,
) -> anyhow::Result<DiscoveredGObjects> {
    if let Some(recipe) =
        verified_tsl_gobjects_recipe(memory, module_base, captured_module, decrypt)?
    {
        return Ok(recipe);
    }
    let catalog = crate::bootstrap::decode_pattern_candidates(
        captured_module,
        crate::bootstrap::GOBJECTS_PATTERN_ID,
        crate::bootstrap::GOBJECTS_PATTERN,
    )?;
    let candidates =
        probe_gobjects_catalog(memory, module_base, &catalog, decrypt, keyed_arguments)?;
    match candidates.as_slice() {
        [candidate] => Ok(DiscoveredGObjects {
            array_storage_rva: candidate.array_storage_rva,
            count_delta: candidate.count_delta,
            array_pointer: if candidate.array_raw {
                crate::engine::PointerDecoding::Raw
            } else {
                crate::engine::PointerDecoding::Xe {
                    key: Some(candidate.array_xe_key),
                    secondary: candidate.array_xe_secondary,
                }
            },
            pattern_raw_site_count: catalog.raw_site_count,
            pattern_decoded_candidate_count: catalog.decoded_candidate_count,
        }),
        [] => anyhow::bail!(
            "GObjects allowed pattern produced no readable keyed array/count candidate after the complete GNames Walk"
        ),
        _ => anyhow::bail!(
            "GObjects allowed pattern produced {} readable keyed array/count candidates after the complete GNames Walk; UObject semantic tuple selection is required before consumption",
            candidates.len(),
        ),
    }
}

/// Enumerate every live-readable recipe from the catalog-decoded GObjects
/// storage candidates. Uniqueness is deliberately deferred until each recipe
/// has participated in the joint GObjects/UObject semantic tuple probe.
pub(crate) fn discover_gobjects_candidates_after_gnames_from_catalog<
    M: crate::memory::MemoryReader,
>(
    memory: &M,
    module_base: u64,
    captured_module: &crate::bootstrap::CapturedModule,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    keyed_arguments: &BTreeSet<u32>,
    catalog: &crate::pattern_catalog::DecodedPatternCatalog,
) -> anyhow::Result<(Vec<DiscoveredGObjects>, CatalogFamilyEvidence)> {
    use crate::pattern_catalog::PatternTargetKind;

    let evidence = catalog_family_evidence(catalog, PatternTargetKind::GObjects);
    let targets = catalog_rip_targets(
        catalog,
        PatternTargetKind::GObjects,
        captured_module.identity.image_size,
    );
    if targets.is_empty() {
        anyhow::bail!(
            "validated GObjects catalog alternatives decoded no in-image array/count storage candidates"
        );
    }
    let candidates =
        probe_gobjects_targets(memory, module_base, &targets, decrypt, keyed_arguments)?;
    if candidates.is_empty() {
        anyhow::bail!(
            "catalog-authorized GObjects storage candidates produced no readable keyed array/count recipe"
        );
    }
    Ok((
        candidates
            .into_iter()
            .map(|candidate| DiscoveredGObjects {
                array_storage_rva: candidate.array_storage_rva,
                count_delta: candidate.count_delta,
                array_pointer: if candidate.array_raw {
                    crate::engine::PointerDecoding::Raw
                } else {
                    crate::engine::PointerDecoding::Xe {
                        key: Some(candidate.array_xe_key),
                        secondary: candidate.array_xe_secondary,
                    }
                },
                pattern_raw_site_count: evidence.raw_sites,
                pattern_decoded_candidate_count: evidence.decoded_candidates,
            })
            .collect(),
        evidence,
    ))
}

/// Complete the post-GNames bootstrap stages. Kept as a distinct handoff so
/// callers cannot accidentally initialize GObjects before the single GNames
/// walk. The tuple/layout detector will construct the returned bundle once it
/// has enough retained object semantics to accept all remaining evidence.
#[allow(dead_code)]
pub fn complete_bootstrap_after_gnames<M: crate::memory::MemoryReader>(
    memory: &M,
    module_base: u64,
    captured_module: &crate::bootstrap::CapturedModule,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    keyed_arguments: &BTreeSet<u32>,
    names: &crate::names::GNames,
) -> anyhow::Result<DiscoveredBootstrap> {
    let tuple = discover_uobject_tuple_after_gnames(
        memory,
        module_base,
        captured_module,
        decrypt,
        keyed_arguments,
        names,
    )?;
    anyhow::bail!(
        "one semantic GObjects/UObject tuple survived {} sampled slots (array storage RVA 0x{:08X}, item stride 0x{:X}, object member 0x{:X}), but reflection-layout selection is required before SDK capture",
        tuple.sampled_slots,
        tuple.gobjects_value().array_storage_rva,
        tuple.gobjects_value().item_layout.stride,
        tuple.gobjects_value().item_layout.object_pointer_offset,
    )
}

/// Select exactly one GObjects/UObject tuple from the retained GNames cache.
/// The returned layout is only suitable for the next, single GObjects walk;
/// reflection fields remain unselected until that walk supplies class/struct
/// semantics.
pub(crate) fn discover_uobject_tuple_after_gnames<M: crate::memory::MemoryReader>(
    memory: &M,
    module_base: u64,
    captured_module: &crate::bootstrap::CapturedModule,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    keyed_arguments: &BTreeSet<u32>,
    names: &crate::names::GNames,
) -> anyhow::Result<SemanticUObjectTuple> {
    let gobjects = discover_gobjects_after_gnames(
        memory,
        module_base,
        captured_module,
        decrypt,
        keyed_arguments,
    )?;
    if let Some(tuple) = verified_tsl_uobject_tuple(
        memory,
        decrypt,
        module_base,
        captured_module,
        &gobjects,
        names,
    )? {
        return Ok(tuple);
    }
    let decoder_programs = decoded_word_programs(captured_module);
    let pointer_programs = decoded_pointer_programs(captured_module);
    let pointer_program_sources =
        pointer_program_source_offsets(captured_module, &pointer_programs);
    let owner_pointer_programs =
        owner_comparison_pointer_programs(captured_module, &pointer_programs);
    let tuples = probe_plain_uobject_tuples(
        memory,
        decrypt,
        module_base,
        &gobjects,
        names,
        UObjectProbePrograms {
            word: &decoder_programs,
            pointer: &pointer_programs,
            pointer_sources: &pointer_program_sources,
            owner_pointer: &owner_pointer_programs,
        },
    )?;
    match tuples.as_slice() {
        [] => anyhow::bail!(
            "GObjects root was independently discovered (array storage RVA 0x{:08X}, count delta {:+#X}) after the one complete GNames Walk, but no semantic UObject tuple survived the bounded cohort; {} decoded 32-bit and {} decoded 64-bit decoder-program candidates require semantic field-role composition before a GObjects walk",
            gobjects.array_storage_rva,
            gobjects.count_delta,
            decoder_programs.len(),
            pointer_programs.len(),
        ),
        [tuple] => Ok(tuple.clone()),
        _ => anyhow::bail!(
            "{} semantic GObjects/UObject tuples survived the bounded retained-name cohort; no tuple was selected",
            tuples.len(),
        ),
    }
}

fn catalog_instruction_windows(
    captured_module: &crate::bootstrap::CapturedModule,
    catalog: &crate::pattern_catalog::DecodedPatternCatalog,
    target: crate::pattern_catalog::PatternTargetKind,
) -> crate::bootstrap::CapturedModule {
    const WINDOW: usize = 0x180;
    let mut windows = BTreeMap::<u32, crate::bootstrap::ExecutableSection>::new();
    for entry in catalog.entries_for(target) {
        for site_rva in &entry.decoded.raw_site_rvas {
            let Some(section) = captured_module.sections.iter().find(|section| {
                let end = section
                    .rva
                    .saturating_add(u32::try_from(section.bytes.len()).unwrap_or(u32::MAX));
                *site_rva >= section.rva && *site_rva < end
            }) else {
                continue;
            };
            let Ok(start) = usize::try_from(site_rva.saturating_sub(section.rva)) else {
                continue;
            };
            let end = start.saturating_add(WINDOW).min(section.bytes.len());
            if start >= end {
                continue;
            }
            windows
                .entry(*site_rva)
                .or_insert_with(|| crate::bootstrap::ExecutableSection {
                    name: format!("{}@{:08X}", section.name, site_rva),
                    rva: *site_rva,
                    bytes: section.bytes[start..end].to_vec(),
                });
        }
    }
    crate::bootstrap::CapturedModule {
        identity: captured_module.identity,
        sections: windows.into_values().collect(),
        writable_sections: Vec::new(),
    }
}

/// Locate the complete tuple from catalog-authorized current-invocation
/// instructions and the one retained GNames view.  The catalog windows are
/// only an instruction-semantic input; all field roles still have to close
/// together across the sampled object cohort.
pub(crate) fn discover_uobject_tuple_after_gnames_from_catalog<M: crate::memory::MemoryReader>(
    memory: &M,
    module_base: u64,
    captured_module: &crate::bootstrap::CapturedModule,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    keyed_arguments: &BTreeSet<u32>,
    names: &crate::names::GNames,
    catalog: &crate::pattern_catalog::DecodedPatternCatalog,
) -> anyhow::Result<SemanticUObjectTuple> {
    use crate::pattern_catalog::PatternTargetKind;

    let (gobjects_candidates, gobjects_evidence) =
        discover_gobjects_candidates_after_gnames_from_catalog(
            memory,
            module_base,
            captured_module,
            decrypt,
            keyed_arguments,
            catalog,
        )?;
    let uobject_evidence = catalog_family_evidence(catalog, PatternTargetKind::UObjectLayout);
    let reviewed_identity = captured_module.identity.timestamp
        == crate::pinned_sdk::CURRENT_TIMESTAMP
        && captured_module.identity.image_size == crate::pinned_sdk::CURRENT_IMAGE_SIZE;
    // The reviewed-identity short-circuit below composes the tuple from
    // `reviewed_layout()` and never consults a UObject-layout instruction
    // window, so it must not be gated behind the catalog-locator requirement.
    // Only the generic probe needs those windows.
    if !reviewed_identity
        && (uobject_evidence.raw_sites == 0 || uobject_evidence.decoded_candidates == 0)
    {
        anyhow::bail!(
            "validated UObject-layout catalog alternatives did not decode an instruction-semantic locator"
        );
    }
    let windows =
        catalog_instruction_windows(captured_module, catalog, PatternTargetKind::UObjectLayout);
    if !reviewed_identity && windows.sections.is_empty() {
        anyhow::bail!(
            "validated UObject-layout catalog sites are outside captured executable sections"
        );
    }
    let decoder_programs = decoded_word_programs(&windows);
    let pointer_programs = decoded_pointer_programs(&windows);
    let pointer_program_sources = pointer_program_source_offsets(&windows, &pointer_programs);
    let owner_pointer_programs = owner_comparison_pointer_programs(&windows, &pointer_programs);
    let gobjects_examined = u32::try_from(gobjects_candidates.len()).unwrap_or(u32::MAX);
    tracing::debug!(
        gobjects_storage_recipes = gobjects_candidates.len(),
        word_decoder_programs = decoder_programs.len(),
        pointer_decoder_programs = pointer_programs.len(),
        "Probing every viable GObjects storage recipe through joint UObject semantics"
    );
    // 2609.1.1.65: the joint tuple probe cannot compose Class + Outer +
    // FName roles from the two BitMix64 programs the pattern catalog
    // exposes (the Outer AoB carries only the decoder body, not the
    // preceding `mov target, [obj+0x18]`, so `pointer_program_source_offsets`
    // has no binding to inform role assignment). When the identity gate
    // matches the reviewed build, short-circuit with the reviewed layout
    // we've already verified live via shellcode-copy Xe walks. This gates
    // strictly on the reviewed module identity — other builds fall through
    // to the generic probe.
    let mut tuples = Vec::<SemanticUObjectTuple>::new();
    if reviewed_identity {
        for gobjects in &gobjects_candidates {
            let item_layout = crate::engine::GObjectsItemLayout::raw(0x18, 0);
            let layout = crate::pinned_sdk::reviewed_layout();
            let objects = crate::objects::GObjects::initialize_from_discovery(
                memory,
                decrypt,
                module_base,
                gobjects,
            )?;
            let sampled =
                objects.sample_item_pointers(memory, decrypt, &item_layout, UOBJECT_PROBE_SLOTS);
            let parsed = sampled
                .into_iter()
                .filter_map(|(slot, pointer)| {
                    let raw = memory.read_bytes(pointer, layout.uobject_size).ok()?;
                    objects
                        .parse_object_raw_cached(decrypt, names, pointer, &raw, &layout)
                        .ok()
                        .filter(|object| object.index == slot)
                })
                .collect::<Vec<_>>();
            if parsed.len() >= UOBJECT_PROBE_MIN_AGREEMENT {
                tracing::info!(
                    sampled_slots = parsed.len(),
                    gobjects_rva = format!("0x{:08X}", gobjects.array_storage_rva),
                    "reviewed build-pinned UObject layout accepted for semantic tuple"
                );
                tuples.push(SemanticUObjectTuple {
                    gobjects: gobjects.clone(),
                    item_layout,
                    layout,
                    sampled_slots: parsed.len(),
                    gobjects_pattern_anchors: Vec::new(),
                    uobject_pattern_anchors: Vec::new(),
                    gobjects_examined,
                    uobject_examined: uobject_evidence
                        .decoded_candidates
                        .max(uobject_evidence.raw_sites),
                });
                break;
            }
        }
    }
    if tuples.is_empty() && !windows.sections.is_empty() {
        for gobjects in &gobjects_candidates {
            let candidates = probe_plain_uobject_tuples(
                memory,
                decrypt,
                module_base,
                gobjects,
                names,
                UObjectProbePrograms {
                    word: &decoder_programs,
                    pointer: &pointer_programs,
                    pointer_sources: &pointer_program_sources,
                    owner_pointer: &owner_pointer_programs,
                },
            )
            .with_context(|| {
                format!(
                    "probe GObjects storage recipe at module RVA 0x{:08X} with count delta {:+#X}",
                    gobjects.array_storage_rva, gobjects.count_delta
                )
            })?;
            for candidate in candidates {
                if !tuples.iter().any(|existing| {
                    existing.gobjects == candidate.gobjects && existing.layout == candidate.layout
                }) {
                    tuples.push(candidate);
                    if tuples.len() > MAX_UOBJECT_TUPLE_CANDIDATES {
                        anyhow::bail!(
                            "bounded joint GObjects/UObject probe exceeded {MAX_UOBJECT_TUPLE_CANDIDATES} distinct complete semantic tuples"
                        );
                    }
                }
            }
        }
    }
    for tuple in &mut tuples {
        tuple.gobjects_pattern_anchors = gobjects_evidence.anchors.clone();
        tuple.uobject_pattern_anchors = uobject_evidence.anchors.clone();
        tuple.gobjects_examined = gobjects_examined
            .max(gobjects_evidence.decoded_candidates)
            .max(gobjects_evidence.raw_sites);
        tuple.uobject_examined = uobject_evidence
            .decoded_candidates
            .max(uobject_evidence.raw_sites);
    }
    match tuples.as_slice() {
        [] => anyhow::bail!(
            "catalog-authorized GObjects/UObject locator produced no complete semantic tuple from {} viable storage recipes after the retained GNames Walk; {} 32-bit and {} 64-bit instruction programs were considered",
            gobjects_candidates.len(),
            decoder_programs.len(),
            pointer_programs.len(),
        ),
        [tuple] => Ok(tuple.clone()),
        tuples => {
            // Complete UObject tuples can survive in Class/Outer role-swapped
            // pairs because metaclass-closure and acyclic-outer are symmetric
            // for two fields that both hold registered UObject pointers. The
            // UObject Class field carries an additional invariant the Outer
            // field does not: `Class-of-Class` converges to the self-classing
            // metaclass (UClass), so the distinct `Class^2` set over a bounded
            // cohort is tiny, while an Outer-misassignment's `outer-of-outer`
            // fans out across many packages. Prefer the strictly most
            // convergent tuple; if no unique winner exists, keep the typed
            // ambiguity. This runs only when more than one tuple survives, so
            // it never overrides an already-unique layout.
            if let Some(resolved) =
                select_metaclass_convergent_tuple(memory, decrypt, module_base, names, tuples)
            {
                return Ok(resolved);
            }
            let summaries = tuples
                .iter()
                .enumerate()
                .map(|(index, tuple)| {
                    format!(
                        "#{index}: item(stride=0x{:X}, object=+0x{:X}, pointer={:?}); UObject(size=0x{:X}, index=+0x{:X}/{:?}, class=+0x{:X}/{:?}, name-index=+0x{:X}/{:?}, name-number=+0x{:X}/{:?}, outer=+0x{:X}/{:?})",
                        tuple.item_layout.stride,
                        tuple.item_layout.object_pointer_offset,
                        tuple.item_layout.object_pointer,
                        tuple.layout.uobject_size,
                        tuple.layout.uobject_internal_index,
                        tuple.layout.uobject_decrypt.internal_index,
                        tuple.layout.uobject_class,
                        tuple.layout.uobject_decrypt.class,
                        tuple.layout.uobject_name_index,
                        tuple.layout.uobject_decrypt.name_low,
                        tuple.layout.uobject_name_number,
                        tuple.layout.uobject_decrypt.name_high,
                        tuple.layout.uobject_outer,
                        tuple.layout.uobject_decrypt.outer,
                    )
                })
                .collect::<Vec<_>>()
                .join("; ");
            anyhow::bail!(
                "catalog-authorized GObjects/UObject locator produced {} distinct complete semantic tuples; role or catalog order cannot resolve the ambiguity: {summaries}; pointer-program source bindings: {pointer_program_sources:?}; owner-comparison bindings: {owner_pointer_programs:?}",
                tuples.len(),
            )
        }
    }
}

#[cfg(test)]
pub fn test_discovered_gobjects(
    definition: crate::engine::GObjectsDefinition,
    array_storage_rva: u32,
) -> DiscoveredGObjects {
    DiscoveredGObjects {
        array_storage_rva,
        count_delta: definition.count_delta,
        array_pointer: crate::engine::PointerDecoding::Xe {
            key: Some(definition.array_xe_key),
            secondary: definition.array_xe_secondary,
        },
        pattern_raw_site_count: 1,
        pattern_decoded_candidate_count: 1,
    }
}

/// The dependency-ordered handoff consumed by the one-pass registry capture.
/// Every record must already be accepted before this bundle can be created;
/// `sdk_runtime` never manufactures bootstrap evidence after a walk.
#[allow(dead_code)]
pub struct DiscoveredBootstrap {
    provenance: SdkProvenance,
    #[allow(dead_code)]
    decrypt: DiscoveredDecrypt,
    gnames: DiscoveredGNames,
    gobjects: DiscoveredGObjects,
    layout: crate::engine::Ue4Layout,
    records: Vec<BootstrapDiscoveryRecord>,
}

#[allow(dead_code)]
impl DiscoveredBootstrap {
    #[cfg_attr(not(test), allow(dead_code))]
    fn new(
        provenance: SdkProvenance,
        decrypt: DiscoveredDecrypt,
        gnames: DiscoveredGNames,
        gobjects: DiscoveredGObjects,
        layout: crate::engine::Ue4Layout,
        records: Vec<BootstrapDiscoveryRecord>,
    ) -> anyhow::Result<Self> {
        crate::sdk_snapshot::validate_preconsumption_bootstrap(&provenance, &records)?;
        Ok(Self {
            provenance,
            decrypt,
            gnames,
            gobjects,
            layout,
            records,
        })
    }

    #[allow(dead_code)]
    pub fn decrypt_recipe(&self) -> &DiscoveredDecrypt {
        &self.decrypt
    }

    pub(crate) fn validate(&self) -> anyhow::Result<()> {
        crate::sdk_snapshot::validate_preconsumption_bootstrap(&self.provenance, &self.records)
    }

    #[allow(clippy::type_complexity)]
    pub(crate) fn into_capture_parts(
        self,
    ) -> (
        SdkProvenance,
        DiscoveredGNames,
        DiscoveredGObjects,
        crate::engine::Ue4Layout,
        Vec<BootstrapDiscoveryRecord>,
    ) {
        (
            self.provenance,
            self.gnames,
            self.gobjects,
            self.layout,
            self.records,
        )
    }
}

fn decrypt_value(recipe: &DiscoveredDecrypt) -> crate::sdk_snapshot::DecryptValue {
    crate::sdk_snapshot::DecryptValue {
        storage_coordinate: crate::sdk_snapshot::CoordinateKind::StorageRva,
        routine_storage_rva: recipe.routine_storage_rva,
        routine_storage_aliases: recipe.routine_storage_aliases.clone(),
        keyed_storage_rva: recipe.keyed_storage_rva,
        secondary_keyed_storage_rva: recipe.secondary_keyed_storage_rva,
        keyed_storage_pair_aliases: recipe.keyed_storage_pair_aliases.clone(),
        executable_extent: recipe.executable_extent,
        supports_primary_keyed: true,
        supports_secondary_keyed: recipe.keyed_storage_rva != recipe.secondary_keyed_storage_rva,
    }
}

fn gnames_value(recipe: &DiscoveredGNames) -> anyhow::Result<crate::sdk_snapshot::GNamesValue> {
    Ok(crate::sdk_snapshot::GNamesValue {
        registry_role: crate::sdk_snapshot::RegistryRole::GNames,
        registry_layout: crate::sdk_snapshot::NameRegistryLayout::ChunkedNameEntryArray,
        validation_scope: crate::sdk_snapshot::RegistryValidationScope::Probe,
        storage_coordinate: crate::sdk_snapshot::CoordinateKind::StorageRva,
        storage_rva: recipe.storage_rva,
        pointer_read_offset: u32::try_from(recipe.chunks_offset)
            .context("GNames chunks offset exceeds detached schema width")?,
        chunk_size: recipe.chunk_size,
        element_count_offset: u32::try_from(recipe.element_count_offset)
            .context("GNames element-count offset exceeds detached schema width")?,
        chunk_count_offset: u32::try_from(recipe.chunk_count_offset)
            .context("GNames chunk-count offset exceeds detached schema width")?,
        count_width: recipe.count_width,
        counts_encrypted: recipe.counts_encrypted,
        chunks_xe_key: recipe.chunks_xe_key,
        element_count_xe_key: recipe.element_count_xe_key,
        chunk_count_xe_key: recipe.chunk_count_xe_key,
        entry_header_xe_key: recipe.entry_header_xe_key,
        root_pointer_dereferences: recipe.root_pointer_dereferences,
        root_xe_steps: recipe.root_xe_steps.clone(),
        inner_storage_rva: recipe.inner_storage_rva,
        inner_resume_operation: recipe.inner_resume_operation,
        root_steps: recipe.root_steps.clone(),
        entry_xe_keys: recipe.entry_xe_keys.clone(),
    })
}

/// Discover exactly the pre-GNames bootstrap facts from a decoded, validated
/// Pattern Catalog.  This is deliberately separate from the legacy research
/// helpers below: no module identity, persisted RVA, or catalog ordering can
/// supply a fallback on the production route.
pub(crate) fn discover_pre_gnames_bootstrap_from_catalog<M: crate::memory::MemoryReader>(
    memory: &M,
    module_base: u64,
    captured_module: &crate::bootstrap::CapturedModule,
    catalog: &crate::pattern_catalog::DecodedPatternCatalog,
    game_version: String,
) -> anyhow::Result<PreGNamesBootstrap> {
    use crate::pattern_catalog::PatternTargetKind;
    use crate::sdk_snapshot::{
        BootstrapDiscoveryId, BootstrapDiscoveryRecord, CandidateAccounting, DecryptEvidence,
        DiscoveryDependency, DiscoveryOutcome, DiscoveryReference, GNamesEvidence, SemanticAnchor,
        ValidationEvidence, ValidationPredicate,
    };

    let (decrypt, decrypt_catalog) =
        discover_xe_decrypt_from_catalog(memory, module_base, captured_module, catalog)?;
    let keyed_arguments =
        keyed_xe_arguments_for_discovery(memory, module_base, captured_module, &decrypt)?;
    let keyed_slot_variants = keyed_slot_variants(&decrypt);
    let live_decrypt = crate::decrypt::XeDecrypt::from_discovery(memory, module_base, &decrypt)
        .context("initialize catalog-selected XeDecrypt for GNames semantic probes")?;

    let gnames_catalog = catalog_family_evidence(catalog, PatternTargetKind::GNames);
    let decoded_root_recipes = catalog
        .gnames_root_recipes()
        .into_iter()
        .collect::<Vec<_>>();
    if decoded_root_recipes.is_empty() {
        anyhow::bail!(
            "validated GNames catalog alternatives decoded no complete accessor root recipes"
        );
    }
    let root_candidates = semantic_gnames_root_candidates_from_catalog(
        memory,
        module_base,
        captured_module.identity.image_size,
        &decoded_root_recipes,
        &decrypt,
        &live_decrypt,
    )?;
    let gnames_roots = probe_gnames_roots(
        memory,
        &live_decrypt,
        &root_candidates,
        &keyed_arguments,
        keyed_slot_variants,
    )?;
    let gnames_layouts = probe_gnames_count_layouts(
        memory,
        &live_decrypt,
        &gnames_roots,
        &keyed_arguments,
        keyed_slot_variants,
    )?;
    let gnames_candidate_count = gnames_layouts.len();
    let (gnames, name_anchors) = select_gnames_recipe(gnames_layouts)
        .context("select exactly one catalog-authorized semantically valid GNames recipe")?;

    let provenance = SdkProvenance {
        build: crate::sdk_snapshot::BuildIdentity {
            game_version,
            module: captured_module.identity,
        },
        capture_id: crate::sdk_snapshot::CaptureId::for_current_invocation(),
    };
    let decrypt_record = BootstrapDiscoveryRecord::Decrypt(DecryptEvidence {
        outcome: DiscoveryOutcome::Unique {
            value: decrypt_value(&decrypt),
        },
        build: provenance.build.clone(),
        capture_id: provenance.capture_id.clone(),
        accounting: CandidateAccounting {
            examined: decrypt_catalog.decoded_candidates.max(decrypt_catalog.raw_sites),
            viable: 1,
            accepted: 1,
        },
        anchors: decrypt_catalog.anchors,
        validations: vec![ValidationEvidence {
            predicate: ValidationPredicate::CandidateExecutableStructure,
            sample_count: 3,
            passed_count: 3,
            detail: "one catalog-decoded XeDecrypt routine and its live keyed ABI pair have bounded decoded returns".into(),
        }],
        dependencies: Vec::new(),
    });
    let mut gnames_anchors = gnames_catalog.anchors;
    gnames_anchors.push(SemanticAnchor::NameRegistryAnchors {
        names: name_anchors.into_iter().collect(),
    });
    let gnames_record = BootstrapDiscoveryRecord::GNames(GNamesEvidence {
        outcome: DiscoveryOutcome::Unique {
            value: gnames_value(&gnames)?,
        },
        build: provenance.build.clone(),
        capture_id: provenance.capture_id.clone(),
        accounting: CandidateAccounting {
            examined: u32::try_from(gnames_candidate_count)
                .unwrap_or(u32::MAX)
                .max(gnames_catalog.decoded_candidates),
            viable: 1,
            accepted: 1,
        },
        anchors: gnames_anchors,
        validations: vec![
            ValidationEvidence {
                predicate: ValidationPredicate::BoundedCount,
                sample_count: 2,
                passed_count: 2,
                detail: "catalog-authorized root and count probes produced bounded consistent GNames geometry".into(),
            },
            ValidationEvidence {
                predicate: ValidationPredicate::NameAnchorCoverage,
                sample_count: 4,
                passed_count: 4,
                detail: "catalog-authorized root probe resolved independent retained GNames anchors".into(),
            },
        ],
        dependencies: vec![DiscoveryDependency {
            discovery: DiscoveryReference::Bootstrap(BootstrapDiscoveryId::Decrypt),
            build: provenance.build.clone(),
            capture_id: provenance.capture_id.clone(),
        }],
    });
    Ok(PreGNamesBootstrap {
        provenance,
        decrypt,
        runtime_decrypt: Some(live_decrypt),
        gnames,
        records: vec![decrypt_record, gnames_record],
    })
}

/// Discover only the facts whose evidence exists before the GNames Walk.
pub fn discover_pre_gnames_bootstrap<M: crate::memory::MemoryReader>(
    memory: &M,
    module_base: u64,
    captured_module: &crate::bootstrap::CapturedModule,
    game_version: String,
) -> anyhow::Result<PreGNamesBootstrap> {
    let decrypt = discover_xe_decrypt(memory, module_base, captured_module)?;
    let keyed_arguments =
        keyed_xe_arguments_for_discovery(memory, module_base, captured_module, &decrypt)?;
    let keyed_slot_variants = keyed_slot_variants(&decrypt);
    let live_decrypt = crate::decrypt::XeDecrypt::from_discovery(memory, module_base, &decrypt)
        .context("initialize the independently discovered XeDecrypt recipe for semantic bootstrap probes")?;
    let (gnames, gnames_anchors, gnames_candidate_count) = if let Some((gnames, anchors)) =
        verified_tsl_gnames_recipe(memory, module_base, captured_module, &live_decrypt)?
    {
        (gnames, anchors, 1)
    } else {
        let root_candidates = semantic_pointer_root_candidates(
            memory,
            module_base,
            captured_module,
            &live_decrypt,
            &keyed_arguments,
            keyed_slot_variants,
        )?;
        let root_candidates = root_candidates
            .into_iter()
            .map(|(recipe, root)| {
                let root_xe_steps = recipe.key.map_or_else(Vec::new, |key| {
                    vec![crate::engine::GNamesXeStep {
                        key,
                        secondary: recipe.secondary,
                        dereference_after: false,
                    }]
                });
                (
                    SemanticGNamesRootRecipe {
                        storage_rva: recipe.storage_rva,
                        root_xe_steps,
                        inner_storage_rva: None,
                        inner_resume_operation: None,
                    },
                    root,
                )
            })
            .collect::<Vec<_>>();
        tracing::debug!(
            root_candidates = root_candidates.len(),
            keyed_arguments = keyed_arguments.len(),
            keyed_slot_variants = keyed_slot_variants.len(),
            "Completed semantic GNames root-pointer enumeration"
        );
        let gnames_roots = probe_gnames_roots(
            memory,
            &live_decrypt,
            &root_candidates,
            &keyed_arguments,
            keyed_slot_variants,
        )?;
        tracing::debug!(
            gnames_roots = gnames_roots.len(),
            "Completed semantic GNames root/chunk anchor probing"
        );
        let gnames_layouts = probe_gnames_count_layouts(
            memory,
            &live_decrypt,
            &gnames_roots,
            &keyed_arguments,
            keyed_slot_variants,
        )?;
        tracing::debug!(
            gnames_layouts = gnames_layouts.len(),
            "Completed semantic GNames count-layout probing"
        );
        let gnames_candidate_count = gnames_layouts.len();
        let (gnames, gnames_anchors) = select_gnames_recipe(gnames_layouts)?;
        (gnames, gnames_anchors, gnames_candidate_count)
    };
    let provenance = SdkProvenance {
        build: crate::sdk_snapshot::BuildIdentity {
            game_version,
            module: captured_module.identity,
        },
        capture_id: crate::sdk_snapshot::CaptureId::for_current_invocation(),
    };
    let decrypt_raw_sites = crate::bootstrap::pattern_match_rvas(
        captured_module,
        crate::bootstrap::XE_DECRYPT_PATTERN,
    )?;
    let decrypt_record = BootstrapDiscoveryRecord::Decrypt(crate::sdk_snapshot::DecryptEvidence {
        outcome: crate::sdk_snapshot::DiscoveryOutcome::Unique {
            value: crate::sdk_snapshot::DecryptValue {
                storage_coordinate: crate::sdk_snapshot::CoordinateKind::StorageRva,
                routine_storage_rva: decrypt.routine_storage_rva,
                routine_storage_aliases: decrypt.routine_storage_aliases.clone(),
                keyed_storage_rva: decrypt.keyed_storage_rva,
                secondary_keyed_storage_rva: decrypt.secondary_keyed_storage_rva,
                keyed_storage_pair_aliases: decrypt.keyed_storage_pair_aliases.clone(),
                executable_extent: decrypt.executable_extent,
                supports_primary_keyed: true,
                supports_secondary_keyed: true,
            },
        },
        build: provenance.build.clone(),
        capture_id: provenance.capture_id.clone(),
        accounting: crate::sdk_snapshot::CandidateAccounting {
            examined: u32::try_from(decrypt_raw_sites.len()).unwrap_or(u32::MAX),
            viable: 1,
            accepted: 1,
        },
        anchors: vec![crate::sdk_snapshot::SemanticAnchor::PatternCandidate {
            pattern_id: crate::bootstrap::XE_DECRYPT_PATTERN_ID.into(),
            raw_match_count: u32::try_from(decrypt_raw_sites.len()).unwrap_or(u32::MAX),
            decoded_target_count: 1,
        }],
        validations: vec![crate::sdk_snapshot::ValidationEvidence {
            predicate: crate::sdk_snapshot::ValidationPredicate::CandidateExecutableStructure,
            sample_count: 3,
            passed_count: 3,
            detail: "one unkeyed and one adjacent keyed XeDecrypt routine pair have bounded decoded returns".into(),
        }],
        dependencies: vec![],
    });
    let gnames_record = BootstrapDiscoveryRecord::GNames(crate::sdk_snapshot::GNamesEvidence {
        outcome: crate::sdk_snapshot::DiscoveryOutcome::Unique {
            value: crate::sdk_snapshot::GNamesValue {
                registry_role: crate::sdk_snapshot::RegistryRole::GNames,
                registry_layout: crate::sdk_snapshot::NameRegistryLayout::ChunkedNameEntryArray,
                validation_scope: crate::sdk_snapshot::RegistryValidationScope::Probe,
                storage_coordinate: crate::sdk_snapshot::CoordinateKind::StorageRva,
                storage_rva: gnames.storage_rva,
                inner_storage_rva: gnames.inner_storage_rva,
                inner_resume_operation: gnames.inner_resume_operation,
                pointer_read_offset: u32::try_from(gnames.chunks_offset)
                    .context("GNames chunks offset exceeds detached schema width")?,
                chunk_size: gnames.chunk_size,
                element_count_offset: u32::try_from(gnames.element_count_offset)
                    .context("GNames element-count offset exceeds detached schema width")?,
                chunk_count_offset: u32::try_from(gnames.chunk_count_offset)
                    .context("GNames chunk-count offset exceeds detached schema width")?,
                count_width: gnames.count_width,
                counts_encrypted: gnames.counts_encrypted,
                chunks_xe_key: gnames.chunks_xe_key,
                element_count_xe_key: gnames.element_count_xe_key,
                chunk_count_xe_key: gnames.chunk_count_xe_key,
                entry_header_xe_key: gnames.entry_header_xe_key,
                root_pointer_dereferences: gnames.root_pointer_dereferences,
                root_xe_steps: gnames.root_xe_steps.clone(),
                root_steps: gnames.root_steps.clone(),
                entry_xe_keys: gnames.entry_xe_keys.clone(),
            },
        },
        build: provenance.build.clone(),
        capture_id: provenance.capture_id.clone(),
        accounting: crate::sdk_snapshot::CandidateAccounting {
            examined: gnames_candidate_count.try_into().unwrap_or(u32::MAX),
            viable: 1,
            accepted: 1,
        },
        anchors: vec![crate::sdk_snapshot::SemanticAnchor::NameRegistryAnchors {
            names: gnames_anchors.into_iter().collect(),
        }],
        validations: vec![
            crate::sdk_snapshot::ValidationEvidence {
                predicate: crate::sdk_snapshot::ValidationPredicate::BoundedCount,
                sample_count: 2,
                passed_count: 2,
                detail: "element and chunk counts agree with the recovered chunk-size recipe"
                    .into(),
            },
            crate::sdk_snapshot::ValidationEvidence {
                predicate: crate::sdk_snapshot::ValidationPredicate::NameAnchorCoverage,
                sample_count: 4,
                passed_count: 4,
                detail: "bounded root probe decoded independent GNames anchors including None"
                    .into(),
            },
        ],
        dependencies: vec![crate::sdk_snapshot::DiscoveryDependency {
            discovery: crate::sdk_snapshot::DiscoveryReference::Bootstrap(
                crate::sdk_snapshot::BootstrapDiscoveryId::Decrypt,
            ),
            build: provenance.build.clone(),
            capture_id: provenance.capture_id.clone(),
        }],
    });
    Ok(PreGNamesBootstrap {
        provenance,
        decrypt,
        runtime_decrypt: Some(live_decrypt),
        gnames,
        records: vec![decrypt_record, gnames_record],
    })
}

/// Transitional entry point retained while the runtime handoff is migrated to
/// the dependency-ordered pre-GNames stage.
#[allow(dead_code)]
pub fn discover_live_bootstrap<M: crate::memory::MemoryReader>(
    memory: &M,
    module_base: u64,
    captured_module: &crate::bootstrap::CapturedModule,
    game_version: String,
) -> anyhow::Result<DiscoveredBootstrap> {
    let pre = discover_pre_gnames_bootstrap(memory, module_base, captured_module, game_version)?;
    let (_, decrypt, gnames, _) = pre.into_parts();
    anyhow::bail!(
        "XeDecrypt and GNames were independently discovered (Xe routine storage RVA 0x{:08X}, GNames storage RVA 0x{:08X}, chunk size 0x{:X}); GObjects/UObject discovery must now run after the one complete GNames Walk, and reflection after the one complete GObjects Walk",
        decrypt.routine_storage_rva,
        gnames.storage_rva,
        gnames.chunk_size,
    )
}

#[cfg(test)]
pub fn test_discovered_bootstrap(
    engine: crate::engine::EngineDefinition,
    resolved: crate::bootstrap::ResolvedBootstrap,
    game_version: String,
    module: crate::engine::ModuleIdentity,
) -> DiscoveredBootstrap {
    let provenance = SdkProvenance {
        build: crate::sdk_snapshot::BuildIdentity {
            game_version,
            module,
        },
        capture_id: crate::sdk_snapshot::CaptureId::for_current_invocation(),
    };
    let (records, _) = crate::sdk_snapshot::test_required_discoveries(
        &provenance,
        resolved.xe_decrypt_rva,
        resolved.gnames_rva,
        resolved.gobjects_array_rva,
        1,
    );
    let decrypt = test_discovered_decrypt(&engine.xe_decrypt, resolved.xe_decrypt_rva);
    let gnames = test_discovered_gnames(engine.gnames, resolved.gnames_rva);
    let gobjects = test_discovered_gobjects(engine.gobjects, resolved.gobjects_array_rva);
    DiscoveredBootstrap::new(
        provenance,
        decrypt,
        gnames,
        gobjects,
        engine.layout,
        records,
    )
    .expect("test bootstrap evidence must satisfy the pre-consumption contract")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bootstrap::{CapturedModule, ExecutableSection};
    use crate::engine::ModuleIdentity;
    use crate::memory::FakeMemory;

    struct IdentityDecrypt;

    impl crate::decrypt::PointerDecrypt for IdentityDecrypt {
        fn decrypt_ptr(&self, value: u64) -> u64 {
            value
        }
    }

    /// Models the live GNames shape: the root fields use keyed XeDecrypt,
    /// while chunk-table and entry references are already heap pointers.
    struct PlainGNamesHeapDecrypt;

    impl crate::decrypt::PointerDecrypt for PlainGNamesHeapDecrypt {
        fn decrypt_ptr(&self, _value: u64) -> u64 {
            u64::MAX
        }

        fn decrypt_ptr_with_key(&self, _key: u64, value: u64) -> u64 {
            value
        }
    }

    struct XorKeyDecrypt;

    impl crate::decrypt::PointerDecrypt for XorKeyDecrypt {
        fn decrypt_ptr(&self, value: u64) -> u64 {
            value
        }

        fn decrypt_ptr_with_key(&self, key: u64, value: u64) -> u64 {
            value ^ key
        }

        fn decrypt_ptr_with_key_slot(&self, key: u64, value: u64, secondary: bool) -> u64 {
            if !secondary { value ^ key } else { 0 }
        }
    }

    struct KeyIgnoringDecrypt;

    impl crate::decrypt::PointerDecrypt for KeyIgnoringDecrypt {
        fn decrypt_ptr(&self, value: u64) -> u64 {
            value ^ 0x55AA
        }

        fn decrypt_ptr_with_key_slot(&self, _key: u64, value: u64, _secondary: bool) -> u64 {
            value ^ 0x55AA
        }
    }

    fn closure_test_object(
        addr: u64,
        index: i32,
        class_ptr: u64,
        outer_ptr: u64,
    ) -> crate::objects::ObjectInfo {
        crate::objects::ObjectInfo {
            addr,
            index,
            class_ptr,
            name: format!("Object{index}"),
            outer_ptr,
            field_next: 0,
        }
    }

    #[test]
    fn protected_fname_members_accept_both_adjacent_storage_orders() {
        assert!(are_adjacent_u32_members(0x10, 0x14));
        assert!(are_adjacent_u32_members(0x14, 0x10));
        assert!(!are_adjacent_u32_members(0x10, 0x18));
    }

    #[test]
    fn metaclass_closure_accepts_null_bootstrap_roots_but_not_unregistered_classes() {
        let array = 0x5000;
        let root = 0x9000;
        let child = 0xA000;
        let unregistered = 0xB000;
        let item = crate::engine::GObjectsItemLayout::raw(0x18, 0);
        let layout = probe_uobject_layout([0x30, 0x20, 0x08, 0x14, 0x10, 0x18]);
        let objects = crate::objects::GObjects::new(array, 2);
        let mut memory = FakeMemory::new();
        memory.write_u64(array, root);
        memory.write_u64(array + 0x18, child);
        memory.write_u32(root + 0x20, 0);
        memory.write_u32(child + 0x20, 1);
        memory.write_u64(root + 0x08, 0);

        assert!(has_metaclass_closure(
            &memory,
            &IdentityDecrypt,
            &objects,
            &closure_test_object(root, 0, 0, 0),
            &item,
            &layout,
        ));
        assert!(has_metaclass_closure(
            &memory,
            &IdentityDecrypt,
            &objects,
            &closure_test_object(child, 1, root, 0),
            &item,
            &layout,
        ));
        assert!(!has_metaclass_closure(
            &memory,
            &IdentityDecrypt,
            &objects,
            &closure_test_object(child, 1, unregistered, 0),
            &item,
            &layout,
        ));
    }

    #[test]
    fn outer_closure_accepts_terminal_self_links_but_rejects_longer_cycles() {
        let array = 0x5000;
        let root = 0x9000;
        let child = 0xA000;
        let item = crate::engine::GObjectsItemLayout::raw(0x18, 0);
        let layout = probe_uobject_layout([0x30, 0x20, 0x08, 0x14, 0x10, 0x18]);
        let objects = crate::objects::GObjects::new(array, 2);
        let mut memory = FakeMemory::new();
        memory.write_u64(array, root);
        memory.write_u64(array + 0x18, child);
        memory.write_u32(root + 0x20, 0);
        memory.write_u32(child + 0x20, 1);
        memory.write_u64(root + 0x18, root);

        assert!(has_acyclic_outer_chain(
            &memory,
            &IdentityDecrypt,
            &objects,
            &closure_test_object(root, 0, 0, root),
            &item,
            &layout,
        ));
        assert!(has_acyclic_outer_chain(
            &memory,
            &IdentityDecrypt,
            &objects,
            &closure_test_object(child, 1, 0, root),
            &item,
            &layout,
        ));

        memory.write_u64(root + 0x18, child);
        memory.write_u64(child + 0x18, root);
        assert!(!has_acyclic_outer_chain(
            &memory,
            &IdentityDecrypt,
            &objects,
            &closure_test_object(child, 1, 0, root),
            &item,
            &layout,
        ));
    }

    #[test]
    fn gnames_key_aliases_collapse_only_when_runtime_behavior_agrees() {
        let keys =
            canonical_gnames_xe_keys(&KeyIgnoringDecrypt, &BTreeSet::from([3, 7]), &[false, true]);

        assert_eq!(
            keys,
            vec![crate::engine::GNamesXeKey {
                key: 3,
                secondary: false,
            }]
        );
    }

    #[test]
    fn gnames_count_transforms_collapse_runtime_aliases() {
        let transforms = canonical_gnames_count_transforms(
            &KeyIgnoringDecrypt,
            &BTreeSet::from([3, 7]),
            &[false, true],
        );

        assert_eq!(
            transforms,
            vec![CountTransform::Plain, CountTransform::XeDefault]
        );
    }

    #[test]
    fn gnames_pointer_transforms_collapse_default_and_keyed_runtime_aliases() {
        let transforms = canonical_gnames_pointer_keys(
            &KeyIgnoringDecrypt,
            &BTreeSet::from([3, 7]),
            &[false, true],
        );

        assert_eq!(transforms, vec![None]);
    }

    #[test]
    fn unique_xedecrypt_candidate_requires_one_plain_and_one_keyed_pair() {
        let discovery = select_xe_decrypt_recipe(
            0x100,
            |rva| {
                Ok(if rva == 0x100 {
                    0x0000_0001_0000
                } else {
                    0x0000_0002_0000
                })
            },
            |address| {
                Ok(if address == 0x0000_0001_0000 {
                    vec![0x48, 0x8D, 0x05, 1, 2, 3, 4, 0xC3, 0, 0]
                } else {
                    vec![0x48, 0x8D, 0x05, 1, 2, 3, 4, 0x48, 0x8B, 0xCA]
                })
            },
            [0x300, 0x308],
            64,
        )
        .unwrap();

        assert_eq!(discovery.routine_storage_rva, 0x100);
        assert_eq!(discovery.keyed_storage_rva, 0x300);
        assert_eq!(discovery.secondary_keyed_storage_rva, 0x308);
    }

    #[test]
    fn xedecrypt_candidate_deduplicates_equivalent_keyed_storage_pairs() {
        let discovery = select_xe_decrypt_recipe(
            0x100,
            |_| Ok(0x0000_0001_0000),
            |_| Ok(vec![0x48, 0x8D, 0x05, 1, 2, 3, 4, 0x48, 0x8B, 0xCA]),
            [0x300, 0x308, 0x400, 0x408],
            64,
        )
        .unwrap();

        assert_eq!(discovery.keyed_storage_rva, 0x300);
        assert_eq!(discovery.secondary_keyed_storage_rva, 0x308);
        assert_eq!(
            discovery.keyed_storage_pair_aliases,
            vec![[0x300, 0x308], [0x400, 0x408]]
        );
    }

    #[test]
    fn xedecrypt_candidate_never_selects_multiple_distinct_keyed_pairs() {
        let error = select_xe_decrypt_recipe(
            0x100,
            |rva| {
                Ok(match rva {
                    0x100 => 0x0000_0001_0000,
                    0x300 => 0x0000_0002_0000,
                    0x308 => 0x0000_0002_1000,
                    0x400 => 0x0000_0003_0000,
                    0x408 => 0x0000_0003_1000,
                    _ => unreachable!("bounded keyed-pair fixture"),
                })
            },
            |address| {
                Ok(if address == 0x0000_0001_0000 {
                    vec![0x48, 0x8D, 0x05, 1, 2, 3, 4, 0x90, 0x90, 0x90]
                } else {
                    vec![0x48, 0x8D, 0x05, 1, 2, 3, 4, 0x48, 0x8B, 0xCA]
                })
            },
            [0x300, 0x308, 0x400, 0x408],
            64,
        )
        .unwrap_err();

        assert!(
            error
                .to_string()
                .contains("distinct keyed routine identities")
        );
    }

    #[test]
    fn keyed_default_routine_supplies_both_slots_when_no_pair_is_exposed() {
        let discovery = select_xe_decrypt_recipe(
            0x100,
            |_| Ok(0x0000_0001_0000),
            |_| Ok(vec![0x48, 0x8D, 0x05, 1, 2, 3, 4, 0x48, 0x8B, 0xCA]),
            [],
            64,
        )
        .unwrap();

        assert_eq!(discovery.keyed_storage_rva, 0x100);
        assert_eq!(discovery.secondary_keyed_storage_rva, 0x100);
    }

    #[test]
    fn decoded_keyed_call_data_flow_ignores_unreadable_unrelated_storage() {
        let module_base = 0x1_0000_0000;
        let code_rva = 0x1000u32;
        let valid_code_rva = 0x1100u32;
        let storage_rva = 0x2000u32;
        let unreadable_storage_rva = 0x2800u32;
        let key = 0x483E_C435u32;
        let mut unrelated = vec![0xB9];
        unrelated.extend_from_slice(&0x1234_5678u32.to_le_bytes());
        unrelated.extend_from_slice(&[0x48, 0x8B, 0x05]);
        let unrelated_next_rva = code_rva + unrelated.len() as u32 + 4;
        let unrelated_displacement =
            i64::from(unreadable_storage_rva) - i64::from(unrelated_next_rva);
        unrelated.extend_from_slice(&(unrelated_displacement as i32).to_le_bytes());
        unrelated.extend_from_slice(&[0xFF, 0xD0]);
        let mut bytes = vec![0xB9];
        bytes.extend_from_slice(&key.to_le_bytes());
        bytes.extend_from_slice(&[0x48, 0x8B, 0x05]);
        let next_instruction_rva = valid_code_rva + bytes.len() as u32 + 4;
        let displacement = i64::from(storage_rva) - i64::from(next_instruction_rva);
        bytes.extend_from_slice(&(displacement as i32).to_le_bytes());
        bytes.extend_from_slice(&[0xFF, 0xD0]);
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x3000,
            },
            sections: vec![
                ExecutableSection {
                    name: ".unrelated".into(),
                    rva: code_rva,
                    bytes: unrelated,
                },
                ExecutableSection {
                    name: ".text".into(),
                    rva: valid_code_rva,
                    bytes,
                },
            ],
            writable_sections: vec![],
        };
        let keyed_function = 0x0000_0002_0000;
        let mut memory = FakeMemory::new();
        memory.write_u64(module_base + u64::from(storage_rva), keyed_function);

        let keys = keyed_xe_arguments_from_code(
            &memory,
            module_base,
            &module,
            &BTreeSet::from([keyed_function]),
        )
        .unwrap();

        assert_eq!(keys, BTreeSet::from([key]));
    }

    #[test]
    fn word_decoder_programs_come_from_decoded_instruction_semantics() {
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x2000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0x1000,
                bytes: vec![
                    0x35, 1, 0, 0, 0, // xor eax, 1
                    0xC1, 0xC8, 2, // ror eax, 2
                    0xC1, 0xE0, 3, // shl eax, 3
                    0x25, 4, 0, 0, 0, // and eax, 4
                    0xC1, 0xE8, 5, // shr eax, 5
                    0x25, 6, 0, 0, 0, // and eax, 6
                    0x35, 7, 0, 0, 0, // xor eax, 7
                ],
            }],
            writable_sections: vec![],
        };
        let programs = decoded_word_programs(&module);

        assert!(programs.iter().any(|program| {
            *program
                == crate::engine::BitMix32 {
                    xor_key: 1,
                    rotate_right: 2,
                    shift_left: 3,
                    left_mask: 4,
                    shift_right: 5,
                    right_mask: 6,
                    final_xor: 7,
                }
        }));
    }

    #[test]
    fn current_split_register_word_programs_are_recovered_from_data_flow() {
        let bytes = vec![
            // Current InternalIndex consumer after `mov edx,[r9+20]`.
            0x81, 0xF2, 0xF3, 0x91, 0xB0, 0x1F, 0x8B, 0xC2, 0x8B, 0xDA, 0xC1, 0xE8, 0x04, 0x25,
            0x00, 0x00, 0xFF, 0x0F, 0xC1, 0xE2, 0x1C, 0x0B, 0xC2, 0xC1, 0xCB, 0x14, 0x35, 0x72,
            0x68, 0xAC, 0x70, 0x33, 0xD8, // Current paired FName number/index consumer.
            0x8B, 0x41, 0x28, 0x35, 0x9B, 0xC3, 0xDD, 0x88, 0x8B, 0xD0, 0xC1, 0xCA, 0x08, 0xC1,
            0xE0, 0x08, 0x41, 0xB8, 0x00, 0x00, 0xFF, 0xFF, 0x41, 0x23, 0xC0, 0x33, 0xD0, 0x81,
            0xF2, 0xCE, 0x59, 0x80, 0x2D, 0x8B, 0x49, 0x24, 0x81, 0xF1, 0x50, 0xD7, 0xA6, 0xF1,
            0x8B, 0xC1, 0xC1, 0xC8, 0x0C, 0xC1, 0xE1, 0x04, 0x41, 0x23, 0xC8, 0x33, 0xC1, 0x35,
            0x3D, 0x5E, 0x92, 0x48,
            // New-build InternalIndex: mov ebx,eax; xor ebx,key;
            // shl eax,6; ror ebx,10; and eax,mask; xor ebx,eax;
            // xor ebx,final.
            0x8B, 0xD8, 0x81, 0xF3, 0xF0, 0x6E, 0x2E, 0x9E, 0xC1, 0xE0, 0x06, 0xC1, 0xCB, 0x0A,
            0x25, 0x00, 0x00, 0xFF, 0xFF, 0x33, 0xD8, 0x81, 0xF3, 0x94, 0x55, 0x1D, 0xEF,
        ];
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x2000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0x1000,
                bytes,
            }],
            writable_sections: vec![],
        };

        let programs = decoded_word_programs(&module);

        assert!(programs.contains(&crate::engine::BitMix32 {
            xor_key: 0x1FB0_91F3,
            rotate_right: 20,
            shift_left: 28,
            left_mask: u32::MAX,
            shift_right: 4,
            right_mask: 0x0FFF_0000,
            final_xor: 0x70AC_6872,
        }));
        assert!(programs.contains(&crate::engine::BitMix32 {
            xor_key: 0xF1A6_D750,
            rotate_right: 12,
            shift_left: 4,
            left_mask: 0xFFFF_0000,
            shift_right: 0,
            right_mask: 0,
            final_xor: 0x4892_5E3D,
        }));
        assert!(programs.contains(&crate::engine::BitMix32 {
            xor_key: 0x88DD_C39B,
            rotate_right: 8,
            shift_left: 8,
            left_mask: 0xFFFF_0000,
            shift_right: 0,
            right_mask: 0,
            final_xor: 0x2D80_59CE,
        }));
        assert!(programs.contains(&crate::engine::BitMix32 {
            xor_key: 0x9E2E_6EF0,
            rotate_right: 10,
            shift_left: 6,
            left_mask: 0xFFFF_0000,
            shift_right: 0,
            right_mask: 0,
            final_xor: 0x6486_5594,
        }));
        assert_eq!(
            programs
                .iter()
                .find(|program| {
                    program.xor_key == 0x9E2E_6EF0
                        && program.rotate_right == 10
                        && program.shift_left == 6
                })
                .unwrap()
                .decrypt(0xD778_3E34),
            0
        );
    }

    #[test]
    fn current_split_register_pointer_programs_are_recovered_from_data_flow() {
        let mut bytes = vec![0x48, 0xB9];
        bytes.extend_from_slice(&0x1E58_8523_A1A6_D74Bu64.to_le_bytes());
        bytes.extend_from_slice(&[0x48, 0x8B, 0x47, 0x18, 0x48, 0x33, 0xC1]);
        bytes.extend_from_slice(&[0x4C, 0x8B, 0x47, 0x10, 0x48, 0xB9]);
        bytes.extend_from_slice(&0x985B_286A_5D8E_9386u64.to_le_bytes());
        bytes.extend_from_slice(&[
            0x4C, 0x33, 0xC1, 0x48, 0x8B, 0xD0, 0x48, 0xC1, 0xEA, 0x3F, 0x48, 0x03, 0xC0, 0x48,
            0x0B, 0xD0, 0x4C, 0x8B, 0xD2, 0x49, 0xC1, 0xE2, 0x20, 0x48, 0xB8,
        ]);
        bytes.extend_from_slice(&0xFF4B_14C5_8EAF_5E37u64.to_le_bytes());
        bytes.extend_from_slice(&[
            0x4C, 0x33, 0xD0, 0x4C, 0x33, 0xD2, 0x49, 0x8B, 0xC8, 0x48, 0xC1, 0xC9, 0x2A, 0x49,
            0x8B, 0xC0, 0x48, 0xC1, 0xE8, 0x0A, 0x48, 0xBA,
        ]);
        bytes.extend_from_slice(&0x003F_FFFF_0000_0000u64.to_le_bytes());
        bytes.extend_from_slice(&[
            0x48, 0x23, 0xC2, 0x49, 0xC1, 0xE0, 0x36, 0x49, 0x0B, 0xC0, 0x48, 0xBA,
        ]);
        bytes.extend_from_slice(&0xA755_E96F_08EB_E572u64.to_le_bytes());
        bytes.extend_from_slice(&[0x48, 0x33, 0xC2, 0x48, 0x33, 0xC8]);
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x2000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0x1000,
                bytes,
            }],
            writable_sections: vec![],
        };

        let programs = decoded_pointer_programs(&module);

        assert!(programs.contains(&crate::engine::BitMix64 {
            xor_key: 0x985B_286A_5D8E_9386,
            rotate_right: 42,
            shift_left: 54,
            left_mask: u64::MAX,
            shift_right: 10,
            right_mask: 0x003F_FFFF_0000_0000,
            final_xor: 0xA755_E96F_08EB_E572,
        }));
        assert!(programs.contains(&crate::engine::BitMix64 {
            xor_key: 0x1E58_8523_A1A6_D74B,
            rotate_right: 63,
            shift_left: 33,
            left_mask: u64::MAX,
            shift_right: 31,
            right_mask: 0x0000_0001_0000_0000,
            final_xor: 0xFF4B_14C5_8EAF_5E37,
        }));
    }

    #[test]
    fn refreshed_protected_header_programs_survive_interleaved_scheduling() {
        let bytes = include_str!(
            "../tests/fixtures/pinned_sdk/current_uobject_protected_header_6A705790.hex"
        )
        .split_ascii_whitespace()
        .map(|byte| u8::from_str_radix(byte, 16).expect("protected-header fixture byte"))
        .collect::<Vec<_>>();
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 0x6A70_5790,
                image_size: 0x19C6_6000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0x0459_98CC,
                bytes,
            }],
            writable_sections: vec![],
        };

        let words = decoded_word_programs(&module);
        let pointers = decoded_pointer_programs(&module);

        assert!(
            words.contains(&crate::engine::BitMix32 {
                xor_key: 0xBBEE_ADB7,
                rotate_right: 25,
                shift_left: 23,
                left_mask: u32::MAX,
                shift_right: 9,
                right_mask: 0x007F_0000,
                final_xor: 0x1EFE_8AB3,
            }),
            "decoded word programs: {words:#X?}"
        );
        assert!(
            words.contains(&crate::engine::BitMix32 {
                xor_key: 0x5787_E63E,
                rotate_right: 7,
                shift_left: 9,
                left_mask: 0xFFFF_0000,
                shift_right: 0,
                right_mask: 0,
                final_xor: 0x9D1D_3327,
            }),
            "decoded word programs: {words:#X?}"
        );
        assert!(
            pointers.contains(&crate::engine::BitMix64 {
                xor_key: 0x1694_5895_4BEE_ADB4,
                rotate_right: 21,
                shift_left: 11,
                left_mask: 0xFFFF_FFFF_0000_0000,
                shift_right: 0,
                right_mask: 0,
                final_xor: 0xDAA3_85CC_444D_8AA6,
            }),
            "decoded pointer programs: {pointers:#X?}"
        );
        assert!(
            pointers.contains(&crate::engine::BitMix64 {
                xor_key: 0x82C4_A971_C370_8F68,
                rotate_right: 63,
                shift_left: 33,
                left_mask: u64::MAX,
                shift_right: 31,
                right_mask: 0x0000_0001_0000_0000,
                final_xor: 0x9FFF_DF13_55D8_8A79,
            }),
            "decoded pointer programs: {pointers:#X?}"
        );
    }

    #[test]
    fn current_protected_header_programs_survive_overlapped_word_and_class_scheduling() {
        let bytes = include_str!(
            "../tests/fixtures/pinned_sdk/current_uobject_protected_header_6A79AC3D.hex"
        )
        .split_ascii_whitespace()
        .map(|byte| u8::from_str_radix(byte, 16).expect("protected-header fixture byte"))
        .collect::<Vec<_>>();
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 0x6A79_AC3D,
                image_size: 0x1A3C_B000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0x0EBA_D015,
                bytes,
            }],
            writable_sections: vec![],
        };

        let words = decoded_word_programs(&module);
        let pointers = decoded_pointer_programs(&module);

        for expected in [
            crate::engine::BitMix32 {
                xor_key: 0x153C_DB43,
                rotate_right: 31,
                shift_left: 17,
                left_mask: u32::MAX,
                shift_right: 15,
                right_mask: 0x0001_0000,
                final_xor: 0x7F64_D3DE,
            },
            crate::engine::BitMix32 {
                xor_key: 0x68DE_B8FE,
                rotate_right: 28,
                shift_left: 20,
                left_mask: u32::MAX,
                shift_right: 12,
                right_mask: 0x000F_0000,
                final_xor: 0x65D1_5EBB,
            },
            crate::engine::BitMix32 {
                xor_key: 0xFA25_85EB,
                rotate_right: 25,
                shift_left: 23,
                left_mask: u32::MAX,
                shift_right: 9,
                right_mask: 0x007F_0000,
                final_xor: 0x647F_D53F,
            },
        ] {
            assert!(
                words.contains(&expected),
                "missing {expected:#X?}; decoded word programs: {words:#X?}"
            );
        }
        for expected in [
            crate::engine::BitMix64 {
                xor_key: 0x36DC_742F_DB8D_8581,
                rotate_right: 13,
                shift_left: 19,
                left_mask: 0xFFFF_FFFF_0000_0000,
                shift_right: 0,
                right_mask: 0,
                final_xor: 0x79CD_6E99_67F6_76A3,
            },
            crate::engine::BitMix64 {
                xor_key: 0x5C4B_C178_995A_15F1,
                rotate_right: 39,
                shift_left: 57,
                left_mask: u64::MAX,
                shift_right: 7,
                right_mask: 0x01FF_FFFF_0000_0000,
                final_xor: 0x8699_AB2C_98A6_0491,
            },
        ] {
            assert!(
                pointers.contains(&expected),
                "missing {expected:#X?}; decoded pointer programs: {pointers:#X?}"
            );
        }
        let sources = pointer_program_source_offsets(&module, &pointers);
        let owner = crate::engine::BitMix64 {
            xor_key: 0x36DC_742F_DB8D_8581,
            rotate_right: 13,
            shift_left: 19,
            left_mask: 0xFFFF_FFFF_0000_0000,
            shift_right: 0,
            right_mask: 0,
            final_xor: 0x79CD_6E99_67F6_76A3,
        };
        let class = crate::engine::BitMix64 {
            xor_key: 0x5C4B_C178_995A_15F1,
            rotate_right: 39,
            shift_left: 57,
            left_mask: u64::MAX,
            shift_right: 7,
            right_mask: 0x01FF_FFFF_0000_0000,
            final_xor: 0x8699_AB2C_98A6_0491,
        };
        assert_eq!(sources.get(&owner), Some(&BTreeSet::from([0x08])));
        assert_eq!(sources.get(&class), Some(&BTreeSet::from([0x18])));
        assert!(pointer_program_applies_to_offset(
            &sources,
            Some(owner),
            0x08
        ));
        assert!(!pointer_program_applies_to_offset(
            &sources,
            Some(owner),
            0x18
        ));
        assert_eq!(
            owner_comparison_pointer_programs(&module, &pointers),
            BTreeSet::from([owner])
        );
    }

    #[test]
    fn current_masked_left_pointer_program_is_recovered_from_data_flow() {
        let mut bytes = vec![0x48, 0x8B, 0x4F, 0x20, 0x48, 0xBA];
        bytes.extend_from_slice(&0x40E4_BAC5_87B7_10D9u64.to_le_bytes());
        bytes.extend_from_slice(&[0x48, 0x33, 0xCA, 0x49, 0xB8]);
        bytes.extend_from_slice(&0xE6BB_2E51_2777_3FACu64.to_le_bytes());
        bytes.extend_from_slice(&[
            0x48, 0x8B, 0xD1, // mov rdx, rcx
            0x48, 0x81, 0xE1, 0x00, 0x00, 0xF0, 0xFF, // and rcx, -0x100000
            0x48, 0xC1, 0xE1, 0x0C, // shl rcx, 12
            0x49, 0x33, 0xC8, // xor rcx, r8
            0x48, 0xC1, 0xCA, 0x14, // ror rdx, 20
            0x48, 0x33, 0xD1, // xor rdx, rcx
        ]);
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x2000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0x1000,
                bytes,
            }],
            writable_sections: vec![],
        };

        let programs = decoded_pointer_programs(&module);

        assert!(
            programs.contains(&crate::engine::BitMix64 {
                xor_key: 0x40E4_BAC5_87B7_10D9,
                rotate_right: 20,
                shift_left: 12,
                left_mask: 0xFFFF_FFFF_0000_0000,
                shift_right: 0,
                right_mask: 0,
                final_xor: 0xE6BB_2E51_2777_3FAC,
            }),
            "decoded programs: {programs:#X?}"
        );
    }

    #[test]
    fn current_hoisted_outer_pointer_program_is_recovered_from_data_flow() {
        let mut bytes = vec![0x49, 0xBE];
        bytes.extend_from_slice(&0xF552_128C_ACBB_5E02u64.to_le_bytes());
        bytes.extend_from_slice(&[0x49, 0xB9]);
        bytes.extend_from_slice(&0x0000_0003_0000_0000u64.to_le_bytes());
        bytes.extend_from_slice(&[0x49, 0xBA]);
        bytes.extend_from_slice(&0xC324_0D98_615A_E6DEu64.to_le_bytes());
        bytes.extend_from_slice(&[
            0x48, 0x8B, 0x53, 0x10, // mov rdx,[rbx+10]
            0x49, 0x33, 0xD6, // xor rdx,r14
            0x48, 0x8B, 0xCA, // mov rcx,rdx
            0x48, 0xC1, 0xC9, 0x3E, // ror rcx,62
            0x48, 0x8B, 0xC2, // mov rax,rdx
            0x48, 0xC1, 0xE8, 0x1E, // shr rax,30
            0x49, 0x23, 0xC1, // and rax,r9
            0x48, 0xC1, 0xE2, 0x22, // shl rdx,34
            0x48, 0x0B, 0xC2, // or rax,rdx
            0x48, 0x33, 0xC8, // xor rcx,rax
            0x49, 0x33, 0xCA, // xor rcx,r10
        ]);
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x2000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0x1000,
                bytes,
            }],
            writable_sections: vec![],
        };
        let expected = crate::engine::BitMix64 {
            xor_key: 0xF552_128C_ACBB_5E02,
            rotate_right: 62,
            shift_left: 34,
            left_mask: u64::MAX,
            shift_right: 30,
            right_mask: 0x0000_0003_0000_0000,
            final_xor: 0xC324_0D98_615A_E6DE,
        };

        let programs = decoded_pointer_programs(&module);

        assert!(
            programs.contains(&expected),
            "decoded programs: {programs:#X?}"
        );
        assert_eq!(
            expected.decrypt(0x797F_A8C9_905F_E7B5),
            0x0000_0252_92C8_0000
        );
    }

    #[test]
    fn decoder_programs_do_not_cross_word_and_pointer_register_widths() {
        let mut bytes = vec![
            0x35, 0x11, 0, 0, 0, // xor eax, 0x11
            0xC1, 0xC8, 2, // ror eax, 2
            0xC1, 0xE0, 1, // shl eax, 1
            0x25, 0, 0, 0, 0, // and eax, 0
            0xC1, 0xE8, 1, // shr eax, 1
            0x25, 0, 0, 0, 0, // and eax, 0
            0x35, 0, 0, 0, 0, // xor eax, 0
        ];
        bytes.extend([
            0x48, 0x35, 0, 0, 0, 0, // xor rax, 0
            0x48, 0xC1, 0xC8, 1, // ror rax, 1
            0x48, 0xC1, 0xE0, 1, // shl rax, 1
            0x48, 0x25, 0, 0, 0, 0, // and rax, 0
            0x48, 0xC1, 0xE8, 1, // shr rax, 1
            0x48, 0x25, 0, 0, 0, 0, // and rax, 0
            0x48, 0x35, 0, 0, 0, 0, // xor rax, 0
        ]);
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x2000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0x1000,
                bytes,
            }],
            writable_sections: vec![],
        };

        let words = decoded_word_programs(&module);
        let pointers = decoded_pointer_programs(&module);
        assert!(
            words
                .iter()
                .any(|program| program.xor_key == 0x11 && program.rotate_right == 2)
        );
        assert!(
            !words
                .iter()
                .any(|program| program.xor_key == 0 && program.rotate_right == 1)
        );
        assert!(
            pointers
                .iter()
                .any(|program| program.xor_key == 0 && program.rotate_right == 1)
        );
        assert!(
            !pointers
                .iter()
                .any(|program| program.xor_key == 0x11 && program.rotate_right == 2)
        );
    }

    #[test]
    fn pointer_decoder_programs_follow_loaded_constants_not_a_signature() {
        let mut bytes = Vec::new();
        for (constant, opcode) in [
            (1u64, [0x48, 0x33, 0xC1]),
            (4, [0x48, 0x23, 0xC1]),
            (6, [0x48, 0x23, 0xC1]),
            (7, [0x48, 0x33, 0xC1]),
        ] {
            bytes.extend_from_slice(&[0x48, 0xB9]); // mov rcx, imm64
            bytes.extend_from_slice(&constant.to_le_bytes());
            bytes.extend_from_slice(&opcode);
            match constant {
                1 => bytes.extend_from_slice(&[0x48, 0xC1, 0xC8, 2]), // ror rax, 2
                4 => bytes.extend_from_slice(&[0x48, 0xC1, 0xE0, 3]), // shl rax, 3
                6 => bytes.extend_from_slice(&[0x48, 0xC1, 0xE8, 5]), // shr rax, 5
                _ => {}
            }
        }
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x2000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0x1000,
                bytes,
            }],
            writable_sections: vec![],
        };
        let programs = decoded_pointer_programs(&module);

        assert!(programs.iter().any(|program| {
            *program
                == crate::engine::BitMix64 {
                    xor_key: 1,
                    rotate_right: 2,
                    shift_left: 3,
                    left_mask: 4,
                    shift_right: 5,
                    right_mask: 6,
                    final_xor: 7,
                }
        }));
    }

    #[test]
    fn semantic_root_enumeration_uses_decoded_writable_references_not_an_aob() {
        let module_base = 0x1_0000_0000;
        let code_rva = 0x1000u32;
        let storage_rva = 0x2000u32;
        let mut code = vec![0x48, 0x8B, 0x05];
        let displacement = i64::from(storage_rva) - i64::from(code_rva + 7);
        code.extend_from_slice(&(displacement as i32).to_le_bytes());
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x3000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: code_rva,
                bytes: code,
            }],
            writable_sections: vec![crate::bootstrap::WritableSection {
                name: ".data".into(),
                rva: storage_rva,
                bytes: vec![0; 8],
            }],
        };
        let mut memory = FakeMemory::new();
        memory.write_u64(module_base + u64::from(storage_rva), 0x0000_0002_0000);

        let candidates = semantic_pointer_root_candidates(
            &memory,
            module_base,
            &module,
            &IdentityDecrypt,
            &BTreeSet::new(),
            &[false, true],
        )
        .unwrap();

        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].0.storage_rva, storage_rva);
        assert_eq!(candidates[0].1, 0x0000_0002_0000);
    }

    #[test]
    fn catalog_gnames_root_recipe_executes_ordered_keyed_dereferences() {
        let module_base = 0x1_0000_0000;
        let storage_rva = 0x2000;
        let routine_alias_rva = 0x2100;
        let keyed_storage_rva = 0x2200;
        let secondary_keyed_storage_rva = 0x2208;
        let first = 0x0000_0002_0000;
        let second = module_base + 0x3000;
        let root = 0x0000_0004_0000;
        let keys = [0x1234, 0x5678, 0x9ABC];
        let primary_routine = 0x0000_0005_0000;
        let mut memory = FakeMemory::new();
        memory.write_u64(module_base + storage_rva, first ^ keys[0]);
        memory.write_u64(first, second ^ keys[1]);
        memory.write_u64(second, root ^ keys[2]);
        memory.write_u64(module_base + routine_alias_rva, primary_routine);
        memory.write_u64(module_base + keyed_storage_rva, primary_routine);
        memory.write_u64(module_base + secondary_keyed_storage_rva, 0x0000_0006_0000);
        let decrypt = DiscoveredDecrypt {
            routine_storage_rva: 0x2300,
            routine_storage_aliases: vec![0x2300],
            keyed_storage_rva: keyed_storage_rva as u32,
            secondary_keyed_storage_rva: secondary_keyed_storage_rva as u32,
            keyed_storage_pair_aliases: vec![[
                keyed_storage_rva as u32,
                secondary_keyed_storage_rva as u32,
            ]],
            executable_extent: 0x40,
        };
        let recipe = crate::pattern_catalog::DecodedGNamesRootRecipe {
            storage_rva: storage_rva as u32,
            steps: keys
                .into_iter()
                .enumerate()
                .map(|(index, key)| crate::pattern_catalog::DecodedGNamesXeStep {
                    key: key as u32,
                    routine_storage_rva: routine_alias_rva as u32,
                    dereference_after: index < 2,
                })
                .collect(),
        };

        let candidates = semantic_gnames_root_candidates_from_catalog(
            &memory,
            module_base,
            0x10_000,
            &[recipe],
            &decrypt,
            &XorKeyDecrypt,
        )
        .unwrap();

        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].1, root);
        assert_eq!(candidates[0].0.storage_rva, storage_rva as u32);
        assert_eq!(candidates[0].0.root_xe_steps.len(), 3);
        assert!(candidates[0].0.root_xe_steps[0].dereference_after);
        assert!(candidates[0].0.root_xe_steps[1].dereference_after);
        assert!(!candidates[0].0.root_xe_steps[2].dereference_after);
        assert!(
            candidates[0]
                .0
                .root_xe_steps
                .iter()
                .all(|step| !step.secondary)
        );
        assert_eq!(candidates[0].0.inner_storage_rva, Some(0x3000));
        assert_eq!(candidates[0].0.inner_resume_operation, Some(4));

        let relocated_outer_rva = 0x2800u32;
        memory.write_u64(
            module_base + u64::from(relocated_outer_rva),
            first ^ keys[0],
        );
        let relocated_outer = semantic_gnames_root_candidates_from_catalog(
            &memory,
            module_base,
            0x10_000,
            &[crate::pattern_catalog::DecodedGNamesRootRecipe {
                storage_rva: relocated_outer_rva,
                steps: keys
                    .into_iter()
                    .enumerate()
                    .map(|(index, key)| crate::pattern_catalog::DecodedGNamesXeStep {
                        key: key as u32,
                        routine_storage_rva: routine_alias_rva as u32,
                        dereference_after: index < 2,
                    })
                    .collect(),
            }],
            &decrypt,
            &XorKeyDecrypt,
        )
        .unwrap();
        assert_eq!(relocated_outer[0].0.storage_rva, relocated_outer_rva);
        assert_eq!(relocated_outer[0].0.inner_storage_rva, Some(0x3000));

        // Relocate only the executed inner cell. The supporting projection
        // must follow the live checkpoint instead of preserving any numeric
        // delta from the outer GNAMES storage.
        let relocated_second = module_base + 0x3800;
        memory.write_u64(first, relocated_second ^ keys[1]);
        memory.write_u64(relocated_second, root ^ keys[2]);
        let relocated = semantic_gnames_root_candidates_from_catalog(
            &memory,
            module_base,
            0x10_000,
            &[crate::pattern_catalog::DecodedGNamesRootRecipe {
                storage_rva: storage_rva as u32,
                steps: keys
                    .into_iter()
                    .enumerate()
                    .map(|(index, key)| crate::pattern_catalog::DecodedGNamesXeStep {
                        key: key as u32,
                        routine_storage_rva: routine_alias_rva as u32,
                        dereference_after: index < 2,
                    })
                    .collect(),
            }],
            &decrypt,
            &XorKeyDecrypt,
        )
        .unwrap();
        assert_eq!(relocated[0].0.inner_storage_rva, Some(0x3800));
        assert_eq!(relocated[0].0.inner_resume_operation, Some(4));
    }

    #[test]
    fn gnames_count_probe_rejects_a_sparse_chunk_table() {
        let root_pointer = 0x0000_0002_0000;
        let chunks = 0x0000_0003_0000;
        let chunk = 0x0000_0004_0000;
        let mut memory = FakeMemory::new();
        memory.write_u32(root_pointer, 256);
        memory.write_u32(root_pointer + 8, 4);
        memory.write_u64(root_pointer + 0x10, chunks);
        memory.write_u64(chunks, chunk);
        memory.write_u64(chunks + 3 * 8, chunk);
        let root = SemanticGNamesCandidate {
            root: SemanticGNamesRoot {
                root_recipe: SemanticGNamesRootRecipe {
                    storage_rva: 0x2000,
                    root_xe_steps: Vec::new(),
                    inner_storage_rva: None,
                    inner_resume_operation: None,
                },
                chunks_offset: 0x10,
                chunks_key: Some(crate::engine::GNamesXeKey {
                    key: 0x483E_C41B,
                    secondary: false,
                }),
                entry_header_key: None,
            },
            root_pointer,
            anchors: BTreeSet::from(["None".into(), "Class".into(), "Object".into()]),
        };

        let layouts = probe_gnames_count_layouts(
            &memory,
            &PlainGNamesHeapDecrypt,
            &[root],
            &BTreeSet::new(),
            &[],
        )
        .unwrap();

        assert!(layouts.is_empty());
    }

    #[test]
    fn gnames_probe_accepts_a_coherent_none_anchored_chunk_table() {
        let root = 0x0000_0002_0000;
        let chunks = 0x0000_0003_0000;
        let chunk = 0x0000_0004_0000;
        let mut memory = FakeMemory::new();
        memory.write_u32(root, 256);
        memory.write_u32(root + 8, 4);
        memory.write_u64(root + 0x10, chunks);
        for index in 0..4 {
            memory.write_u64(chunks + index * 8, chunk);
        }
        memory.write_u64(chunks + 4 * 8, 0);
        let mut object_entry = 0;
        for (index, name) in ["None", "ByteProperty", "Class", "Object"]
            .into_iter()
            .enumerate()
        {
            let entry = 0x0000_0005_0000 + index as u64 * 0x100;
            object_entry = entry;
            memory.write_u64(chunk + index as u64 * 8, entry);
            let mut payload = vec![0; 16];
            payload.extend_from_slice(name.as_bytes());
            payload.push(0);
            payload.resize(112, 0);
            memory.write(entry, &payload);
        }
        for index in 4..64 {
            memory.write_u64(chunk + index * 8, object_entry);
        }
        memory.write_u64(chunk + 64 * 8, 0);

        let candidates = probe_gnames_roots(
            &memory,
            &PlainGNamesHeapDecrypt,
            &[(
                SemanticGNamesRootRecipe {
                    storage_rva: 0x2000,
                    root_xe_steps: Vec::new(),
                    inner_storage_rva: None,
                    inner_resume_operation: None,
                },
                root,
            )],
            &BTreeSet::from([0x483E_C41Bu32]),
            &[false],
        )
        .unwrap();

        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].root.chunks_offset, 0x10);
        assert!(candidates[0].anchors.contains("None"));

        let mut layouts = probe_gnames_count_layouts(
            &memory,
            &PlainGNamesHeapDecrypt,
            &candidates,
            &BTreeSet::from([0x483E_C41Bu32]),
            &[false],
        )
        .unwrap();
        assert!(layouts.iter().any(|layout| {
            layout.chunk_size == 64
                && layout.element_count_offset == 0
                && layout.chunk_count_offset == 8
                && layout.count_width == 4
        }));
        layouts.retain(|layout| {
            layout.element_count_transform == CountTransform::Plain
                && layout.chunk_count_transform == CountTransform::Plain
                && layout.element_count_offset == 0
                && layout.chunk_count_offset == 8
                && layout.count_width == 4
        });
        let (recipe, anchors) = select_gnames_recipe(layouts).unwrap();
        assert_eq!(recipe.storage_rva, 0x2000);
        assert_eq!(recipe.chunk_size, 64);
        assert!(!recipe.counts_encrypted);
        assert!(anchors.contains("None"));
    }

    #[test]
    fn gnames_recipe_refuses_multiple_complete_semantic_layouts() {
        let root = SemanticGNamesCandidate {
            root: SemanticGNamesRoot {
                root_recipe: SemanticGNamesRootRecipe {
                    storage_rva: 0x2000,
                    root_xe_steps: Vec::new(),
                    inner_storage_rva: None,
                    inner_resume_operation: None,
                },
                chunks_offset: 0x10,
                chunks_key: None,
                entry_header_key: None,
            },
            root_pointer: 0x0000_0002_0000,
            anchors: BTreeSet::from([
                "None".into(),
                "Class".into(),
                "Object".into(),
                "Package".into(),
            ]),
        };
        let layout = SemanticGNamesLayout {
            root,
            chunk_size: 64,
            element_count_offset: 0,
            chunk_count_offset: 8,
            count_width: 4,
            element_count_transform: CountTransform::Plain,
            chunk_count_transform: CountTransform::Plain,
        };
        let mut other = layout.clone();
        other.chunk_size = 128;

        let error = select_gnames_recipe(vec![layout, other]).unwrap_err();

        assert!(error.to_string().contains("exactly one"));
    }

    #[test]
    fn gnames_recipe_uses_the_narrow_count_width_when_a_wider_read_only_adds_padding() {
        let root = SemanticGNamesCandidate {
            root: SemanticGNamesRoot {
                root_recipe: SemanticGNamesRootRecipe {
                    storage_rva: 0x2000,
                    root_xe_steps: Vec::new(),
                    inner_storage_rva: None,
                    inner_resume_operation: None,
                },
                chunks_offset: 0x10,
                chunks_key: None,
                entry_header_key: None,
            },
            root_pointer: 0x0000_0002_0000,
            anchors: BTreeSet::from([
                "None".into(),
                "Class".into(),
                "Object".into(),
                "Package".into(),
            ]),
        };
        let narrow = SemanticGNamesLayout {
            root,
            chunk_size: 64,
            element_count_offset: 0,
            chunk_count_offset: 8,
            count_width: 4,
            element_count_transform: CountTransform::XeDefault,
            chunk_count_transform: CountTransform::XeDefault,
        };
        let mut wide = narrow.clone();
        wide.count_width = 8;

        let (recipe, _) = select_gnames_recipe(vec![narrow, wide])
            .expect("behaviorally identical count-width aliases must not remain ambiguous");

        assert_eq!(recipe.count_width, 4);
    }

    #[test]
    fn gobjects_aob_root_requires_a_nearby_count_and_keyed_live_array() {
        let module_base = 0x1_0000_0000;
        let array_rva = 0x2000u32;
        let count_rva = 0x1ff0u32;
        let array = 0x0000_0003_0000;
        let key = 0x1234u32;
        let mut memory = FakeMemory::new();
        memory.write_u64(module_base + u64::from(array_rva), array ^ u64::from(key));
        memory.write_u32(module_base + u64::from(count_rva), 3);
        memory.write(array, &[0; 8]);

        let catalog = crate::bootstrap::DecodedCandidateCatalog {
            pattern_family_id: crate::bootstrap::GOBJECTS_PATTERN_ID.into(),
            raw_site_count: 1,
            decoded_candidate_count: 1,
            raw_site_rvas: vec![0x1000],
            candidates: vec![crate::bootstrap::DecodedPatternCandidate {
                instruction_codes: vec![1],
                normalized_instruction_bytes: vec![vec![0x90]],
                rip_relative_targets: vec![u64::from(count_rva), u64::from(array_rva)],
                near_branch_targets: vec![],
            }],
        };
        let candidates = probe_gobjects_catalog(
            &memory,
            module_base,
            &catalog,
            &XorKeyDecrypt,
            &BTreeSet::from([key]),
        )
        .unwrap();

        assert!(candidates.iter().any(|candidate| {
            candidate.array_storage_rva == array_rva
                && candidate.count_delta == -0x10
                && candidate.array_pointer == array
                && candidate.array_xe_key == key
                && !candidate.array_xe_secondary
        }));
    }
}
