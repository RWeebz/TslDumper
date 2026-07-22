use crate::sdk_snapshot::{BootstrapDiscoveryRecord, SdkProvenance};
use anyhow::Context;
use std::collections::{BTreeSet, HashSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredDecrypt {
    pub routine_storage_rva: u32,
    pub keyed_storage_rva: u32,
    pub secondary_keyed_storage_rva: u32,
    pub executable_extent: u32,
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

fn decoded_pointer_programs(
    captured_module: &crate::bootstrap::CapturedModule,
) -> Vec<crate::engine::BitMix64> {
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
    if !canonical_user_address(routine) || !is_xe_rip_relative_prefix(&read_prefix(routine)?) {
        anyhow::bail!(
            "XeDecrypt routine storage RVA 0x{routine_storage_rva:08X} does not resolve a readable RIP-relative routine"
        );
    }
    let keyed = keyed_storage_rvas.into_iter().collect::<BTreeSet<_>>();
    let mut keyed_pairs = Vec::new();
    for primary in &keyed {
        let Some(secondary) = primary.checked_add(8) else {
            continue;
        };
        if keyed.contains(&secondary) {
            keyed_pairs.push((*primary, secondary));
        }
    }
    let configured_primary = crate::bootstrap::XE_DECRYPT_PRIMARY_KEYED_STORAGE_RVA;
    let configured_secondary = crate::bootstrap::XE_DECRYPT_SECONDARY_KEYED_STORAGE_RVA;
    let (keyed_storage_rva, secondary_keyed_storage_rva) = if keyed.contains(&configured_primary)
        && keyed.contains(&configured_secondary)
    {
        (configured_primary, configured_secondary)
    } else {
        match keyed_pairs.as_slice() {
            [(primary, secondary)] => (*primary, *secondary),
            [] if is_keyed_xe_prefix(&read_prefix(routine)?) => {
                // The current build can expose only the keyed default entry point.
                // Reusing that validated storage for both slots preserves the ABI;
                // individual semantic consumers still prove the key arguments that
                // flow to it before using either slot.
                (routine_storage_rva, routine_storage_rva)
            }
            _ => {
                anyhow::bail!(
                    "XeDecrypt semantic scan yielded {} adjacent keyed routine-storage pairs, and the default routine is not a keyed fallback",
                    keyed_pairs.len()
                );
            }
        }
    };
    if !(MIN_XE_EXECUTABLE_EXTENT..=MAX_XE_EXECUTABLE_EXTENT as u32).contains(&executable_extent) {
        anyhow::bail!("XeDecrypt decoded executable extent is outside bounds");
    }
    Ok(DiscoveredDecrypt {
        routine_storage_rva,
        keyed_storage_rva,
        secondary_keyed_storage_rva,
        executable_extent,
    })
}

fn decoded_xe_executable_extent(
    memory: &impl crate::memory::MemoryReader,
    function_address: u64,
) -> anyhow::Result<u32> {
    use iced_x86::{Code, Decoder, DecoderOptions};

    let bytes = memory.read_bytes(function_address, MAX_XE_EXECUTABLE_EXTENT)?;
    let mut decoder = Decoder::with_ip(64, &bytes, function_address, DecoderOptions::NONE);
    while decoder.can_decode() {
        let instruction = decoder.decode();
        if instruction.is_invalid() {
            anyhow::bail!("XeDecrypt routine contains an invalid instruction");
        }
        if matches!(
            instruction.code(),
            Code::Retnw_imm16
                | Code::Retnd_imm16
                | Code::Retnq_imm16
                | Code::Retnw
                | Code::Retnd
                | Code::Retnq
                | Code::Retfw_imm16
                | Code::Retfd_imm16
                | Code::Retfq_imm16
                | Code::Retfw
                | Code::Retfd
                | Code::Retfq
        ) {
            return u32::try_from(decoder.position())
                .map_err(|_| anyhow::anyhow!("XeDecrypt executable extent exceeds u32"));
        }
    }
    anyhow::bail!(
        "XeDecrypt routine has no bounded return within 0x{MAX_XE_EXECUTABLE_EXTENT:X} bytes"
    )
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
    let mut keyed_storage_rvas = captured_module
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
    for storage_rva in [
        crate::bootstrap::XE_DECRYPT_PRIMARY_KEYED_STORAGE_RVA,
        crate::bootstrap::XE_DECRYPT_SECONDARY_KEYED_STORAGE_RVA,
    ] {
        let Ok(pointer) = memory.read_u64(module_base + u64::from(storage_rva)) else {
            continue;
        };
        let Ok(prefix) = memory.read_bytes(pointer, 10) else {
            continue;
        };
        if is_keyed_xe_prefix(&prefix) {
            keyed_storage_rvas.insert(storage_rva);
        }
    }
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
                    let pointer = memory.read_u64(module_base + u64::from(storage_rva))?;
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
    let mut candidates = BTreeSet::new();
    let mut attempted = 0u32;
    for storage_rva in decoded_writable_references(captured_module) {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct SemanticGNamesRoot {
    root_recipe: SemanticPointerRecipe,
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
        let end = payload.iter().position(|byte| *byte == 0)?;
        std::str::from_utf8(&payload[..end]).ok()?.to_owned()
    };
    (!value.is_empty()
        && value.len() <= 80
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'/' | b'.')))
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
            root_steps: Vec::new(),
            entry_xe_keys: Vec::new(),
        },
        anchors,
    )))
}

fn probe_gnames_roots(
    memory: &impl crate::memory::MemoryReader,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    roots: &[(SemanticPointerRecipe, u64)],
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
    let field_keys = std::iter::once(None)
        .chain(keyed_arguments.iter().flat_map(|key| {
            keyed_slot_variants.iter().copied().map(|secondary| {
                Some(crate::engine::GNamesXeKey {
                    key: *key,
                    secondary,
                })
            })
        }))
        .collect::<Vec<_>>();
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
                                root_recipe: *root_recipe,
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

fn probe_gnames_count_layouts(
    memory: &impl crate::memory::MemoryReader,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    roots: &[SemanticGNamesCandidate],
    keyed_arguments: &BTreeSet<u32>,
    keyed_slot_variants: &[bool],
) -> anyhow::Result<Vec<SemanticGNamesLayout>> {
    let transforms = std::iter::once(CountTransform::Plain)
        .chain(std::iter::once(CountTransform::XeDefault))
        .chain(keyed_arguments.iter().flat_map(|key| {
            keyed_slot_variants.iter().copied().map(|secondary| {
                CountTransform::XeKeyed(crate::engine::GNamesXeKey {
                    key: *key,
                    secondary,
                })
            })
        }))
        .collect::<Vec<_>>();
    let mut layouts = BTreeSet::new();
    for root in roots {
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
        for &(element_offset, width, element_transform, elements) in &counts {
            for &(chunk_offset, other_width, chunk_transform, chunks) in &counts {
                if width != other_width || element_offset == chunk_offset || elements < chunks {
                    continue;
                }
                let chunk_size = elements.div_ceil(chunks);
                if chunk_size == 0 || chunk_size > MAX_GNAMES_ELEMENT_COUNT {
                    continue;
                }
                // A discovered count must also describe a readable terminal
                // chunk-table member; this prevents unrelated small integers
                // from authorizing the name-pool recipe.
                let Some(last_slot) = u64::from(chunks - 1).checked_mul(8) else {
                    continue;
                };
                let chunks_raw = memory
                    .read_u64(root.root_pointer + root.root.chunks_offset)
                    .ok();
                let Some(chunks_raw) = chunks_raw else {
                    continue;
                };
                let chunks_pointer =
                    decode_pointer_with_key(decrypt, chunks_raw, root.root.chunks_key);
                let Ok(raw_last_chunk) = memory.read_u64(chunks_pointer + last_slot) else {
                    continue;
                };
                if decode_plain_gnames_heap_pointer(raw_last_chunk).is_none() {
                    continue;
                }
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
    let [layout]: [SemanticGNamesLayout; 1] = layouts.try_into().map_err(|layouts: Vec<_>| {
        anyhow::anyhow!(
            "GNames semantic enumeration yielded {} complete root/chunk/count recipes; exactly one is required",
            layouts.len()
        )
    })?;
    let element_default = layout.element_count_transform == CountTransform::XeDefault;
    let chunk_default = layout.chunk_count_transform == CountTransform::XeDefault;
    if element_default != chunk_default {
        anyhow::bail!(
            "GNames count recipe mixes default XeDecrypt and plain/keyed counts, which cannot be represented without changing count semantics"
        );
    }
    let root_xe_steps = layout
        .root
        .root
        .root_recipe
        .key
        .map_or_else(Vec::new, |key| {
            vec![crate::engine::GNamesXeStep {
                key,
                secondary: layout.root.root.root_recipe.secondary,
                dereference_after: false,
            }]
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
        root_xe_steps,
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
    let mut survivors = BTreeSet::new();
    for array_storage_rva in &targets {
        let Ok(raw_array) = memory.read_u64(module_base + u64::from(*array_storage_rva)) else {
            continue;
        };
        for count_rva in &targets {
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
            for key in keyed_arguments {
                for secondary in [false, true] {
                    let array =
                        decrypt.decrypt_ptr_with_key_slot(u64::from(*key), raw_array, secondary);
                    if !canonical_user_address(array) || memory.read_bytes(array, 8).is_err() {
                        continue;
                    }
                    survivors.insert(SemanticGObjectsRoot {
                        array_storage_rva: *array_storage_rva,
                        count_delta,
                        array_xe_key: *key,
                        array_xe_secondary: secondary,
                        array_pointer: array,
                        count,
                    });
                }
            }
        }
    }
    Ok(survivors.into_iter().collect())
}

fn probe_gobjects_roots(
    memory: &impl crate::memory::MemoryReader,
    module_base: u64,
    captured_module: &crate::bootstrap::CapturedModule,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    keyed_arguments: &BTreeSet<u32>,
) -> anyhow::Result<Vec<SemanticGObjectsRoot>> {
    let catalog = crate::bootstrap::decode_pattern_candidates(
        captured_module,
        crate::bootstrap::GOBJECTS_PATTERN_ID,
        crate::bootstrap::GOBJECTS_PATTERN,
    )?;
    probe_gobjects_catalog(memory, module_base, &catalog, decrypt, keyed_arguments)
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
        array_xe_key: VERIFIED_GOBJECTS_ARRAY_KEY,
        array_xe_secondary: false,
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
        keyed_storage_rva: definition.keyed_data_rva,
        secondary_keyed_storage_rva: definition.secondary_keyed_data_rva,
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
        root_steps: definition.root_steps,
        entry_xe_keys: definition.entry_xe_keys,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredGObjects {
    pub array_storage_rva: u32,
    pub count_delta: i32,
    pub array_xe_key: u32,
    pub array_xe_secondary: bool,
    pub pattern_raw_site_count: u32,
    pub pattern_decoded_candidate_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SemanticUObjectTuple {
    pub gobjects: DiscoveredGObjects,
    pub layout: crate::engine::Ue4Layout,
    pub sampled_slots: usize,
}

impl SemanticUObjectTuple {
    fn gobjects_value(&self) -> crate::sdk_snapshot::GObjectsValue {
        crate::sdk_snapshot::GObjectsValue {
            array_storage_rva: self.gobjects.array_storage_rva,
            item_stride: self.layout.fuobject_item_size as u32,
            item_object_offset: self.layout.fuobject_item_object as u32,
        }
    }

    fn uobject_value(&self) -> crate::sdk_snapshot::UObjectLayoutValue {
        crate::sdk_snapshot::UObjectLayoutValue {
            object_size: self.layout.uobject_size as u32,
            internal_index_offset: self.layout.uobject_internal_index as u32,
            class_offset: self.layout.uobject_class as u32,
            name_index_offset: self.layout.uobject_name_index as u32,
            name_number_offset: self.layout.uobject_name_number as u32,
            outer_offset: self.layout.uobject_outer as u32,
            name_index_high: self.layout.uobject_decrypt.name_index_high,
            secondary_name_enabled: self.layout.uobject_decrypt.name_secondary_index,
            internal_index_decoder: self.layout.uobject_decrypt.internal_index.map(Into::into),
            name_index_decoder: self.layout.uobject_decrypt.name_low.map(Into::into),
            name_number_decoder: None,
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
            examined: self.sampled_slots as u32,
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
                anchors: vec![
                    SemanticAnchor::PatternCandidate {
                        pattern_id: crate::bootstrap::GOBJECTS_PATTERN_ID.into(),
                        raw_match_count: self.gobjects.pattern_raw_site_count,
                        decoded_target_count: self.gobjects.pattern_decoded_candidate_count,
                    },
                    SemanticAnchor::SlotIndexAgreement,
                    SemanticAnchor::MetaclassClosure,
                    SemanticAnchor::AcyclicOuterChain,
                ],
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
                anchors: vec![
                    SemanticAnchor::SlotIndexAgreement,
                    SemanticAnchor::NamePoolAnchors {
                        names: name_anchors,
                    },
                    SemanticAnchor::MetaclassClosure,
                    SemanticAnchor::AcyclicOuterChain,
                ],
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

fn probe_uobject_layout(
    item_stride: u64,
    item_object_offset: u64,
    object_size: usize,
    internal_index: usize,
    class: usize,
    name_index: usize,
    outer: usize,
) -> crate::engine::Ue4Layout {
    crate::engine::Ue4Layout {
        gnames_chunks: 0,
        fuobject_item_size: item_stride,
        fuobject_item_object: item_object_offset,
        uobject_size: object_size,
        uobject_internal_index: internal_index as u64,
        uobject_class: class as u64,
        uobject_name_number: name_index as u64,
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
    object: &crate::objects::ObjectInfo,
    layout: &crate::engine::Ue4Layout,
) -> bool {
    let mut seen = BTreeSet::from([object.addr]);
    let mut outer = object.outer_ptr;
    for _ in 0..32 {
        if outer == 0 {
            return true;
        }
        if !seen.insert(outer) {
            return false;
        }
        let Ok(next) = memory.read_u64(outer.saturating_add(layout.uobject_outer)) else {
            return false;
        };
        outer = next;
    }
    false
}

fn has_metaclass_closure(
    memory: &impl crate::memory::MemoryReader,
    object: &crate::objects::ObjectInfo,
    layout: &crate::engine::Ue4Layout,
) -> bool {
    object.class_ptr != 0
        && memory
            .read_u64(object.class_ptr.saturating_add(layout.uobject_class))
            .ok()
            .is_some_and(|metaclass| metaclass != 0 && memory.read_bytes(metaclass, 1).is_ok())
}

/// Enumerate plain semantic tuple candidates from the accepted GObjects root
/// and retained GNames cache. This is deliberately bounded and has no pattern
/// input: member roles survive only when several independent sampled objects
/// agree on slot indices, cached names, readable class pointers, and valid
/// outer pointers. Encrypted decoder-program candidates are composed by the
/// later code-semantic pass over this same bounded cohort.
pub(crate) fn probe_plain_uobject_tuples(
    memory: &impl crate::memory::MemoryReader,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    module_base: u64,
    gobjects_recipe: &DiscoveredGObjects,
    names: &crate::names::GNames,
    word_programs: &[crate::engine::BitMix32],
    pointer_programs: &[crate::engine::BitMix64],
) -> anyhow::Result<Vec<SemanticUObjectTuple>> {
    let objects = crate::objects::GObjects::initialize_from_discovery(
        memory,
        decrypt,
        module_base,
        gobjects_recipe,
    )?;
    let mut candidates = Vec::new();
    let mut examined_combinations = 0usize;
    for item_stride in (8u64..=0x40).step_by(8) {
        for item_object_offset in (0..item_stride).step_by(8) {
            let sampled = objects.sample_item_pointers(
                memory,
                item_stride,
                item_object_offset,
                UOBJECT_PROBE_SLOTS,
            );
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
                .chain(word_programs.iter().copied().map(Some))
                .collect::<Vec<_>>();
            let internal_offsets = (0usize..0x40)
                .step_by(4)
                .flat_map(|offset| {
                    let raw_objects = &raw_objects;
                    decoders.iter().copied().filter_map(move |decoder| {
                        (raw_objects
                            .iter()
                            .filter(|(slot, _, raw)| {
                                let raw =
                                    u32::from_le_bytes(raw[offset..offset + 4].try_into().unwrap());
                                decoder.map_or(raw, |program| program.decrypt(raw)) as i32 == *slot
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
                        (raw_objects
                            .iter()
                            .filter(|(_, _, raw)| {
                                let raw =
                                    u32::from_le_bytes(raw[offset..offset + 4].try_into().unwrap());
                                names
                                    .cached(
                                        decoder.map_or(raw, |program| program.decrypt(raw)) as i32
                                    )
                                    .is_some()
                            })
                            .count()
                            >= UOBJECT_PROBE_MIN_AGREEMENT)
                            .then_some((offset, decoder))
                    })
                })
                .collect::<Vec<_>>();
            let pointer_decoders = std::iter::once(None)
                .chain(pointer_programs.iter().copied().map(Some))
                .collect::<Vec<_>>();
            let class_offsets = (0usize..0x40).step_by(8).flat_map(|offset| {
                let raw_objects = &raw_objects;
                pointer_decoders.iter().copied().filter_map(move |decoder| {
                    (raw_objects
                        .iter()
                        .filter(|(_, _, raw)| {
                            let raw =
                                u64::from_le_bytes(raw[offset..offset + 8].try_into().unwrap());
                            memory
                                .read_bytes(decoder.map_or(raw, |program| program.decrypt(raw)), 1)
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
                    (raw_objects
                        .iter()
                        .filter(|(_, _, raw)| {
                            let raw =
                                u64::from_le_bytes(raw[offset..offset + 8].try_into().unwrap());
                            let pointer = decoder.map_or(raw, |program| program.decrypt(raw));
                            pointer == 0 || memory.read_bytes(pointer, 1).is_ok()
                        })
                        .count()
                        >= UOBJECT_PROBE_MIN_AGREEMENT)
                        .then_some((offset, decoder))
                })
            });
            for (internal, internal_decoder) in &internal_offsets {
                for (name_index, name_decoder) in &name_offsets {
                    for (class, class_decoder) in class_offsets.clone() {
                        for (outer, outer_decoder) in outer_offsets.clone() {
                            examined_combinations = examined_combinations.saturating_add(1);
                            if examined_combinations > MAX_UOBJECT_PROBE_COMBINATIONS {
                                anyhow::bail!(
                                    "bounded semantic UObject tuple probe exceeded {MAX_UOBJECT_PROBE_COMBINATIONS} candidate combinations"
                                );
                            }
                            let required_size =
                                [*internal + 4, *name_index + 4, class + 8, outer + 8]
                                    .into_iter()
                                    .max()
                                    .unwrap_or(0)
                                    .max(0x30);
                            let mut layout = probe_uobject_layout(
                                item_stride,
                                item_object_offset,
                                required_size,
                                *internal,
                                class,
                                *name_index,
                                outer,
                            );
                            layout.uobject_decrypt.internal_index = *internal_decoder;
                            layout.uobject_decrypt.name_low = *name_decoder;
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
                                                && has_metaclass_closure(memory, object, &layout)
                                                && has_acyclic_outer_chain(memory, object, &layout)
                                        })
                                })
                                .collect::<Vec<_>>();
                            if parsed.len() >= UOBJECT_PROBE_MIN_AGREEMENT {
                                candidates.push(SemanticUObjectTuple {
                                    gobjects: gobjects_recipe.clone(),
                                    layout,
                                    sampled_slots: parsed.len(),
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
    candidates.sort_by(|left, right| {
        (
            left.layout.fuobject_item_size,
            left.layout.fuobject_item_object,
            left.layout.uobject_internal_index,
            left.layout.uobject_class,
            left.layout.uobject_name_index,
            left.layout.uobject_outer,
        )
            .cmp(&(
                right.layout.fuobject_item_size,
                right.layout.fuobject_item_object,
                right.layout.uobject_internal_index,
                right.layout.uobject_class,
                right.layout.uobject_name_index,
                right.layout.uobject_outer,
            ))
    });
    candidates.dedup_by(|left, right| left.layout == right.layout);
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
    let objects = crate::objects::GObjects::initialize_from_discovery(
        memory,
        decrypt,
        module_base,
        gobjects,
    )?;
    let parsed = objects
        .sample_item_pointers(
            memory,
            layout.fuobject_item_size,
            layout.fuobject_item_object,
            UOBJECT_PROBE_SLOTS,
        )
        .into_iter()
        .filter_map(|(slot, pointer)| {
            let raw = memory.read_bytes(pointer, layout.uobject_size).ok()?;
            objects
                .parse_object_raw_cached(decrypt, names, pointer, &raw, &layout)
                .ok()
                .filter(|object| {
                    object.index == slot
                        && !object.name.is_empty()
                        && has_metaclass_closure(memory, object, &layout)
                        && has_acyclic_outer_chain(memory, object, &layout)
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
        item_stride = format!("0x{:X}", layout.fuobject_item_size),
        item_object_offset = format!("0x{:X}", layout.fuobject_item_object),
        "Validated Ghidra-derived UObject layout against the retained live cohort"
    );
    Ok(Some(SemanticUObjectTuple {
        gobjects: gobjects.clone(),
        layout,
        sampled_slots: parsed.len(),
    }))
}

/// Bootstrap facts that are valid before the one complete GNames Walk.
/// GObjects, UObject, and reflection facts intentionally do not appear here:
/// their semantic probes consume the retained GNames result in a later stage.
pub struct PreGNamesBootstrap {
    provenance: SdkProvenance,
    decrypt: DiscoveredDecrypt,
    gnames: DiscoveredGNames,
    records: Vec<BootstrapDiscoveryRecord>,
}

impl PreGNamesBootstrap {
    pub fn decrypt_recipe(&self) -> &DiscoveredDecrypt {
        &self.decrypt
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
            array_xe_key: candidate.array_xe_key,
            array_xe_secondary: candidate.array_xe_secondary,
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

/// Complete the post-GNames bootstrap stages. Kept as a distinct handoff so
/// callers cannot accidentally initialize GObjects before the single GNames
/// walk. The tuple/layout detector will construct the returned bundle once it
/// has enough retained object semantics to accept all remaining evidence.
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
        tuple.gobjects_value().item_stride,
        tuple.gobjects_value().item_object_offset,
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
    let tuples = probe_plain_uobject_tuples(
        memory,
        decrypt,
        module_base,
        &gobjects,
        names,
        &decoder_programs,
        &pointer_programs,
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

#[cfg(test)]
pub fn test_discovered_gobjects(
    definition: crate::engine::GObjectsDefinition,
    array_storage_rva: u32,
) -> DiscoveredGObjects {
    DiscoveredGObjects {
        array_storage_rva,
        count_delta: definition.count_delta,
        array_xe_key: definition.array_xe_key,
        array_xe_secondary: definition.array_xe_secondary,
        pattern_raw_site_count: 1,
        pattern_decoded_candidate_count: 1,
    }
}

/// The dependency-ordered handoff consumed by the one-pass registry capture.
/// Every record must already be accepted before this bundle can be created;
/// `sdk_runtime` never manufactures bootstrap evidence after a walk.
pub struct DiscoveredBootstrap {
    provenance: SdkProvenance,
    decrypt: DiscoveredDecrypt,
    gnames: DiscoveredGNames,
    gobjects: DiscoveredGObjects,
    layout: crate::engine::Ue4Layout,
    records: Vec<BootstrapDiscoveryRecord>,
}

impl DiscoveredBootstrap {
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
                routine_storage_rva: decrypt.routine_storage_rva,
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
                storage_rva: gnames.storage_rva,
                pointer_read_offset: u32::try_from(gnames.chunks_offset)
                    .context("GNames chunks offset exceeds detached schema width")?,
                chunk_size: gnames.chunk_size,
            },
        },
        build: provenance.build.clone(),
        capture_id: provenance.capture_id.clone(),
        accounting: crate::sdk_snapshot::CandidateAccounting {
            examined: gnames_candidate_count.try_into().unwrap_or(u32::MAX),
            viable: 1,
            accepted: 1,
        },
        anchors: vec![crate::sdk_snapshot::SemanticAnchor::NamePoolAnchors {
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
        gnames,
        records: vec![decrypt_record, gnames_record],
    })
}

/// Transitional entry point retained while the runtime handoff is migrated to
/// the dependency-ordered pre-GNames stage.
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
            (!secondary).then(|| value ^ key).unwrap_or(0)
        }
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
                    vec![0; 10]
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
    fn xedecrypt_candidate_never_selects_multiple_keyed_pairs() {
        let error = select_xe_decrypt_recipe(
            0x100,
            |_| Ok(0x0000_0001_0000),
            |_| Ok(vec![0x48, 0x8D, 0x05, 1, 2, 3, 4, 0xC3, 0, 0]),
            [0x300, 0x308, 0x400, 0x408],
            64,
        )
        .unwrap_err();

        assert!(error.to_string().contains("keyed routine-storage pairs"));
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
    fn decoded_keyed_call_data_flow_yields_its_runtime_key_argument() {
        let module_base = 0x1_0000_0000;
        let code_rva = 0x1000u32;
        let storage_rva = 0x2000u32;
        let key = 0x483E_C435u32;
        let mut bytes = vec![0xB9];
        bytes.extend_from_slice(&key.to_le_bytes());
        bytes.extend_from_slice(&[0x48, 0x8B, 0x05]);
        let next_instruction_rva = code_rva + bytes.len() as u32 + 4;
        let displacement = i64::from(storage_rva) - i64::from(next_instruction_rva);
        bytes.extend_from_slice(&(displacement as i32).to_le_bytes());
        bytes.extend_from_slice(&[0xFF, 0xD0]);
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x3000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: code_rva,
                bytes,
            }],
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
    fn gnames_probe_accepts_a_coherent_none_anchored_chunk_table() {
        let root = 0x0000_0002_0000;
        let chunks = 0x0000_0003_0000;
        let chunk = 0x0000_0004_0000;
        let mut memory = FakeMemory::new();
        memory.write_u32(root, 256);
        memory.write_u32(root + 8, 4);
        memory.write_u64(root + 0x10, chunks);
        memory.write_u64(chunks, chunk);
        memory.write_u64(chunks + 3 * 8, chunk);
        for (index, name) in ["None", "ByteProperty", "Class", "Object"]
            .into_iter()
            .enumerate()
        {
            let entry = 0x0000_0005_0000 + index as u64 * 0x100;
            memory.write_u64(chunk + index as u64 * 8, entry);
            let mut payload = vec![0; 16];
            payload.extend_from_slice(name.as_bytes());
            payload.push(0);
            payload.resize(112, 0);
            memory.write(entry, &payload);
        }

        let candidates = probe_gnames_roots(
            &memory,
            &PlainGNamesHeapDecrypt,
            &[(
                SemanticPointerRecipe {
                    storage_rva: 0x2000,
                    key: None,
                    secondary: false,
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
                root_recipe: SemanticPointerRecipe {
                    storage_rva: 0x2000,
                    key: None,
                    secondary: false,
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
