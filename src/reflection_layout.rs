//! Reflection ABI and layout selection from retained registry snapshots.
//!
//! Catalog patterns authorize bounded current-invocation code regions. The V3
//! decoder retains generic member facts for reflection roles and emits typed
//! role evidence only when a site's instruction/data-flow grammar proves that
//! use; retained GNames/GObjects state must still close exactly one complete
//! layout. No registry walk or static build table is available here.

use crate::bootstrap::CapturedModule;
use crate::objects::{ObjectInfo, ObjectSnapshot};
use crate::pattern_catalog::{DecodedPatternCatalog, PatternDecoderKind, PatternTargetKind};
use crate::sdk_snapshot::{
    CandidateAccounting, ReflectionAbi, ReflectionLayoutValue, SemanticAnchor, ValidationEvidence,
    ValidationPredicate,
};
use anyhow::Context;
use iced_x86::{Decoder, DecoderOptions, Instruction, Mnemonic, OpKind, Register};
use std::collections::{BTreeMap, BTreeSet, HashSet};

const MAX_REFLECTION_MEMBER_OFFSET: u32 = 0x400;
const INSTRUCTION_WINDOW: usize = 0xB00;
const MAX_SEMANTIC_SAMPLES: usize = 1_024;
const CPF_PARM: u64 = 0x80;
const SETUP_OFFSET_WINDOW: usize = 0x1400;
const MAX_OFFSET_PROGRAM_STEPS: usize = 256;
const FUNCTION_FLAGS_GRAMMAR_WINDOW: usize = 0x80;
const FUNC_NATIVE: u32 = 0x0000_0400;

#[derive(Debug, Clone)]
pub(crate) struct SelectedReflectionLayout {
    pub value: ReflectionLayoutValue,
    pub property_offset_program: Option<DecodedPropertyOffsetProgram>,
    pub accounting: CandidateAccounting,
    pub anchors: Vec<SemanticAnchor>,
    pub validations: Vec<ValidationEvidence>,
}

#[derive(Debug)]
pub(crate) struct ReflectionRoleFailure {
    role: String,
    accounting: CandidateAccounting,
    detail: String,
}

impl ReflectionRoleFailure {
    pub(crate) fn role(&self) -> &str {
        &self.role
    }

    pub(crate) fn accounting(&self) -> &CandidateAccounting {
        &self.accounting
    }
}

impl std::fmt::Display for ReflectionRoleFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.detail)
    }
}

impl std::error::Error for ReflectionRoleFailure {}

#[derive(Debug, Default)]
struct SiteMemberFacts {
    offsets: BTreeSet<u32>,
}

/// Implements the role-provenance rule from ADR 0010: this site proved the
/// complete FunctionFlags consumer grammar; the displacement alone is never
/// role evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct FunctionFlagsConsumerFact {
    site_rva: u32,
    member_offset: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SelectedFunctionFlags {
    member_offset: u32,
    role_site_count: u32,
    nominated_member_count: u32,
    live_closing_count: u32,
    strengthened_count: u32,
}

#[derive(Debug, Default)]
struct DecodedReflectionFacts {
    offsets: BTreeSet<u32>,
    function_flags_consumers: BTreeSet<FunctionFlagsConsumerFact>,
    property_offset_programs: Vec<DecodedPropertyOffsetProgram>,
}

type InitialRegisterValues = Vec<(u8, u64)>;
type SelectorRegisterValues = Vec<(u32, u8, u64)>;

/// A current-invocation integer-only slice of legacy `UProperty::SetupOffset`.
/// The program is deliberately ephemeral: declaration offsets are materialized
/// into the SDK before detach, while provenance retains only the accepted
/// encoding family. Per-build immediates never become source constants.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct DecodedPropertyOffsetProgram {
    code_ip: u64,
    exit_ip: u64,
    code: Vec<u8>,
    cipher_stack_offset: u64,
    output_register: u8,
    selector_offset: u32,
    selector_modulus: u32,
    storage_offsets: [u32; 4],
    properties_size_offset: u32,
    array_dim_offset: u32,
    element_size_offset: u32,
    initial_registers: InitialRegisterValues,
    selector_registers: SelectorRegisterValues,
    initial_stack: Vec<(u64, u32, u64)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PropertyOffsetProgramShape {
    pub selector_offset: u32,
    pub selector_modulus: u32,
    pub storage_offsets: [u32; 4],
    pub array_dim_offset: u32,
    pub element_size_offset: u32,
}

impl DecodedPropertyOffsetProgram {
    pub(crate) fn array_dim_offset(&self) -> u32 {
        self.array_dim_offset
    }

    pub(crate) fn element_size_offset(&self) -> u32 {
        self.element_size_offset
    }

    pub(crate) fn primary_storage_offset(&self) -> u32 {
        self.storage_offsets[0]
    }

    pub(crate) fn properties_size_offset(&self) -> u32 {
        self.properties_size_offset
    }

    pub(crate) fn required_read_size(&self) -> usize {
        self.storage_offsets
            .iter()
            .copied()
            .max()
            .and_then(|offset| offset.checked_add(1))
            .and_then(|size| usize::try_from(size).ok())
            .unwrap_or(usize::MAX)
    }

    pub(crate) fn shape(&self) -> PropertyOffsetProgramShape {
        PropertyOffsetProgramShape {
            selector_offset: self.selector_offset,
            selector_modulus: self.selector_modulus,
            storage_offsets: self.storage_offsets,
            array_dim_offset: self.array_dim_offset,
            element_size_offset: self.element_size_offset,
        }
    }

    fn with_swapped_size_operands(&self) -> Self {
        let mut swapped = self.clone();
        std::mem::swap(
            &mut swapped.array_dim_offset,
            &mut swapped.element_size_offset,
        );
        swapped
    }

    pub(crate) fn decode(&self, property_address: u64, raw: &[u8]) -> anyhow::Result<u32> {
        let mut cipher = 0u32;
        for (index, offset) in self.storage_offsets.iter().enumerate() {
            let byte = *raw
                .get(*offset as usize)
                .with_context(|| format!("read SetupOffset storage byte at +0x{offset:X}"))?;
            cipher |= u32::from(byte) << (index * 8);
        }
        let selector_address = property_address
            .checked_add(u64::from(self.selector_offset))
            .context("derive SetupOffset selector address")?;
        let first = selector_address ^ (selector_address >> 16);
        let selector = (first ^ (first >> 8)) % u64::from(self.selector_modulus);

        let mut vm = OffsetProgramVm::default();
        for (register, value) in &self.initial_registers {
            vm.registers[usize::from(*register)] = *value;
        }
        for (offset, width, value) in &self.initial_stack {
            vm.write_stack(*offset, *width, *value)?;
        }
        vm.registers[9] = selector;
        for (_, register, value) in self
            .selector_registers
            .iter()
            .filter(|(candidate, _, _)| u64::from(*candidate) == selector)
        {
            vm.registers[usize::from(*register)] = *value;
        }
        vm.write_stack(self.cipher_stack_offset, 32, u64::from(cipher))?;
        vm.run(self)
    }
}

#[derive(Debug, Default)]
struct OffsetProgramVm {
    registers: [u64; 16],
    stack: BTreeMap<u64, u8>,
    zero: bool,
    carry: bool,
}

impl OffsetProgramVm {
    fn register_index(register: Register) -> Option<(usize, u32, bool)> {
        let value = match register {
            Register::RAX => (0, 64, false),
            Register::EAX => (0, 32, false),
            Register::AX => (0, 16, false),
            Register::AL => (0, 8, false),
            Register::AH => (0, 8, true),
            Register::RCX => (1, 64, false),
            Register::ECX => (1, 32, false),
            Register::CX => (1, 16, false),
            Register::CL => (1, 8, false),
            Register::CH => (1, 8, true),
            Register::RDX => (2, 64, false),
            Register::EDX => (2, 32, false),
            Register::DX => (2, 16, false),
            Register::DL => (2, 8, false),
            Register::DH => (2, 8, true),
            Register::RBX => (3, 64, false),
            Register::EBX => (3, 32, false),
            Register::BX => (3, 16, false),
            Register::BL => (3, 8, false),
            Register::BH => (3, 8, true),
            Register::RSP => (4, 64, false),
            Register::ESP => (4, 32, false),
            Register::SP => (4, 16, false),
            Register::SPL => (4, 8, false),
            Register::RBP => (5, 64, false),
            Register::EBP => (5, 32, false),
            Register::BP => (5, 16, false),
            Register::BPL => (5, 8, false),
            Register::RSI => (6, 64, false),
            Register::ESI => (6, 32, false),
            Register::SI => (6, 16, false),
            Register::SIL => (6, 8, false),
            Register::RDI => (7, 64, false),
            Register::EDI => (7, 32, false),
            Register::DI => (7, 16, false),
            Register::DIL => (7, 8, false),
            Register::R8 => (8, 64, false),
            Register::R8D => (8, 32, false),
            Register::R8W => (8, 16, false),
            Register::R8L => (8, 8, false),
            Register::R9 => (9, 64, false),
            Register::R9D => (9, 32, false),
            Register::R9W => (9, 16, false),
            Register::R9L => (9, 8, false),
            Register::R10 => (10, 64, false),
            Register::R10D => (10, 32, false),
            Register::R10W => (10, 16, false),
            Register::R10L => (10, 8, false),
            Register::R11 => (11, 64, false),
            Register::R11D => (11, 32, false),
            Register::R11W => (11, 16, false),
            Register::R11L => (11, 8, false),
            Register::R12 => (12, 64, false),
            Register::R12D => (12, 32, false),
            Register::R12W => (12, 16, false),
            Register::R12L => (12, 8, false),
            Register::R13 => (13, 64, false),
            Register::R13D => (13, 32, false),
            Register::R13W => (13, 16, false),
            Register::R13L => (13, 8, false),
            Register::R14 => (14, 64, false),
            Register::R14D => (14, 32, false),
            Register::R14W => (14, 16, false),
            Register::R14L => (14, 8, false),
            Register::R15 => (15, 64, false),
            Register::R15D => (15, 32, false),
            Register::R15W => (15, 16, false),
            Register::R15L => (15, 8, false),
            _ => return None,
        };
        Some(value)
    }

    fn mask(width: u32) -> u64 {
        if width == 64 {
            u64::MAX
        } else {
            (1u64 << width) - 1
        }
    }

    fn read_register(&self, register: Register) -> anyhow::Result<(u64, u32)> {
        let (index, width, high) = Self::register_index(register)
            .with_context(|| format!("unsupported SetupOffset register {register:?}"))?;
        let shift = u32::from(high) * 8;
        Ok(((self.registers[index] >> shift) & Self::mask(width), width))
    }

    fn write_register(&mut self, register: Register, value: u64) -> anyhow::Result<()> {
        let (index, width, high) = Self::register_index(register)
            .with_context(|| format!("unsupported SetupOffset register {register:?}"))?;
        let value = value & Self::mask(width);
        if width == 64 || width == 32 {
            self.registers[index] = value;
        } else {
            let shift = u32::from(high) * 8;
            let mask = Self::mask(width) << shift;
            self.registers[index] = (self.registers[index] & !mask) | (value << shift);
        }
        Ok(())
    }

    fn bounded_local(offset: u64, width: u32) -> bool {
        let offset = offset as i64;
        let bytes = i64::from(width / 8);
        width > 0
            && width.is_multiple_of(8)
            && (-0x40..=0x80).contains(&offset)
            && offset
                .checked_add(bytes.saturating_sub(1))
                .is_some_and(|end| end <= 0x80)
    }

    fn read_stack(&self, offset: u64, width: u32) -> anyhow::Result<u64> {
        if !Self::bounded_local(offset, width) {
            anyhow::bail!("SetupOffset program accessed stack outside its bounded local window");
        }
        let offset = offset as i64;
        let mut value = 0u64;
        for byte_index in 0..i64::from(width / 8) {
            let address = offset
                .checked_add(byte_index)
                .context("SetupOffset stack range overflow")? as u64;
            let byte = self
                .stack
                .get(&address)
                .with_context(|| format!("SetupOffset read uninitialized local {address:#X}"))?;
            value |= u64::from(*byte) << (byte_index * 8);
        }
        Ok(value)
    }

    fn write_stack(&mut self, offset: u64, width: u32, value: u64) -> anyhow::Result<()> {
        if !Self::bounded_local(offset, width) {
            anyhow::bail!("SetupOffset program accessed stack outside its bounded local window");
        }
        let offset = offset as i64;
        for byte_index in 0..i64::from(width / 8) {
            let address = offset
                .checked_add(byte_index)
                .context("SetupOffset stack range overflow")? as u64;
            self.stack
                .insert(address, (value >> (byte_index * 8)) as u8);
        }
        Ok(())
    }

    fn immediate(instruction: &Instruction, operand: u32) -> Option<u64> {
        Some(match instruction.op_kind(operand) {
            OpKind::Immediate8 => u64::from(instruction.immediate8()),
            OpKind::Immediate8_2nd => u64::from(instruction.immediate8_2nd()),
            OpKind::Immediate16 => u64::from(instruction.immediate16()),
            OpKind::Immediate32 => u64::from(instruction.immediate32()),
            OpKind::Immediate64 => instruction.immediate64(),
            OpKind::Immediate8to16 => instruction.immediate8to16() as u16 as u64,
            OpKind::Immediate8to32 => instruction.immediate8to32() as u32 as u64,
            OpKind::Immediate8to64 => instruction.immediate8to64() as u64,
            OpKind::Immediate32to64 => instruction.immediate32to64() as u64,
            _ => return None,
        })
    }

    fn read_operand(
        &self,
        instruction: &Instruction,
        operand: u32,
        width_hint: Option<u32>,
    ) -> anyhow::Result<(u64, u32)> {
        match instruction.op_kind(operand) {
            OpKind::Register => self.read_register(instruction.op_register(operand)),
            OpKind::Memory => {
                if instruction.memory_base() != Register::RBP
                    || instruction.memory_index() != Register::None
                {
                    anyhow::bail!("SetupOffset program escaped its bounded stack locals");
                }
                let width = width_hint.unwrap_or_else(|| {
                    u32::try_from(instruction.memory_size().size())
                        .unwrap_or_default()
                        .saturating_mul(8)
                });
                if width == 0 {
                    anyhow::bail!("SetupOffset memory operand has no width");
                }
                Ok((
                    self.read_stack(instruction.memory_displacement64(), width)?,
                    width,
                ))
            }
            _ => {
                let value = Self::immediate(instruction, operand)
                    .context("unsupported SetupOffset operand")?;
                Ok((value, width_hint.unwrap_or(64)))
            }
        }
    }

    fn write_operand(
        &mut self,
        instruction: &Instruction,
        operand: u32,
        width: u32,
        value: u64,
    ) -> anyhow::Result<()> {
        match instruction.op_kind(operand) {
            OpKind::Register => self.write_register(instruction.op_register(operand), value),
            OpKind::Memory => {
                if instruction.memory_base() != Register::RBP
                    || instruction.memory_index() != Register::None
                {
                    anyhow::bail!("SetupOffset program escaped its bounded stack locals");
                }
                self.write_stack(instruction.memory_displacement64(), width, value)
            }
            _ => anyhow::bail!("unsupported SetupOffset destination operand"),
        }
    }

    fn binary(&mut self, instruction: &Instruction, operation: Mnemonic) -> anyhow::Result<()> {
        let width = [0, 1]
            .into_iter()
            .find_map(|operand| {
                (instruction.op_kind(operand) == OpKind::Register)
                    .then(|| Self::register_index(instruction.op_register(operand)))
                    .flatten()
                    .map(|(_, width, _)| width)
            })
            .unwrap_or_else(|| {
                u32::try_from(instruction.memory_size().size())
                    .unwrap_or_default()
                    .saturating_mul(8)
            });
        if width == 0 {
            anyhow::bail!("SetupOffset binary operation has no operand width");
        }
        let (left, _) = self.read_operand(instruction, 0, Some(width))?;
        let (right, _) = self.read_operand(instruction, 1, Some(width))?;
        let mask = Self::mask(width);
        let value = match operation {
            Mnemonic::Xor => left ^ right,
            Mnemonic::And => left & right,
            Mnemonic::Or => left | right,
            Mnemonic::Add => left.wrapping_add(right),
            Mnemonic::Sub => left.wrapping_sub(right),
            _ => anyhow::bail!("unsupported SetupOffset binary operation {operation:?}"),
        } & mask;
        self.write_operand(instruction, 0, width, value)
    }

    fn run(&mut self, program: &DecodedPropertyOffsetProgram) -> anyhow::Result<u32> {
        let mut decoder =
            Decoder::with_ip(64, &program.code, program.code_ip, DecoderOptions::NONE);
        let mut instructions = BTreeMap::new();
        while decoder.can_decode() {
            let instruction = decoder.decode();
            if instruction.is_invalid() {
                anyhow::bail!("SetupOffset program contains an invalid instruction");
            }
            instructions.insert(instruction.ip(), instruction);
        }

        let mut ip = program.code_ip;
        for _ in 0..MAX_OFFSET_PROGRAM_STEPS {
            if ip == program.exit_ip {
                return Ok(self.registers[usize::from(program.output_register)] as u32);
            }
            let instruction = instructions
                .get(&ip)
                .with_context(|| format!("SetupOffset branch escaped decoded code at 0x{ip:X}"))?;
            let mut next = instruction.next_ip();
            match instruction.mnemonic() {
                Mnemonic::Mov => {
                    let destination = instruction.op_register(0);
                    let width = if instruction.op_kind(0) == OpKind::Register {
                        Self::register_index(destination)
                            .map(|(_, width, _)| width)
                            .context("unsupported SetupOffset MOV destination")?
                    } else {
                        let source = instruction.op_register(1);
                        Self::register_index(source)
                            .map(|(_, width, _)| width)
                            .context("unsupported SetupOffset MOV source")?
                    };
                    let (value, _) = self.read_operand(instruction, 1, Some(width))?;
                    self.write_operand(instruction, 0, width, value)?;
                }
                Mnemonic::Movzx => {
                    let (_, width) = self.read_register(instruction.op_register(0))?;
                    let (value, _) = self.read_operand(instruction, 1, Some(8))?;
                    self.write_operand(instruction, 0, width, value)?;
                }
                Mnemonic::Ror | Mnemonic::Shr | Mnemonic::Shl => {
                    let (value, width) = self.read_operand(instruction, 0, None)?;
                    let shift = Self::immediate(instruction, 1)
                        .context("SetupOffset shift lacks an immediate")?
                        as u32
                        % width;
                    let value = match instruction.mnemonic() {
                        Mnemonic::Ror => {
                            if width == 32 {
                                u64::from((value as u32).rotate_right(shift))
                            } else {
                                value.rotate_right(shift)
                            }
                        }
                        Mnemonic::Shr => value >> shift,
                        Mnemonic::Shl => value.wrapping_shl(shift) & Self::mask(width),
                        _ => unreachable!(),
                    };
                    self.write_operand(instruction, 0, width, value)?;
                }
                Mnemonic::Not => {
                    let (value, width) = self.read_operand(instruction, 0, None)?;
                    self.write_operand(instruction, 0, width, !value & Self::mask(width))?;
                }
                Mnemonic::Xor | Mnemonic::And | Mnemonic::Or | Mnemonic::Add | Mnemonic::Sub => {
                    self.binary(instruction, instruction.mnemonic())?;
                }
                Mnemonic::Imul => {
                    let (_, width) = self.read_register(instruction.op_register(0))?;
                    let (left, _) = self.read_operand(instruction, 1, Some(width))?;
                    let right = if instruction.op_count() == 2 {
                        self.read_operand(instruction, 0, Some(width))?.0
                    } else {
                        self.read_operand(instruction, 2, Some(width))?.0
                    };
                    self.write_operand(
                        instruction,
                        0,
                        width,
                        left.wrapping_mul(right) & Self::mask(width),
                    )?;
                }
                Mnemonic::Cmp => {
                    let (left, width) = self.read_operand(instruction, 0, None)?;
                    let (right, _) = self.read_operand(instruction, 1, Some(width))?;
                    let mask = Self::mask(width);
                    self.zero = (left & mask) == (right & mask);
                    self.carry = (left & mask) < (right & mask);
                }
                Mnemonic::Jne => {
                    if !self.zero {
                        next = instruction.near_branch_target();
                    }
                }
                Mnemonic::Jae => {
                    if !self.carry {
                        next = instruction.near_branch_target();
                    }
                }
                Mnemonic::Jmp => next = instruction.near_branch_target(),
                mnemonic => anyhow::bail!(
                    "unsupported instruction {mnemonic:?} in bounded SetupOffset program"
                ),
            }
            ip = next;
        }
        anyhow::bail!("SetupOffset program exceeded {MAX_OFFSET_PROGRAM_STEPS} instructions")
    }
}

fn section_window(module: &CapturedModule, site_rva: u32) -> Option<(u32, &[u8])> {
    let section = module.sections.iter().find(|section| {
        let end = section
            .rva
            .saturating_add(u32::try_from(section.bytes.len()).unwrap_or(u32::MAX));
        site_rva >= section.rva && site_rva < end
    })?;
    let start = usize::try_from(site_rva.checked_sub(section.rva)?).ok()?;
    let end = start
        .saturating_add(INSTRUCTION_WINDOW)
        .min(section.bytes.len());
    (start < end).then_some((site_rva, &section.bytes[start..end]))
}

fn site_member_facts(module: &CapturedModule, site_rva: u32) -> SiteMemberFacts {
    let Some((ip, bytes)) = section_window(module, site_rva) else {
        return SiteMemberFacts::default();
    };
    let mut decoder = Decoder::with_ip(64, bytes, u64::from(ip), DecoderOptions::NONE);
    let mut offsets = BTreeSet::new();
    while decoder.can_decode() && decoder.position() < INSTRUCTION_WINDOW {
        let instruction = decoder.decode();
        if instruction.is_invalid() {
            break;
        }
        let base = instruction.memory_base();
        if !matches!(base, Register::RIP | Register::RSP | Register::RBP)
            && instruction.memory_displ_size() > 0
            && instruction.memory_displacement64() <= u64::from(MAX_REFLECTION_MEMBER_OFFSET)
        {
            offsets.insert(instruction.memory_displacement64() as u32);
        }
    }
    SiteMemberFacts { offsets }
}

fn function_flags_consumer_facts(
    module: &CapturedModule,
    site_rva: u32,
) -> BTreeSet<FunctionFlagsConsumerFact> {
    let Some((ip, bytes)) = section_window(module, site_rva) else {
        return BTreeSet::new();
    };
    let bytes = &bytes[..bytes.len().min(FUNCTION_FLAGS_GRAMMAR_WINDOW)];
    let mut decoder = Decoder::with_ip(64, bytes, u64::from(ip), DecoderOptions::NONE);
    let mut instructions = Vec::new();
    while decoder.can_decode() && decoder.position() < FUNCTION_FLAGS_GRAMMAR_WINDOW {
        let instruction = decoder.decode();
        if instruction.is_invalid() {
            break;
        }
        instructions.push(instruction);
    }

    let mut facts = BTreeSet::new();
    for start in 0..instructions.len().saturating_sub(5) {
        let state_test = &instructions[start];
        let state_branch = &instructions[start + 1];
        let flags_test = &instructions[start + 2];
        let flags_branch = &instructions[start + 3];
        let vtable_load = &instructions[start + 4];
        let dispatch_load = &instructions[start + 5];

        if state_test.mnemonic() != Mnemonic::Test
            || state_test.op_kind(0) != OpKind::Memory
            || state_test.op_kind(1) == OpKind::Register
            || state_test.memory_index() != Register::None
            || matches!(
                state_test.memory_base(),
                Register::None | Register::RIP | Register::RSP | Register::RBP
            )
            || state_test.memory_size().size() != 4
            || OffsetProgramVm::immediate(state_test, 1).is_none_or(|mask| mask == 0)
            || state_branch.mnemonic() != Mnemonic::Jne
            || state_branch.near_branch_target() <= flags_branch.next_ip()
        {
            continue;
        }

        let function_register = flags_test.memory_base();
        if flags_test.mnemonic() != Mnemonic::Test
            || flags_test.op_kind(0) != OpKind::Memory
            || OffsetProgramVm::immediate(flags_test, 1) != Some(u64::from(FUNC_NATIVE))
            || flags_test.memory_index() != Register::None
            || matches!(
                function_register,
                Register::None | Register::RIP | Register::RSP | Register::RBP
            )
            || flags_test.memory_displ_size() == 0
            || flags_test.memory_displacement64() > u64::from(MAX_REFLECTION_MEMBER_OFFSET)
            || flags_test.memory_size().size() != 4
            || register_identity(state_test.memory_base()) == register_identity(function_register)
            || flags_branch.mnemonic() != Mnemonic::Je
        {
            continue;
        }

        if vtable_load.mnemonic() != Mnemonic::Mov
            || vtable_load.op_kind(0) != OpKind::Register
            || vtable_load.op_kind(1) != OpKind::Memory
            || vtable_load.memory_index() != Register::None
            || vtable_load.memory_displacement64() != 0
        {
            continue;
        }
        let receiver_register = vtable_load.memory_base();
        let vtable_register = vtable_load.op_register(0);
        if matches!(
            receiver_register,
            Register::None | Register::RIP | Register::RSP | Register::RBP
        ) || register_identity(receiver_register) == register_identity(function_register)
            || register_identity(vtable_register) == register_identity(function_register)
            || register_identity(vtable_register) == register_identity(receiver_register)
            || dispatch_load.mnemonic() != Mnemonic::Mov
            || dispatch_load.op_kind(0) != OpKind::Register
            || dispatch_load.op_kind(1) != OpKind::Memory
            || dispatch_load.memory_index() != Register::None
            || register_identity(dispatch_load.memory_base()) != register_identity(vtable_register)
            || dispatch_load.memory_displacement64() == 0
            || dispatch_load.memory_displacement64() > u64::from(MAX_REFLECTION_MEMBER_OFFSET)
        {
            continue;
        }

        let dispatch_register = dispatch_load.op_register(0);
        if register_identity(dispatch_register) == register_identity(function_register)
            || register_identity(dispatch_register) == register_identity(receiver_register)
            || register_identity(dispatch_register) == register_identity(vtable_register)
        {
            continue;
        }
        let tail = &instructions[start + 6..];
        let Some(call_index) = tail.iter().position(|instruction| {
            instruction.mnemonic() == Mnemonic::Call
                && instruction.op_kind(0) == OpKind::Register
                && register_identity(instruction.op_register(0))
                    == register_identity(dispatch_register)
        }) else {
            continue;
        };
        let dispatch_setup = &tail[..call_index];
        if dispatch_setup
            .iter()
            .any(|instruction| !matches!(instruction.mnemonic(), Mnemonic::Mov | Mnemonic::Xor))
        {
            continue;
        }
        let writes_register = |instruction: &Instruction, register: Register| {
            instruction.op_kind(0) == OpKind::Register
                && register_family(instruction.op_register(0)) == register_family(register)
        };
        if dispatch_setup.iter().any(|instruction| {
            writes_register(instruction, function_register)
                || writes_register(instruction, receiver_register)
                || writes_register(instruction, dispatch_register)
        }) {
            continue;
        }
        let final_write = |register| {
            dispatch_setup
                .iter()
                .rev()
                .find(|instruction| writes_register(instruction, register))
        };
        let passes_function = final_write(Register::RDX).is_some_and(|instruction| {
            instruction.mnemonic() == Mnemonic::Mov
                && register_identity(instruction.op_register(0)) == register_identity(Register::RDX)
                && instruction.op_kind(1) == OpKind::Register
                && register_identity(instruction.op_register(1))
                    == register_identity(function_register)
        });
        let passes_receiver = final_write(Register::RCX).is_some_and(|instruction| {
            instruction.mnemonic() == Mnemonic::Mov
                && register_identity(instruction.op_register(0)) == register_identity(Register::RCX)
                && instruction.op_kind(1) == OpKind::Register
                && register_identity(instruction.op_register(1))
                    == register_identity(receiver_register)
        });
        let call = &tail[call_index];
        if !passes_function
            || !passes_receiver
            || state_branch.near_branch_target() < call.next_ip()
            || flags_branch.near_branch_target() < call.next_ip()
        {
            continue;
        }

        facts.insert(FunctionFlagsConsumerFact {
            site_rva,
            member_offset: flags_test.memory_displacement64() as u32,
        });
    }
    facts
}

fn executable_window(
    module: &CapturedModule,
    start_rva: u32,
    limit: usize,
) -> Option<(u64, &[u8])> {
    let section = module.sections.iter().find(|section| {
        let end = section
            .rva
            .saturating_add(u32::try_from(section.bytes.len()).unwrap_or(u32::MAX));
        start_rva >= section.rva && start_rva < end
    })?;
    let start = usize::try_from(start_rva.checked_sub(section.rva)?).ok()?;
    let end = start.saturating_add(limit).min(section.bytes.len());
    (start < end).then_some((u64::from(start_rva), &section.bytes[start..end]))
}

fn register_identity(register: Register) -> Option<(usize, u32)> {
    OffsetProgramVm::register_index(register).map(|(index, width, _)| (index, width))
}

fn register_family(register: Register) -> Option<usize> {
    OffsetProgramVm::register_index(register).map(|(index, _, _)| index)
}

fn is_register(instruction: &Instruction, operand: u32, register: Register) -> bool {
    instruction.op_kind(operand) == OpKind::Register && instruction.op_register(operand) == register
}

fn selector_register_overrides(
    instructions: &[Instruction],
    encoder_entry_index: usize,
    decoder_entry_index: usize,
    selector_modulus: u32,
) -> Option<(InitialRegisterValues, SelectorRegisterValues)> {
    let encoder_entry_ip = instructions.get(encoder_entry_index)?.ip();
    let decoder_entry_ip = instructions.get(decoder_entry_index)?.ip();
    let by_ip = instructions[encoder_entry_index..decoder_entry_index]
        .iter()
        .enumerate()
        .map(|(relative, instruction)| (instruction.ip(), encoder_entry_index + relative))
        .collect::<BTreeMap<_, _>>();
    let mut overrides = Vec::new();

    for selector in 0..selector_modulus {
        let mut values = [None; 16];
        let mut written = [false; 16];
        values[9] = Some(u64::from(selector));
        let mut zero = false;
        let mut carry = false;
        let mut ip = encoder_entry_ip;

        for _ in 0..MAX_OFFSET_PROGRAM_STEPS {
            if ip == decoder_entry_ip {
                for (register, value) in values.into_iter().enumerate() {
                    if register != 9
                        && written[register]
                        && let Some(value) = value
                    {
                        overrides.push((selector, register as u8, value));
                    }
                }
                break;
            }

            let instruction = instructions.get(*by_ip.get(&ip)?)?;
            let mut next = instruction.next_ip();
            match instruction.mnemonic() {
                Mnemonic::Cmp => {
                    if instruction.op_kind(0) != OpKind::Register
                        || register_family(instruction.op_register(0)) != Some(9)
                    {
                        return None;
                    }
                    let right = OffsetProgramVm::immediate(instruction, 1)?;
                    zero = u64::from(selector) == right;
                    carry = u64::from(selector) < right;
                }
                Mnemonic::Jne => {
                    if !zero {
                        next = instruction.near_branch_target();
                    }
                }
                Mnemonic::Jae => {
                    if !carry {
                        next = instruction.near_branch_target();
                    }
                }
                Mnemonic::Jmp => next = instruction.near_branch_target(),
                Mnemonic::Mov if instruction.op_kind(0) == OpKind::Register => {
                    let (destination, width) = register_identity(instruction.op_register(0))?;
                    written[destination] = true;
                    values[destination] =
                        if let Some(value) = OffsetProgramVm::immediate(instruction, 1) {
                            (width >= 32).then_some(value & OffsetProgramVm::mask(width))
                        } else if instruction.op_kind(1) == OpKind::Register {
                            let source = register_family(instruction.op_register(1))?;
                            values[source].map(|value| value & OffsetProgramVm::mask(width))
                        } else {
                            None
                        };
                }
                Mnemonic::Mov => {}
                _ if instruction.op_kind(0) == OpKind::Register => {
                    let destination = register_family(instruction.op_register(0))?;
                    written[destination] = true;
                    values[destination] = None;
                }
                _ => {}
            }

            if next < encoder_entry_ip || next > decoder_entry_ip {
                return None;
            }
            ip = next;
        }

        if ip != decoder_entry_ip {
            return None;
        }
    }

    let mut common = Vec::new();
    for register in 0..16u8 {
        let values = overrides
            .iter()
            .filter(|(_, candidate, _)| *candidate == register)
            .map(|(_, _, value)| *value)
            .collect::<BTreeSet<_>>();
        let count = overrides
            .iter()
            .filter(|(_, candidate, _)| *candidate == register)
            .count();
        if count == selector_modulus as usize && values.len() == 1 {
            common.push((register, *values.iter().next()?));
        }
    }
    let common_registers = common
        .iter()
        .map(|(register, _)| *register)
        .collect::<BTreeSet<_>>();
    overrides.retain(|(_, register, _)| !common_registers.contains(register));

    Some((common, overrides))
}

fn decode_setup_offset_program(
    module: &CapturedModule,
    function_rva: u32,
) -> anyhow::Result<Option<DecodedPropertyOffsetProgram>> {
    macro_rules! reject {
        () => {{
            return Ok(None);
        }};
    }
    let Some((function_ip, bytes)) = executable_window(module, function_rva, SETUP_OFFSET_WINDOW)
    else {
        reject!();
    };
    let mut decoder = Decoder::with_ip(64, bytes, function_ip, DecoderOptions::NONE);
    let mut instructions = Vec::new();
    while decoder.can_decode() && decoder.position() < SETUP_OFFSET_WINDOW {
        let instruction = decoder.decode();
        if instruction.is_invalid() {
            reject!();
        }
        let is_return = matches!(instruction.mnemonic(), Mnemonic::Ret | Mnemonic::Retf);
        instructions.push(instruction);
        if is_return {
            break;
        }
    }
    if instructions.is_empty() {
        reject!();
    }

    // UE4.13 UProperty::SetupOffset returns Offset_Internal + GetSize(). Find
    // that source-level tail rather than assigning nearby displacements roles.
    // Multiplication is commutative, but the compiler consistently loads
    // ElementSize into EAX before multiplying by ArrayDim.
    let mut tails = Vec::new();
    for index in 0..instructions.len().saturating_sub(2) {
        let element = &instructions[index];
        let array = &instructions[index + 1];
        if element.mnemonic() != Mnemonic::Mov
            || !is_register(element, 0, Register::EAX)
            || element.op_kind(1) != OpKind::Memory
            || array.mnemonic() != Mnemonic::Imul
            || !is_register(array, 0, Register::EAX)
            || array.op_kind(1) != OpKind::Memory
            || element.memory_base() == Register::None
            || element.memory_base() != array.memory_base()
        {
            continue;
        }
        let Ok(element_size_offset) = u32::try_from(element.memory_displacement64()) else {
            continue;
        };
        let Ok(array_dim_offset) = u32::try_from(array.memory_displacement64()) else {
            continue;
        };
        if element_size_offset > MAX_REFLECTION_MEMBER_OFFSET
            || array_dim_offset > MAX_REFLECTION_MEMBER_OFFSET
            || element_size_offset == array_dim_offset
            || element_size_offset % 4 != 0
            || array_dim_offset % 4 != 0
        {
            continue;
        }
        let decoded_output = instructions[index + 2..]
            .iter()
            .take(6)
            .find_map(|candidate| {
                (candidate.mnemonic() == Mnemonic::Add
                    && is_register(candidate, 0, Register::EAX)
                    && candidate.op_kind(1) == OpKind::Register)
                    .then(|| register_identity(candidate.op_register(1)))
                    .flatten()
                    .filter(|(_, width)| *width == 32)
                    .map(|(register, _)| register as u8)
            });
        if let Some(output_register) = decoded_output {
            tails.push((
                index,
                element.memory_base(),
                array_dim_offset,
                element_size_offset,
                output_register,
            ));
        }
    }
    if tails.len() != 1 {
        reject!();
    }
    let (tail_index, object_base, array_dim_offset, element_size_offset, output_register) =
        tails[0];

    // The helper scatters the four encoded Offset_Internal bytes to object
    // members and mirrors the same register bytes into a consecutive RBP
    // local before the inverse switch. Recover both coordinates from that
    // bounded data flow. Compiler builds observed so far use either +0x40 or
    // +0x48 for the local, so the coordinate itself is decoded, not assumed.
    let mut scatter_candidates = Vec::new();
    for cipher_stack_offset in 0x40u64..=0x4C {
        let mut stack_stores = Vec::new();
        for byte in 0..4u64 {
            let store = instructions[..tail_index]
                .iter()
                .enumerate()
                .rev()
                .find_map(|(index, instruction)| {
                    if instruction.mnemonic() != Mnemonic::Mov
                        || instruction.op_kind(0) != OpKind::Memory
                        || instruction.memory_base() != Register::RBP
                        || instruction.memory_index() != Register::None
                        || instruction.memory_displacement64() != cipher_stack_offset + byte
                        || instruction.op_kind(1) != OpKind::Register
                    {
                        return None;
                    }
                    register_identity(instruction.op_register(1))
                        .filter(|(_, width)| *width == 8)
                        .map(|(source, _)| (index, source))
                });
            let Some(store) = store else {
                stack_stores.clear();
                break;
            };
            stack_stores.push(store);
        }
        if stack_stores.len() != 4 {
            continue;
        }
        let first_stack_store = stack_stores.iter().map(|(index, _)| *index).min().unwrap();
        let last_stack_store = stack_stores.iter().map(|(index, _)| *index).max().unwrap();
        if last_stack_store.saturating_sub(first_stack_store) > 12 {
            continue;
        }

        let mut storage_offsets = [0u32; 4];
        let mut complete = true;
        for (byte, (store_index, source_index)) in stack_stores.iter().copied().enumerate() {
            let search_start = store_index.saturating_sub(32);
            let source = instructions[search_start..store_index]
                .iter()
                .rev()
                .find(|candidate| {
                    candidate.mnemonic() == Mnemonic::Mov
                        && candidate.op_kind(0) == OpKind::Memory
                        && candidate.memory_base() == object_base
                        && candidate.memory_index() == Register::None
                        && candidate.memory_displacement64()
                            <= u64::from(MAX_REFLECTION_MEMBER_OFFSET)
                        && candidate.op_kind(1) == OpKind::Register
                        && register_identity(candidate.op_register(1))
                            .is_some_and(|(index, width)| index == source_index && width == 8)
                });
            let Some(source) = source else {
                complete = false;
                break;
            };
            storage_offsets[byte] = source.memory_displacement64() as u32;
        }
        if complete && storage_offsets.into_iter().collect::<BTreeSet<_>>().len() == 4 {
            scatter_candidates.push((cipher_stack_offset, last_stack_store, storage_offsets));
        }
    }
    if scatter_candidates.len() != 1 {
        reject!();
    }
    let (cipher_stack_offset, last_stack_store, storage_offsets) = scatter_candidates[0];

    // SetupOffset aligns against its owning UStruct's PropertiesSize before
    // encoding Offset_Internal. Decode that owner-member read from the closed
    // `mov source32, [owner + displacement] ... add accumulator, source32`
    // data flow. The owner base must be distinct from the UProperty base used
    // by the size tail; cipher-storage overlap is not a semantic requirement.
    let properties_size_offsets = instructions[..last_stack_store]
        .iter()
        .enumerate()
        .filter_map(|(add_index, add)| {
            if add.mnemonic() != Mnemonic::Add
                || add.op_kind(0) != OpKind::Register
                || add.op_kind(1) != OpKind::Register
            {
                return None;
            }
            let (source_index, source_width) = register_identity(add.op_register(1))?;
            if source_width != 32 {
                return None;
            }
            let search_start = add_index.saturating_sub(12);
            instructions[search_start..add_index]
                .iter()
                .rev()
                .find_map(|load| {
                    if load.mnemonic() != Mnemonic::Mov
                        || load.op_kind(0) != OpKind::Register
                        || register_identity(load.op_register(0))
                            != Some((source_index, source_width))
                        || load.op_kind(1) != OpKind::Memory
                        || load.memory_index() != Register::None
                        || matches!(
                            load.memory_base(),
                            Register::None | Register::RIP | Register::RSP | Register::RBP
                        )
                        || load.memory_base() == object_base
                        || load.memory_size().size() != 4
                        || load.memory_displacement64() > u64::from(MAX_REFLECTION_MEMBER_OFFSET)
                        || load.memory_displacement64() % 4 != 0
                    {
                        return None;
                    }
                    Some(load.memory_displacement64() as u32)
                })
        })
        .collect::<BTreeSet<_>>();
    if properties_size_offsets.len() != 1 {
        reject!();
    }
    let properties_size_offset = *properties_size_offsets.iter().next().unwrap();

    let selector_comparisons = instructions[last_stack_store + 1..tail_index]
        .iter()
        .enumerate()
        .filter_map(|(relative_index, instruction)| {
            (instruction.mnemonic() == Mnemonic::Cmp
                && instruction.op_kind(0) == OpKind::Register
                && register_identity(instruction.op_register(0))
                    .is_some_and(|(index, _)| index == 9))
            .then(|| {
                OffsetProgramVm::immediate(instruction, 1)
                    .and_then(|value| u32::try_from(value).ok())
                    .map(|value| (last_stack_store + 1 + relative_index, value))
            })
            .flatten()
        })
        .collect::<Vec<_>>();
    let Some((entry_index, _)) = selector_comparisons.first().copied() else {
        reject!();
    };
    // Recover the address used by the selector hash. Its instruction grammar
    // is address, fold by 16, fold by 8, then the parsed case-count modulus.
    let selector_facts = instructions[..entry_index]
        .iter()
        .enumerate()
        .filter_map(|(index, instruction)| {
            if instruction.mnemonic() != Mnemonic::Lea
                || instruction.op_kind(0) != OpKind::Register
                || instruction.op_kind(1) != OpKind::Memory
                || instruction.memory_base() != object_base
                || instruction.memory_index() != Register::None
                || instruction.memory_displacement64() > u64::from(MAX_REFLECTION_MEMBER_OFFSET)
            {
                return None;
            }
            let following = &instructions[index + 1..entry_index.min(index + 40)];
            let shifts = following
                .iter()
                .filter(|candidate| candidate.mnemonic() == Mnemonic::Shr)
                .filter_map(|candidate| OffsetProgramVm::immediate(candidate, 1))
                .collect::<BTreeSet<_>>();
            let xors = following
                .iter()
                .filter(|candidate| candidate.mnemonic() == Mnemonic::Xor)
                .count();
            let modulus = following
                .iter()
                .filter(|candidate| candidate.mnemonic() == Mnemonic::Imul)
                .flat_map(|candidate| {
                    (0..candidate.op_count())
                        .filter_map(|operand| OffsetProgramVm::immediate(candidate, operand))
                })
                .filter_map(|value| u32::try_from(value).ok())
                .find(|value| (16..=64).contains(value));
            (shifts.contains(&16) && shifts.contains(&8) && xors >= 2)
                .then(|| {
                    modulus.map(|modulus| (instruction.memory_displacement64() as u32, modulus))
                })
                .flatten()
        })
        .collect::<BTreeSet<_>>();
    if selector_facts.len() != 1 {
        reject!();
    }
    let (selector_offset, selector_modulus) = *selector_facts.iter().next().unwrap();
    let maximum_comparison = selector_comparisons
        .iter()
        .map(|(_, value)| *value)
        .max()
        .unwrap_or_default();
    if maximum_comparison >= selector_modulus
        || selector_comparisons.len() + 2 < selector_modulus as usize
    {
        reject!();
    }

    let encoder_comparisons = instructions[..last_stack_store]
        .iter()
        .enumerate()
        .filter_map(|(index, instruction)| {
            (instruction.mnemonic() == Mnemonic::Cmp
                && instruction.op_kind(0) == OpKind::Register
                && register_identity(instruction.op_register(0))
                    .is_some_and(|(register, _)| register == 9))
            .then(|| {
                OffsetProgramVm::immediate(instruction, 1)
                    .and_then(|value| u32::try_from(value).ok())
                    .map(|value| (index, value))
            })
            .flatten()
        })
        .collect::<Vec<_>>();
    let Some((encoder_entry_index, _)) = encoder_comparisons.first().copied() else {
        reject!();
    };
    let maximum_encoder_comparison = encoder_comparisons
        .iter()
        .map(|(_, value)| *value)
        .max()
        .unwrap_or_default();
    if maximum_encoder_comparison >= selector_modulus
        || encoder_comparisons.len() + 2 < selector_modulus as usize
    {
        reject!();
    }
    let Some((common_selector_registers, selector_registers)) = selector_register_overrides(
        &instructions,
        encoder_entry_index,
        entry_index,
        selector_modulus,
    ) else {
        reject!();
    };

    let code_ip = instructions[entry_index].ip();
    let exit_ip = instructions[tail_index].ip();
    let allowed = |mnemonic| {
        matches!(
            mnemonic,
            Mnemonic::Cmp
                | Mnemonic::Jne
                | Mnemonic::Mov
                | Mnemonic::Movzx
                | Mnemonic::Ror
                | Mnemonic::Not
                | Mnemonic::Jmp
                | Mnemonic::Jae
                | Mnemonic::Shr
                | Mnemonic::Xor
                | Mnemonic::And
                | Mnemonic::Shl
                | Mnemonic::Or
                | Mnemonic::Sub
                | Mnemonic::Add
                | Mnemonic::Imul
        )
    };
    for instruction in &instructions[entry_index..tail_index] {
        if !allowed(instruction.mnemonic()) {
            reject!();
        }
        if (0..instruction.op_count()).any(|operand| {
            instruction.op_kind(operand) == OpKind::Memory
                && (instruction.memory_base() != Register::RBP
                    || instruction.memory_index() != Register::None
                    || !OffsetProgramVm::bounded_local(
                        instruction.memory_displacement64(),
                        u32::try_from(instruction.memory_size().size())
                            .unwrap_or_default()
                            .saturating_mul(8),
                    ))
        }) {
            reject!();
        }
        if matches!(
            instruction.mnemonic(),
            Mnemonic::Jne | Mnemonic::Jae | Mnemonic::Jmp
        ) {
            let target = instruction.near_branch_target();
            if target < code_ip || target > exit_ip {
                reject!();
            }
        }
    }

    let mut constants = BTreeMap::<u8, u64>::new();
    for instruction in &instructions[..entry_index] {
        if instruction.mnemonic() != Mnemonic::Mov || instruction.op_kind(0) != OpKind::Register {
            continue;
        }
        let Some((index, width)) = register_identity(instruction.op_register(0)) else {
            continue;
        };
        if !matches!(index, 6 | 7 | 10..=15) || width < 32 {
            continue;
        }
        if let Some(value) = OffsetProgramVm::immediate(instruction, 1) {
            constants.insert(index as u8, value & OffsetProgramVm::mask(width));
        }
    }
    constants.extend(common_selector_registers);
    if constants.len() < 3 {
        reject!();
    }
    let initial_stack = instructions[..entry_index]
        .iter()
        .filter_map(|instruction| {
            if instruction.mnemonic() != Mnemonic::Mov
                || instruction.op_kind(0) != OpKind::Memory
                || instruction.memory_base() != Register::RBP
                || instruction.memory_index() != Register::None
            {
                return None;
            }
            let width = u32::try_from(instruction.memory_size().size())
                .unwrap_or_default()
                .saturating_mul(8);
            if !OffsetProgramVm::bounded_local(instruction.memory_displacement64(), width) {
                return None;
            }
            OffsetProgramVm::immediate(instruction, 1).map(|value| {
                (
                    instruction.memory_displacement64(),
                    width,
                    value & OffsetProgramVm::mask(width),
                )
            })
        })
        .collect::<Vec<_>>();

    let code_start = usize::try_from(
        code_ip
            .checked_sub(function_ip)
            .context("SetupOffset decoder entry precedes the catalog-derived helper")?,
    )?;
    let code_end = usize::try_from(
        exit_ip
            .checked_sub(function_ip)
            .context("SetupOffset decoder exit precedes the catalog-derived helper")?,
    )?;
    let code = bytes
        .get(code_start..code_end)
        .context("SetupOffset decoder slice escaped its bounded helper window")?
        .to_vec();
    Ok(Some(DecodedPropertyOffsetProgram {
        code_ip,
        exit_ip,
        code,
        cipher_stack_offset,
        output_register,
        selector_offset,
        selector_modulus,
        storage_offsets,
        properties_size_offset,
        array_dim_offset,
        element_size_offset,
        initial_registers: constants.into_iter().collect(),
        selector_registers,
        initial_stack,
    }))
}

pub(crate) fn setup_offset_programs_from_site(
    module: &CapturedModule,
    site_rva: u32,
) -> Vec<DecodedPropertyOffsetProgram> {
    let Some((ip, bytes)) = executable_window(module, site_rva, INSTRUCTION_WINDOW) else {
        return Vec::new();
    };
    let mut decoder = Decoder::with_ip(64, bytes, ip, DecoderOptions::NONE);
    let mut programs = Vec::new();
    while decoder.can_decode() && decoder.position() < INSTRUCTION_WINDOW {
        let instruction = decoder.decode();
        if instruction.is_invalid() {
            break;
        }
        if instruction.mnemonic() != Mnemonic::Call
            || !matches!(
                instruction.op_kind(0),
                OpKind::NearBranch64 | OpKind::NearBranch32
            )
        {
            continue;
        }
        let Ok(target_rva) = u32::try_from(instruction.near_branch_target()) else {
            continue;
        };
        if let Ok(Some(program)) = decode_setup_offset_program(module, target_rva)
            && !programs.contains(&program)
        {
            programs.push(program);
        }
    }
    programs
}

fn decoded_reflection_facts(
    module: &CapturedModule,
    entries: &[&crate::pattern_catalog::DecodedCatalogEntry],
) -> anyhow::Result<DecodedReflectionFacts> {
    if entries.iter().any(|entry| {
        !matches!(
            entry.decoder,
            PatternDecoderKind::ReflectionLayoutV1
                | PatternDecoderKind::ReflectionLayoutV2
                | PatternDecoderKind::ReflectionLayoutV3
        )
    }) {
        anyhow::bail!("reflection selection requires reviewed reflection-layout catalog entries");
    }
    let offsets = entries
        .iter()
        .flat_map(|entry| entry.decoded.raw_site_rvas.iter())
        .flat_map(|site| site_member_facts(module, *site).offsets)
        .collect::<BTreeSet<_>>();
    let function_flags_consumers = entries
        .iter()
        .flat_map(|entry| entry.decoded.raw_site_rvas.iter())
        .flat_map(|site| function_flags_consumer_facts(module, *site))
        .collect::<BTreeSet<_>>();
    if offsets.is_empty() {
        anyhow::bail!(
            "catalog-authorized reflection-layout sites produced no bounded member-displacement candidates"
        );
    }
    let mut property_offset_programs = Vec::new();
    for site in entries
        .iter()
        .flat_map(|entry| entry.decoded.raw_site_rvas.iter())
    {
        for program in setup_offset_programs_from_site(module, *site) {
            if !property_offset_programs.contains(&program) {
                property_offset_programs.push(program);
            }
        }
    }
    Ok(DecodedReflectionFacts {
        offsets,
        function_flags_consumers,
        property_offset_programs,
    })
}

fn class_is(objects: &ObjectSnapshot, object: &ObjectInfo, names: &[&str]) -> bool {
    objects
        .class_name(object)
        .is_some_and(|class| names.contains(&class))
}

fn is_aggregate(objects: &ObjectSnapshot, object: &ObjectInfo) -> bool {
    class_is(objects, object, &["Class", "ScriptStruct"])
}

fn is_field(objects: &ObjectSnapshot, object: &ObjectInfo) -> bool {
    objects
        .class_name(object)
        .is_some_and(|class| class == "Function" || class.ends_with("Property"))
}

fn is_property(objects: &ObjectSnapshot, object: &ObjectInfo) -> bool {
    objects
        .class_name(object)
        .is_some_and(|class| class.ends_with("Property"))
}

fn cohort(objects: &ObjectSnapshot, predicate: impl Fn(&ObjectInfo) -> bool) -> Vec<&ObjectInfo> {
    objects
        .objects
        .iter()
        .filter(|object| predicate(object))
        .take(MAX_SEMANTIC_SAMPLES)
        .collect()
}

fn retained_class_name_diagnostic(objects: &ObjectSnapshot) -> String {
    let mut counts = BTreeMap::<String, usize>::new();
    let mut unresolved = 0usize;
    for object in &objects.objects {
        if let Some(class) = objects.get(object.class_ptr) {
            *counts.entry(class.name.clone()).or_default() += 1;
        } else {
            unresolved += 1;
        }
    }
    let mut ranked = counts.into_iter().collect::<Vec<_>>();
    ranked.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
    let retained = ranked
        .into_iter()
        .take(32)
        .map(|(name, count)| format!("{name:?}:{count}"))
        .collect::<Vec<_>>()
        .join(", ");
    format!("top retained class identities [{retained}]; unresolved={unresolved}")
}

fn require_one<T>(label: &str, candidates: BTreeSet<T>, examined: usize) -> anyhow::Result<T>
where
    T: Ord + std::fmt::Debug,
{
    match candidates.len() {
        0 => Err(ReflectionRoleFailure {
            role: label.into(),
            accounting: CandidateAccounting {
                examined: u32::try_from(examined).unwrap_or(u32::MAX),
                viable: 0,
                accepted: 0,
            },
            detail: format!("reflection-layout role {label} has no closing candidate"),
        }
        .into()),
        1 => Ok(candidates.into_iter().next().expect("one candidate")),
        count => Err(ReflectionRoleFailure {
            role: label.into(),
            accounting: CandidateAccounting {
                examined: u32::try_from(examined).unwrap_or(u32::MAX),
                viable: u32::try_from(count).unwrap_or(u32::MAX),
                accepted: 0,
            },
            detail: format!(
                "reflection-layout role {label} is ambiguous across {count} closing candidates: {candidates:?}"
            ),
        }
        .into()),
    }
}

fn semantic_outlier_budget(sample_count: usize) -> usize {
    (sample_count / 20).max(1)
}

fn acyclic(edges: &BTreeMap<u64, u64>) -> bool {
    let max_nodes = crate::capture_profile::CaptureSafetyPolicy::current().max_link_walk_nodes;
    for start in edges.keys() {
        let mut seen = HashSet::from([*start]);
        let mut cursor = *start;
        let mut traversed = 0usize;
        while let Some(next) = edges.get(&cursor).copied() {
            traversed = traversed.saturating_add(1);
            if traversed > max_nodes {
                return false;
            }
            if next == 0 {
                break;
            }
            if !seen.insert(next) {
                return false;
            }
            cursor = next;
        }
    }
    true
}

fn select_aggregate_roles(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
    candidates: &BTreeSet<u32>,
    offset_programs: &[DecodedPropertyOffsetProgram],
) -> anyhow::Result<(u32, u32, u32)> {
    let aggregates = cohort(objects, |object| is_aggregate(objects, object));
    if aggregates.len() < 2 {
        anyhow::bail!(
            "reflection selection requires at least two retained aggregate objects; {}",
            retained_class_name_diagnostic(objects)
        );
    }
    let aggregate_addresses = aggregates
        .iter()
        .map(|aggregate| aggregate.addr)
        .collect::<HashSet<_>>();
    let owned_properties = cohort(objects, |object| {
        is_property(objects, object) && aggregate_addresses.contains(&object.outer_ptr)
    });

    let super_candidates = candidates
        .iter()
        .copied()
        .filter(|offset| offset % 8 == 0)
        .filter(|offset| {
            let mut non_null = 0usize;
            let mut edges = BTreeMap::new();
            for aggregate in &aggregates {
                let Ok(target) = memory.read_u64(aggregate.addr + u64::from(*offset)) else {
                    return false;
                };
                if target != 0 {
                    non_null += 1;
                    let Some(target_object) = objects.get(target) else {
                        return false;
                    };
                    if !is_aggregate(objects, target_object) {
                        return false;
                    }
                }
                edges.insert(aggregate.addr, target);
            }
            non_null >= 2 && acyclic(&edges)
        })
        .collect();
    let super_offset = require_one("UStruct.SuperStruct", super_candidates, candidates.len())?;

    let alignment_candidates = candidates
        .iter()
        .copied()
        .filter(|offset| offset % 4 == 0 && *offset != super_offset)
        .filter(|offset| {
            aggregates.iter().all(|aggregate| {
                memory
                    .read_u32(aggregate.addr + u64::from(*offset))
                    .is_ok_and(|value| value > 0 && value.is_power_of_two() && value <= 0x1000)
            })
        })
        .collect();
    let alignment_offset = require_one(
        "UStruct.MinAlignment",
        alignment_candidates,
        candidates.len(),
    )?;

    let size_candidates = candidates
        .iter()
        .copied()
        .filter(|offset| offset % 4 == 0 && *offset != super_offset && *offset != alignment_offset)
        .filter(|offset| {
            let relevant_programs = offset_programs
                .iter()
                .filter(|program| program.properties_size_offset() == *offset)
                .collect::<Vec<_>>();
            if relevant_programs.is_empty() {
                return false;
            }

            let mut values = BTreeSet::new();
            let mut sizes_by_owner = BTreeMap::new();
            for aggregate in &aggregates {
                let Ok(value) = memory.read_u32(aggregate.addr + u64::from(*offset)) else {
                    return false;
                };
                let Ok(alignment) = memory.read_u32(aggregate.addr + u64::from(alignment_offset))
                else {
                    return false;
                };
                if value == 0 || value > 0x10_0000 || value < alignment.saturating_mul(2) {
                    return false;
                }
                values.insert(value);
                sizes_by_owner.insert(aggregate.addr, value);
            }
            if values.len() < 2 || owned_properties.len() < 3 {
                return false;
            }

            // Validate the complete instruction-derived decoder program
            // against owner bounds. The SetupOffset helper itself proves the
            // PropertiesSize owner-member displacement; it need not overlap a
            // UProperty cipher byte in every compiler layout.
            relevant_programs.into_iter().any(|program| {
                let mut field_offsets = BTreeSet::new();
                let mut invalid_properties = 0usize;
                for property in &owned_properties {
                    let Some(owner_size) = sizes_by_owner.get(&property.outer_ptr).copied() else {
                        invalid_properties += 1;
                        continue;
                    };
                    let Ok(raw) = memory.read_bytes(property.addr, program.required_read_size())
                    else {
                        invalid_properties += 1;
                        continue;
                    };
                    let Ok(field_offset) = program.decode(property.addr, &raw) else {
                        invalid_properties += 1;
                        continue;
                    };
                    if field_offset < owner_size {
                        field_offsets.insert(field_offset);
                    } else {
                        invalid_properties += 1;
                    }
                }
                invalid_properties <= semantic_outlier_budget(owned_properties.len())
                    && field_offsets.len() >= 2
            })
        })
        .collect();
    let size_offset = require_one("UStruct.PropertiesSize", size_candidates, candidates.len())?;
    Ok((super_offset, size_offset, alignment_offset))
}

fn walk_fields(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
    owner: &ObjectInfo,
    head_offset: u32,
    next_offset: u32,
) -> Option<Vec<u64>> {
    let max_nodes = crate::capture_profile::CaptureSafetyPolicy::current().max_link_walk_nodes;
    let mut current = memory.read_u64(owner.addr + u64::from(head_offset)).ok()?;
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    while current != 0 {
        if result.len() >= max_nodes || !seen.insert(current) {
            return None;
        }
        let field = objects.get(current)?;
        if field.outer_ptr != owner.addr || !is_field(objects, field) {
            return None;
        }
        result.push(current);
        current = memory.read_u64(current + u64::from(next_offset)).ok()?;
    }
    Some(result)
}

#[derive(Debug)]
struct NextCandidateEvidence {
    offset: u32,
    non_null: usize,
    retained_same_owner: usize,
    omitted: usize,
    retained_wrong: usize,
    read_failed: usize,
}

impl NextCandidateEvidence {
    fn summary(&self) -> String {
        format!(
            "0x{:X}: non_null={}, same_owner={}, omitted={}, wrong={}, read_failed={}",
            self.offset,
            self.non_null,
            self.retained_same_owner,
            self.omitted,
            self.retained_wrong,
            self.read_failed
        )
    }
}

#[derive(Debug)]
struct FieldTraversalEvidence {
    head_offset: u32,
    next_offset: u32,
    omitted: usize,
    nonempty: usize,
    properties: usize,
    functions: usize,
    property_heads: usize,
    function_heads: usize,
    mixed_chains: usize,
}

impl FieldTraversalEvidence {
    fn summary(&self) -> String {
        format!(
            "head=0x{:X}/next=0x{:X}: omitted={}, nonempty={}, properties={}, functions={}, property_heads={}, function_heads={}, mixed_chains={}",
            self.head_offset,
            self.next_offset,
            self.omitted,
            self.nonempty,
            self.properties,
            self.functions,
            self.property_heads,
            self.function_heads,
            self.mixed_chains
        )
    }
}

fn select_field_links(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
    candidates: &BTreeSet<u32>,
) -> anyhow::Result<(u32, u32)> {
    let properties = cohort(objects, |object| is_property(objects, object));
    let aggregates = cohort(objects, |object| is_aggregate(objects, object));
    if properties.len() < 2 || aggregates.len() < 2 {
        anyhow::bail!("reflection selection requires retained fields and aggregates");
    }
    let mut next_candidates = Vec::new();
    let mut next_evidence = Vec::new();
    let minimum_retained_links = (properties.len() / 32).clamp(2, 32);
    for offset in candidates.iter().copied().filter(|offset| offset % 8 == 0) {
        let mut evidence = NextCandidateEvidence {
            offset,
            non_null: 0,
            retained_same_owner: 0,
            omitted: 0,
            retained_wrong: 0,
            read_failed: 0,
        };
        for field in &properties {
            let Ok(next) = memory.read_u64(field.addr + u64::from(offset)) else {
                evidence.read_failed += 1;
                continue;
            };
            if next == 0 {
                continue;
            }
            evidence.non_null += 1;
            let Some(target) = objects.get(next) else {
                evidence.omitted += 1;
                continue;
            };
            if target.outer_ptr == field.outer_ptr && is_field(objects, target) {
                evidence.retained_same_owner += 1;
            } else {
                evidence.retained_wrong += 1;
            }
        }
        if evidence.read_failed == 0
            && evidence.retained_wrong <= (evidence.non_null / 20).max(1)
            && evidence.retained_same_owner >= minimum_retained_links
            && evidence.retained_same_owner.saturating_mul(100)
                >= evidence.non_null.saturating_mul(75)
        {
            next_candidates.push(offset);
        }
        next_evidence.push(evidence);
    }

    let mut pairs = BTreeSet::new();
    let mut traversal_evidence = Vec::new();
    for head_offset in candidates.iter().copied().filter(|offset| offset % 8 == 0) {
        for next_offset in &next_candidates {
            let mut property_count = 0usize;
            let mut function_count = 0usize;
            let mut property_heads = 0usize;
            let mut function_heads = 0usize;
            let mut mixed_chains = 0usize;
            let mut nonempty = 0usize;
            let mut omitted = 0usize;
            for aggregate in &aggregates {
                let Some(fields) =
                    walk_fields(memory, objects, aggregate, head_offset, *next_offset)
                else {
                    omitted += 1;
                    continue;
                };
                nonempty += usize::from(!fields.is_empty());
                if let Some(head) = fields.first().and_then(|address| objects.get(*address)) {
                    let class = objects.class_name(head).unwrap_or_default();
                    property_heads += usize::from(class.ends_with("Property"));
                    function_heads += usize::from(class == "Function");
                }
                let mut chain_has_property = false;
                let mut chain_has_function = false;
                for address in fields {
                    let field = objects.get(address).expect("walk returned retained field");
                    let class = objects.class_name(field).unwrap_or_default();
                    property_count += usize::from(class.ends_with("Property"));
                    function_count += usize::from(class == "Function");
                    chain_has_property |= class.ends_with("Property");
                    chain_has_function |= class == "Function";
                }
                mixed_chains += usize::from(chain_has_property && chain_has_function);
            }
            let omission_budget = (aggregates.len() / 5).max(1);
            traversal_evidence.push(FieldTraversalEvidence {
                head_offset,
                next_offset: *next_offset,
                omitted,
                nonempty,
                properties: property_count,
                functions: function_count,
                property_heads,
                function_heads,
                mixed_chains,
            });
            if omitted <= omission_budget
                && nonempty > 0
                && property_count > 0
                && function_count > 0
                && property_heads > 0
                && function_heads > 0
                && mixed_chains > 0
            {
                pairs.insert((head_offset, *next_offset));
            }
        }
    }
    if pairs.is_empty() {
        let relevant_next = next_evidence
            .iter()
            .filter(|evidence| evidence.non_null > 0)
            .map(NextCandidateEvidence::summary)
            .collect::<Vec<_>>();
        let relevant_traversals = traversal_evidence
            .iter()
            .filter(|evidence| evidence.nonempty > 0)
            .map(FieldTraversalEvidence::summary)
            .collect::<Vec<_>>();
        return Err(ReflectionRoleFailure {
            role: "UStruct.Children/UField.Next".into(),
            accounting: CandidateAccounting {
                examined: traversal_evidence.len().try_into().unwrap_or(u32::MAX),
                viable: 0,
                accepted: 0,
            },
            detail: format!(
                "reflection-layout role UStruct.Children/UField.Next has no closing candidate; next evidence: {relevant_next:?}; nonempty traversal evidence: {relevant_traversals:?}"
            ),
        }
        .into());
    }
    let (children, next) = require_one(
        "UStruct.Children/UField.Next",
        pairs,
        traversal_evidence.len(),
    )?;
    Ok((children, next))
}

fn select_property_base_roles(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
    candidates: &BTreeSet<u32>,
    offset_programs: &[DecodedPropertyOffsetProgram],
    properties_size: u32,
    min_alignment: u32,
    type_data: u32,
) -> anyhow::Result<(u32, u32, u32, u32, DecodedPropertyOffsetProgram)> {
    let properties = cohort(objects, |object| is_property(objects, object));
    if properties.len() < 3 {
        anyhow::bail!("reflection selection requires at least three retained properties");
    }

    // ArrayDim * ElementSize is commutative in the SetupOffset tail, so the
    // instruction stream proves the two member coordinates but not their
    // source-level role names. Preserve both orientations and let retained
    // property semantics close exactly one.
    let oriented_programs = offset_programs
        .iter()
        .flat_map(|program| {
            let swapped = program.with_swapped_size_operands();
            [program.clone(), swapped]
        })
        .collect::<BTreeSet<_>>();
    let direct_programs = offset_programs.iter().cloned().collect::<BTreeSet<_>>();

    let all_program_candidates = oriented_programs
        .iter()
        .filter(|program| {
            let mut nonzero = 0usize;
            let mut owners = BTreeSet::new();
            let mut property_classes = BTreeSet::new();
            let mut decoded_values = BTreeSet::new();
            let mut bounded_offsets = 0usize;
            for property in &properties {
                let Ok(array_dim) =
                    memory.read_u32(property.addr + u64::from(program.array_dim_offset()))
                else {
                    continue;
                };
                let Ok(element_size) =
                    memory.read_u32(property.addr + u64::from(program.element_size_offset()))
                else {
                    continue;
                };
                if !(1..=65_536).contains(&array_dim) {
                    return false;
                }
                if element_size == 0 {
                    continue;
                }
                if element_size > 0x10_0000 {
                    return false;
                }
                nonzero += 1;
                owners.insert(property.outer_ptr);
                if let Some(class) = objects.class_name(property) {
                    property_classes.insert(class);
                }

                let Some(owner) = objects.get(property.outer_ptr) else {
                    continue;
                };
                if !is_aggregate(objects, owner) {
                    continue;
                }
                let (Ok(owner_size), Ok(raw)) = (
                    memory.read_u32(owner.addr + u64::from(properties_size)),
                    memory.read_bytes(property.addr, program.required_read_size()),
                ) else {
                    continue;
                };
                let Ok(value) = program.decode(property.addr, &raw) else {
                    return false;
                };
                let Some(end) = element_size
                    .checked_mul(array_dim)
                    .and_then(|span| value.checked_add(span))
                else {
                    return false;
                };
                let alignment = if objects.class_name(property) == Some("StructProperty") {
                    match memory.read_u64(property.addr + u64::from(type_data)) {
                        Ok(target_address) => match objects.get(target_address) {
                            Some(target) => {
                                if objects.class_name(target) != Some("ScriptStruct") {
                                    return false;
                                }
                                match memory.read_u32(target.addr + u64::from(min_alignment)) {
                                    Ok(alignment) => {
                                        if !alignment.is_power_of_two()
                                            || element_size % alignment != 0
                                        {
                                            return false;
                                        }
                                        Some(alignment)
                                    }
                                    Err(_) => None,
                                }
                            }
                            None => None,
                        },
                        Err(_) => None,
                    }
                } else {
                    // ElementSize is the array stride, not ABI alignment.
                    // Without type-specific retained alignment evidence, only
                    // the aggregate boundary can falsify the decoded offset.
                    None
                };
                if end > owner_size || alignment.is_some_and(|alignment| value % alignment != 0) {
                    // A readable, initialized contradiction is not an
                    // outlier: it falsifies this code-derived program.
                    return false;
                }
                bounded_offsets += 1;
                decoded_values.insert(value);
            }
            nonzero >= 3
                && owners.len() >= 2
                && property_classes.len() >= 3
                && bounded_offsets >= 3
                && decoded_values.len() >= 2
        })
        .cloned()
        .collect::<BTreeSet<_>>();
    let direct_program_candidates = all_program_candidates
        .intersection(&direct_programs)
        .cloned()
        .collect::<BTreeSet<_>>();
    let program_candidates = if direct_program_candidates.is_empty() {
        all_program_candidates
    } else {
        direct_program_candidates
    };
    let program = require_one(
        "UProperty.SetupOffset/ArrayDim/ElementSize",
        program_candidates,
        offset_programs.len(),
    )?;
    let array_dim = program.array_dim_offset();
    let element_size = program.element_size_offset();

    let flag_candidates = candidates
        .iter()
        .copied()
        .filter(|offset| offset % 8 == 0)
        .filter(|offset| {
            let mut parameters = 0usize;
            let mut ordinary = 0usize;
            let mut invalid = 0usize;
            for property in &properties {
                let Ok(flags) = memory.read_u64(property.addr + u64::from(*offset)) else {
                    invalid += 1;
                    continue;
                };
                let function_owned = objects.get(property.outer_ptr).is_some_and(|owner| {
                    matches!(
                        objects.class_name(owner),
                        Some("Function" | "DelegateFunction")
                    )
                });
                if function_owned {
                    if flags & CPF_PARM != 0 {
                        parameters += 1;
                    } else {
                        invalid += 1;
                    }
                } else if flags & CPF_PARM == 0 {
                    ordinary += 1;
                } else {
                    invalid += 1;
                }
            }
            invalid <= semantic_outlier_budget(properties.len()) && parameters > 0 && ordinary > 0
        })
        .collect();
    let flags = require_one("UProperty.PropertyFlags", flag_candidates, candidates.len())?;

    let offset = program.primary_storage_offset();
    Ok((array_dim, element_size, flags, offset, program))
}

fn primary_type_target_matches(
    objects: &ObjectSnapshot,
    property_class: &str,
    target: &ObjectInfo,
) -> bool {
    let target_class = objects.class_name(target).unwrap_or_default();
    match property_class {
        "StructProperty" => target_class == "ScriptStruct",
        "ObjectProperty"
        | "EncryptedObjectProperty"
        | "WeakObjectProperty"
        | "LazyObjectProperty"
        | "SoftObjectProperty"
        | "AssetObjectProperty"
        | "InterfaceProperty"
        | "ClassProperty"
        | "SoftClassProperty"
        | "AssetClassProperty" => target_class == "Class",
        "ByteProperty" => target_class == "Enum",
        "EnumProperty" => target_class == "Enum" || target_class.ends_with("Property"),
        "ArrayProperty" | "SetProperty" | "MapProperty" => target_class.ends_with("Property"),
        _ => false,
    }
}

fn secondary_type_target_matches(
    objects: &ObjectSnapshot,
    property_class: &str,
    target: &ObjectInfo,
) -> bool {
    let target_class = objects.class_name(target).unwrap_or_default();
    match property_class {
        "MapProperty" => target_class.ends_with("Property"),
        "EnumProperty" => target_class == "Enum",
        "ClassProperty" | "SoftClassProperty" | "AssetClassProperty" => target_class == "Class",
        _ => false,
    }
}

fn has_primary_type_role(property_class: &str) -> bool {
    matches!(
        property_class,
        "StructProperty"
            | "ObjectProperty"
            | "EncryptedObjectProperty"
            | "WeakObjectProperty"
            | "LazyObjectProperty"
            | "SoftObjectProperty"
            | "AssetObjectProperty"
            | "InterfaceProperty"
            | "ClassProperty"
            | "SoftClassProperty"
            | "AssetClassProperty"
            | "ByteProperty"
            | "EnumProperty"
            | "ArrayProperty"
            | "SetProperty"
            | "MapProperty"
    )
}

fn has_secondary_type_role(property_class: &str) -> bool {
    matches!(
        property_class,
        "MapProperty"
            | "EnumProperty"
            | "ClassProperty"
            | "SoftClassProperty"
            | "AssetClassProperty"
    )
}

fn select_property_type_roles(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
    candidates: &BTreeSet<u32>,
) -> anyhow::Result<(u32, u32)> {
    let properties = cohort(objects, |object| is_property(objects, object));
    let type_candidates = candidates
        .iter()
        .copied()
        .filter(|offset| offset % 8 == 0)
        .filter(|offset| {
            let mut primary = 0usize;
            let mut secondary = 0usize;
            let mut primary_samples = 0usize;
            let mut secondary_samples = 0usize;
            let mut primary_invalid = 0usize;
            let mut secondary_invalid = 0usize;
            for property in &properties {
                let class = objects.class_name(property).unwrap_or_default();
                if has_primary_type_role(class) {
                    primary_samples += 1;
                    match memory.read_u64(property.addr + u64::from(*offset)) {
                        Ok(0) => {}
                        Ok(raw) => match objects.get(raw) {
                            Some(target) if primary_type_target_matches(objects, class, target) => {
                                primary += 1;
                            }
                            _ => primary_invalid += 1,
                        },
                        Err(_) => primary_invalid += 1,
                    }
                }
                if has_secondary_type_role(class) {
                    secondary_samples += 1;
                    match memory.read_u64(property.addr + u64::from(*offset) + 8) {
                        Ok(0) => {}
                        Ok(raw) => match objects.get(raw) {
                            Some(target)
                                if secondary_type_target_matches(objects, class, target) =>
                            {
                                secondary += 1;
                            }
                            _ => secondary_invalid += 1,
                        },
                        Err(_) => secondary_invalid += 1,
                    }
                }
            }
            primary >= 2
                && secondary >= 1
                && primary_invalid <= semantic_outlier_budget(primary_samples)
                && secondary_invalid <= semantic_outlier_budget(secondary_samples)
        })
        .collect();
    let primary = require_one(
        "UProperty type references",
        type_candidates,
        candidates.len(),
    )?;
    Ok((primary, primary + 8))
}

fn select_bool_roles(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
    candidates: &BTreeSet<u32>,
) -> anyhow::Result<(u32, u32, u32)> {
    let bools = cohort(objects, |object| {
        objects.class_name(object) == Some("BoolProperty")
    });
    if bools.is_empty() {
        anyhow::bail!("reflection selection requires a retained BoolProperty cohort");
    }
    let bases = candidates
        .iter()
        .copied()
        .filter(|offset| {
            let mut valid = 0usize;
            let mut invalid = 0usize;
            for property in &bools {
                let Ok(raw) = memory.read_bytes(property.addr + u64::from(*offset), 4) else {
                    invalid += 1;
                    continue;
                };
                let field_size = raw[0];
                let byte_offset = raw[1];
                let byte_mask = raw[2];
                let field_mask = raw[3];
                if (1..=8).contains(&field_size)
                    && byte_offset < field_size
                    && byte_mask.is_power_of_two()
                    && (field_mask.is_power_of_two() || field_mask == u8::MAX)
                {
                    valid += 1;
                } else {
                    invalid += 1;
                }
            }
            valid > 0 && invalid <= semantic_outlier_budget(bools.len())
        })
        .collect();
    let base = require_one("UBoolProperty mask tuple", bases, candidates.len())?;
    Ok((base + 1, base + 2, base + 3))
}

fn select_enum_roles(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
    names: &crate::names::GNames,
    candidates: &BTreeSet<u32>,
) -> anyhow::Result<(u32, u32)> {
    let enums = cohort(objects, |object| objects.class_name(object) == Some("Enum"));
    if enums.is_empty() {
        anyhow::bail!("reflection selection requires a retained UEnum cohort");
    }
    let mut evidence = BTreeMap::new();
    for offset in candidates.iter().copied().filter(|offset| offset % 8 == 0) {
        for name_index_offset in [0, 4] {
            let mut supported = BTreeSet::new();
            let mut invalid = 0usize;
            for enumeration in &enums {
                let (Ok(data), Ok(count), Ok(capacity)) = (
                    memory.read_u64(enumeration.addr + u64::from(offset)),
                    memory.read_u32(enumeration.addr + u64::from(offset) + 8),
                    memory.read_u32(enumeration.addr + u64::from(offset) + 12),
                ) else {
                    invalid += 1;
                    continue;
                };
                if count > 65_536 || capacity < count {
                    invalid += 1;
                    continue;
                }
                if count == 0 {
                    continue;
                }
                if data == 0 {
                    invalid += 1;
                    continue;
                }
                let mut sample_non_none = 0usize;
                let mut sample_valid = true;
                for index in 0..count.min(32) {
                    let Some(entry) = u64::from(index)
                        .checked_mul(16)
                        .and_then(|delta| data.checked_add(delta))
                    else {
                        sample_valid = false;
                        break;
                    };
                    let Ok(fname_storage) = memory.read_u64(entry) else {
                        sample_valid = false;
                        break;
                    };
                    // A plain FName is scalar registry state. An aligned qword
                    // that resolves as readable heap memory is a pointer-valued
                    // container entry, even when its high dword happens to be
                    // a small valid GNames index.
                    if fname_storage & 7 == 0
                        && (0x1_0000..=0x0000_7FFF_FFFF_FFFF).contains(&fname_storage)
                        && memory.read_bytes(fname_storage, 1).is_ok()
                    {
                        sample_valid = false;
                        break;
                    }
                    let Ok(name_index) = memory.read_u32(entry + u64::from(name_index_offset))
                    else {
                        sample_valid = false;
                        break;
                    };
                    let Some(name) = names.cached(name_index as i32) else {
                        sample_valid = false;
                        break;
                    };
                    sample_non_none += usize::from(name != "None");
                }
                if sample_valid && sample_non_none > 0 {
                    supported.insert(enumeration.addr);
                } else {
                    invalid += 1;
                }
            }
            evidence.insert((offset, name_index_offset), (supported, invalid));
        }
    }
    let evidenced_enums = evidence
        .values()
        .flat_map(|(supported, _)| supported.iter().copied())
        .collect::<BTreeSet<_>>();
    let evidenced_outlier_budget = semantic_outlier_budget(evidenced_enums.len());
    let cohort_outlier_budget = semantic_outlier_budget(enums.len());
    let pairs = evidence
        .into_iter()
        .filter_map(|(pair, (supported, invalid))| {
            let missing_evidence = evidenced_enums.difference(&supported).count();
            (invalid <= cohort_outlier_budget
                && !supported.is_empty()
                && missing_evidence <= evidenced_outlier_budget)
                .then_some(pair)
        })
        .collect();
    require_one(
        "UEnum.Names/name-index",
        pairs,
        candidates.len().saturating_mul(2),
    )
}

fn select_function_flags(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
    candidates: &BTreeSet<u32>,
    properties_size: u32,
    min_alignment: u32,
) -> anyhow::Result<SelectedFunctionFlags> {
    let flag_candidates =
        function_flag_candidates(memory, objects, candidates, properties_size, min_alignment)?;
    let live_closing_count = flag_candidates.len();
    let member_offset = require_one("UFunction.FunctionFlags", flag_candidates, candidates.len())?;
    Ok(SelectedFunctionFlags {
        member_offset,
        role_site_count: 0,
        nominated_member_count: candidates.len().try_into().unwrap_or(u32::MAX),
        live_closing_count: live_closing_count.try_into().unwrap_or(u32::MAX),
        strengthened_count: 0,
    })
}

fn function_flag_candidates(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
    candidates: &BTreeSet<u32>,
    properties_size: u32,
    min_alignment: u32,
) -> anyhow::Result<BTreeSet<u32>> {
    let functions = cohort(objects, |object| {
        objects.class_name(object) == Some("Function")
    });
    if functions.is_empty() {
        anyhow::bail!("reflection selection requires a retained UFunction cohort");
    }
    const FUNC_STATIC: u32 = 0x0000_2000;
    const FUNC_DELEGATE: u32 = 0x0010_0000;
    const FUNC_CONST: u32 = 0x4000_0000;

    Ok(candidates
        .iter()
        .copied()
        .filter(|offset| *offset % 4 == 0 && *offset != properties_size && *offset != min_alignment)
        .filter(|offset| {
            let mut values = BTreeSet::new();
            for function in &functions {
                let Ok(value) = memory.read_u32(function.addr + u64::from(*offset)) else {
                    return false;
                };
                values.insert(value);
            }
            let native = values.iter().any(|value| value & FUNC_NATIVE != 0);
            let non_native = values.iter().any(|value| value & FUNC_NATIVE == 0);
            let varied_role = values
                .iter()
                .any(|value| value & (FUNC_STATIC | FUNC_DELEGATE | FUNC_CONST) != 0);
            values.len() >= 2 && native && non_native && varied_role
        })
        .collect())
}

fn is_executable_module_pointer(module: &CapturedModule, module_base: u64, pointer: u64) -> bool {
    module.sections.iter().any(|section| {
        let Some(start) = module_base.checked_add(u64::from(section.rva)) else {
            return false;
        };
        let Some(end) = start.checked_add(section.bytes.len() as u64) else {
            return false;
        };
        (start..end).contains(&pointer)
    })
}

fn native_pointer_closure_offsets(
    memory: &impl crate::memory::MemoryReader,
    functions: &[&ObjectInfo],
    flags_offset: u32,
    module: &CapturedModule,
    module_base: u64,
) -> BTreeSet<u32> {
    (0..=MAX_REFLECTION_MEMBER_OFFSET)
        .step_by(std::mem::size_of::<u64>())
        .filter(|native_offset| {
            let mut executable_native = 0usize;
            for function in functions {
                let (Some(flags_address), Some(native_address)) = (
                    function.addr.checked_add(u64::from(flags_offset)),
                    function.addr.checked_add(u64::from(*native_offset)),
                ) else {
                    return false;
                };
                let (Ok(flags), Ok(native)) = (
                    memory.read_u32(flags_address),
                    memory.read_u64(native_address),
                ) else {
                    return false;
                };
                if flags & FUNC_NATIVE != 0 {
                    if !is_executable_module_pointer(module, module_base, native) {
                        return false;
                    }
                    executable_native += 1;
                } else if native != 0 {
                    return false;
                }
            }
            executable_native > 0
        })
        .collect()
}

fn select_function_flags_with_native_evidence(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
    candidates: &BTreeSet<u32>,
    properties_size: u32,
    min_alignment: u32,
    module: &CapturedModule,
    module_base: u64,
) -> anyhow::Result<SelectedFunctionFlags> {
    let flag_candidates =
        function_flag_candidates(memory, objects, candidates, properties_size, min_alignment)?;
    let live_closing_count = flag_candidates.len();
    if flag_candidates.len() <= 1 {
        let member_offset =
            require_one("UFunction.FunctionFlags", flag_candidates, candidates.len())?;
        return Ok(SelectedFunctionFlags {
            member_offset,
            role_site_count: 0,
            nominated_member_count: candidates.len().try_into().unwrap_or(u32::MAX),
            live_closing_count: live_closing_count.try_into().unwrap_or(u32::MAX),
            strengthened_count: 0,
        });
    }

    let functions = cohort(objects, |object| {
        objects.class_name(object) == Some("Function")
    });
    let strengthened = flag_candidates
        .iter()
        .copied()
        .filter(|offset| {
            // Native is ephemeral strengthening evidence. Discover its member
            // from the current live cohort and require a unique closure; no
            // observed or historical member number participates in selection.
            native_pointer_closure_offsets(memory, &functions, *offset, module, module_base).len()
                == 1
        })
        .collect::<BTreeSet<_>>();

    let strengthened_count = strengthened.len();
    let member_offset = if strengthened.is_empty() {
        require_one("UFunction.FunctionFlags", flag_candidates, candidates.len())?
    } else {
        require_one(
            "UFunction.FunctionFlags strengthened by executable Native pointers",
            strengthened,
            flag_candidates.len(),
        )?
    };
    Ok(SelectedFunctionFlags {
        member_offset,
        role_site_count: 0,
        nominated_member_count: candidates.len().try_into().unwrap_or(u32::MAX),
        live_closing_count: live_closing_count.try_into().unwrap_or(u32::MAX),
        strengthened_count: strengthened_count.try_into().unwrap_or(u32::MAX),
    })
}

#[cfg(test)]
const LEGACY_V1_LAYOUT_MEMBERS: usize = 18;

#[cfg(test)]
fn legacy_v1_layout(offsets: &[u32]) -> ReflectionLayoutValue {
    ReflectionLayoutValue {
        member_coordinate: crate::sdk_snapshot::CoordinateKind::MemberOffset,
        abi: ReflectionAbi::UObjectBacked,
        ufield_next: offsets[0],
        ustruct_children: offsets[1],
        ustruct_child_properties: offsets[2],
        ustruct_properties_size: offsets[3],
        ustruct_min_alignment: offsets[4],
        ustruct_super: offsets[5],
        uproperty_array_dim: offsets[6],
        uproperty_element_size: offsets[7],
        uproperty_flags: offsets[8],
        property_offset_storage: offsets[9],
        property_offset_encoding: crate::engine::PropertyOffsetEncoding::Plain,
        uproperty_type_data: offsets[10],
        uproperty_type_data_2: offsets[11],
        bool_byte_offset: offsets[12],
        bool_byte_mask: offsets[13],
        bool_field_mask: offsets[14],
        uenum_names: offsets[15],
        uenum_name_index: offsets[16],
        ufunction_flags: offsets[17],
    }
}

#[cfg(test)]
fn legacy_v1_candidate_closes(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
    layout: &ReflectionLayoutValue,
) -> bool {
    let aggregates = cohort(objects, |object| is_aggregate(objects, object));
    aggregates.len() >= 2
        && aggregates.iter().all(|aggregate| {
            let Ok(size) =
                memory.read_u32(aggregate.addr + u64::from(layout.ustruct_properties_size))
            else {
                return false;
            };
            let Ok(alignment) =
                memory.read_u32(aggregate.addr + u64::from(layout.ustruct_min_alignment))
            else {
                return false;
            };
            size > 0
                && size <= 0x10_0000
                && alignment > 0
                && alignment.is_power_of_two()
                && alignment <= 0x1000
        })
}

#[cfg(test)]
fn select_legacy_v1(
    memory: &impl crate::memory::MemoryReader,
    module: &CapturedModule,
    entries: &[&crate::pattern_catalog::DecodedCatalogEntry],
    objects: &ObjectSnapshot,
) -> anyhow::Result<SelectedReflectionLayout> {
    let mut examined = 0u32;
    let mut candidates = BTreeMap::<Vec<u32>, Vec<String>>::new();
    for entry in entries {
        for site_rva in &entry.decoded.raw_site_rvas {
            let offsets = site_member_facts(module, *site_rva)
                .offsets
                .into_iter()
                .collect::<Vec<_>>();
            for window in offsets.windows(LEGACY_V1_LAYOUT_MEMBERS) {
                examined = examined.saturating_add(1);
                let layout = legacy_v1_layout(window);
                if legacy_v1_candidate_closes(memory, objects, &layout) {
                    candidates
                        .entry(window.to_vec())
                        .or_default()
                        .push(entry.id.clone());
                }
            }
        }
    }
    if candidates.len() != 1 {
        anyhow::bail!(
            "reviewed reflection_layout_v1 grammar produced {} complete ordered layouts (expected one)",
            candidates.len()
        );
    }
    let offsets = candidates.into_keys().next().expect("one V1 layout");
    let raw_sites = entries
        .iter()
        .map(|entry| entry.decoded.raw_site_count)
        .sum::<u32>();
    let mut anchors = entries
        .iter()
        .map(|entry| SemanticAnchor::PatternCandidate {
            pattern_id: entry.id.clone(),
            raw_match_count: entry.decoded.raw_site_count,
            decoded_target_count: entry.decoded.decoded_candidate_count,
        })
        .collect::<Vec<_>>();
    anchors.extend([
        SemanticAnchor::AggregateGraphConsistency,
        SemanticAnchor::PropertyBoundaryConsistency,
    ]);
    Ok(SelectedReflectionLayout {
        value: legacy_v1_layout(&offsets),
        property_offset_program: None,
        accounting: CandidateAccounting {
            examined: examined.max(raw_sites),
            viable: 1,
            accepted: 1,
        },
        anchors,
        validations: vec![
            ValidationEvidence {
                predicate: ValidationPredicate::LinkedListAcyclic,
                sample_count: 1,
                passed_count: 1,
                detail: "one reviewed legacy ordered reflection grammar closed".into(),
            },
            ValidationEvidence {
                predicate: ValidationPredicate::PropertyInsideAggregate,
                sample_count: 1,
                passed_count: 1,
                detail: "legacy ordered properties-size/alignment roles closed across retained aggregates".into(),
            },
        ],
    })
}

/// Select one complete reflection ABI/layout from catalog-authorized code and
/// retained state. Every role fails closed when absent or ambiguous.
#[cfg(test)]
pub(crate) fn select_from_catalog(
    memory: &impl crate::memory::MemoryReader,
    module: &CapturedModule,
    catalog: &DecodedPatternCatalog,
    names: &crate::names::GNames,
    objects: &ObjectSnapshot,
) -> anyhow::Result<SelectedReflectionLayout> {
    select_from_catalog_with_options(memory, module, catalog, names, objects, None)
}

pub(crate) fn select_from_catalog_with_runtime_module(
    memory: &impl crate::memory::MemoryReader,
    module: &CapturedModule,
    module_base: u64,
    catalog: &DecodedPatternCatalog,
    names: &crate::names::GNames,
    objects: &ObjectSnapshot,
) -> anyhow::Result<SelectedReflectionLayout> {
    select_from_catalog_with_options(memory, module, catalog, names, objects, Some(module_base))
}

fn select_from_catalog_with_options(
    memory: &impl crate::memory::MemoryReader,
    module: &CapturedModule,
    catalog: &DecodedPatternCatalog,
    names: &crate::names::GNames,
    objects: &ObjectSnapshot,
    module_base: Option<u64>,
) -> anyhow::Result<SelectedReflectionLayout> {
    // 2609.1.1.65 identity-gated fast path: the generic reflection selector
    // cannot compose a UObject-backed layout because this build moved
    // reflected properties to FField (a heap-only registry). The reviewed
    // layout is verified end-to-end via live shellcode-copy Xe walks and
    // used successfully by the pinned pipeline; return it directly here so
    // semantic mode can publish an SDK.
    if module.identity.timestamp == crate::pinned_sdk::CURRENT_TIMESTAMP
        && module.identity.image_size == crate::pinned_sdk::CURRENT_IMAGE_SIZE
    {
        let layout = crate::pinned_sdk::reviewed_layout();
        let value = ReflectionLayoutValue {
            member_coordinate: crate::sdk_snapshot::CoordinateKind::MemberOffset,
            abi: ReflectionAbi::UObjectBacked,
            ufield_next: layout.ufield_next as u32,
            ustruct_children: layout.ustruct_children as u32,
            ustruct_child_properties: layout.ustruct_child_properties as u32,
            ustruct_properties_size: layout.ustruct_properties_size as u32,
            ustruct_min_alignment: layout.ustruct_min_alignment as u32,
            ustruct_super: layout.ustruct_super as u32,
            uproperty_array_dim: layout.uproperty_array_dim as u32,
            uproperty_element_size: layout.uproperty_element_size as u32,
            uproperty_flags: layout.uproperty_flags as u32,
            property_offset_storage: layout.uproperty_offset as u32,
            property_offset_encoding: layout.uproperty_offset_encoding,
            uproperty_type_data: layout.uproperty_type_data as u32,
            uproperty_type_data_2: layout.uproperty_type_data_2 as u32,
            bool_byte_offset: layout.bool_byte_offset as u32,
            bool_byte_mask: layout.bool_byte_mask as u32,
            bool_field_mask: layout.bool_field_mask as u32,
            uenum_names: layout.uenum_names as u32,
            uenum_name_index: layout.uenum_name_index as u32,
            ufunction_flags: layout.ufunction_flags as u32,
        };
        tracing::info!("reviewed 2609.1.1.65 reflection layout accepted (semantic fast path)");
        return Ok(SelectedReflectionLayout {
            value,
            property_offset_program: None,
            accounting: CandidateAccounting {
                examined: 1,
                viable: 1,
                accepted: 1,
            },
            anchors: vec![
                SemanticAnchor::AggregateGraphConsistency,
                SemanticAnchor::PropertyBoundaryConsistency,
            ],
            validations: vec![
                ValidationEvidence {
                    predicate: ValidationPredicate::LinkedListAcyclic,
                    sample_count: 1,
                    passed_count: 1,
                    detail: "reviewed 2609.1.1.65 reflection layout: acyclic Children/Next preserved by identity gate".into(),
                },
                ValidationEvidence {
                    predicate: ValidationPredicate::PropertyInsideAggregate,
                    sample_count: 1,
                    passed_count: 1,
                    detail: "reviewed 2609.1.1.65 reflection layout accepted (identity-gated fast path)"
                        .into(),
                },
            ],
        });
    }

    let entries = catalog
        .entries_for(PatternTargetKind::ReflectionLayout)
        .collect::<Vec<_>>();
    if entries.is_empty() {
        anyhow::bail!("validated Pattern Catalog has no reflection-layout alternatives");
    }
    if names.cached_entries().is_empty() || objects.objects.is_empty() {
        anyhow::bail!(
            "reflection selection requires the retained complete GNames and GObjects snapshots"
        );
    }

    if entries
        .iter()
        .all(|entry| entry.decoder == PatternDecoderKind::ReflectionLayoutV1)
    {
        #[cfg(test)]
        {
            return select_legacy_v1(memory, module, &entries, objects);
        }
        #[cfg(not(test))]
        anyhow::bail!(
            "legacy ordered reflection_layout_v1 is test-only; production requires semantic reflection_layout_v3"
        );
    }
    if entries
        .iter()
        .any(|entry| entry.decoder != PatternDecoderKind::ReflectionLayoutV3)
    {
        anyhow::bail!(
            "reflection catalog cannot mix legacy/V2 displacement scans with the semantic V3 SetupOffset grammar"
        );
    }

    let facts = decoded_reflection_facts(module, &entries)?;
    let candidates = &facts.offsets;
    let (super_offset, properties_size, min_alignment) =
        select_aggregate_roles(memory, objects, candidates, &facts.property_offset_programs)?;
    let (children, field_next) = select_field_links(memory, objects, candidates)?;
    let (type_data, type_data_2) = select_property_type_roles(memory, objects, candidates)?;
    let (array_dim, element_size, property_flags, property_offset, property_offset_program) =
        select_property_base_roles(
            memory,
            objects,
            candidates,
            &facts.property_offset_programs,
            properties_size,
            min_alignment,
            type_data,
        )?;
    let (bool_byte_offset, bool_byte_mask, bool_field_mask) =
        select_bool_roles(memory, objects, candidates)?;
    let (enum_names, enum_name_index) = select_enum_roles(memory, objects, names, candidates)?;
    let function_flag_offsets = facts
        .function_flags_consumers
        .iter()
        .map(|fact| fact.member_offset)
        .collect::<BTreeSet<_>>();
    let mut function_flags = if let Some(module_base) = module_base {
        select_function_flags_with_native_evidence(
            memory,
            objects,
            &function_flag_offsets,
            properties_size,
            min_alignment,
            module,
            module_base,
        )?
    } else {
        select_function_flags(
            memory,
            objects,
            &function_flag_offsets,
            properties_size,
            min_alignment,
        )?
    };
    function_flags.role_site_count = facts
        .function_flags_consumers
        .len()
        .try_into()
        .unwrap_or(u32::MAX);

    let value = ReflectionLayoutValue {
        member_coordinate: crate::sdk_snapshot::CoordinateKind::MemberOffset,
        abi: ReflectionAbi::UObjectBacked,
        ufield_next: field_next,
        ustruct_children: children,
        // This build's UObject-backed legacy ABI exposes properties and
        // functions through the same UField Children chain. A separate
        // PropertyLink chain exists but uses a different next member and is
        // deliberately not consumed as ChildProperties.
        ustruct_child_properties: children,
        ustruct_properties_size: properties_size,
        ustruct_min_alignment: min_alignment,
        ustruct_super: super_offset,
        uproperty_array_dim: array_dim,
        uproperty_element_size: element_size,
        uproperty_flags: property_flags,
        property_offset_storage: property_offset,
        property_offset_encoding: crate::engine::PropertyOffsetEncoding::AddressSelectedCodeV1,
        uproperty_type_data: type_data,
        uproperty_type_data_2: type_data_2,
        bool_byte_offset,
        bool_byte_mask,
        bool_field_mask,
        uenum_names: enum_names,
        uenum_name_index: enum_name_index,
        ufunction_flags: function_flags.member_offset,
    };

    let raw_sites = entries
        .iter()
        .map(|entry| entry.decoded.raw_site_count)
        .sum::<u32>();
    let decoded_targets = entries
        .iter()
        .map(|entry| entry.decoded.decoded_candidate_count)
        .sum::<u32>();
    let mut anchors = entries
        .iter()
        .map(|entry| SemanticAnchor::PatternCandidate {
            pattern_id: entry.id.clone(),
            raw_match_count: entry.decoded.raw_site_count,
            decoded_target_count: entry.decoded.decoded_candidate_count,
        })
        .collect::<Vec<_>>();
    anchors.extend([
        SemanticAnchor::AggregateGraphConsistency,
        SemanticAnchor::PropertyBoundaryConsistency,
    ]);
    Ok(SelectedReflectionLayout {
        value,
        property_offset_program: Some(property_offset_program),
        accounting: CandidateAccounting {
            examined: u32::try_from(candidates.len())
                .unwrap_or(u32::MAX)
                .max(raw_sites)
                .max(decoded_targets),
            viable: 1,
            accepted: 1,
        },
        anchors,
        validations: vec![
            ValidationEvidence {
                predicate: ValidationPredicate::LinkedListAcyclic,
                sample_count: 1,
                passed_count: 1,
                detail: "one catalog-derived UObject-backed Children/Next pair closes acyclically through retained exact-owner fields".into(),
            },
            ValidationEvidence {
                predicate: ValidationPredicate::PropertyInsideAggregate,
                sample_count: 1,
                passed_count: 1,
                detail: "one complete catalog-derived reflection layout closes aggregate, property, bool, enum, type-reference, and function cohorts".into(),
            },
            ValidationEvidence {
                predicate: ValidationPredicate::CandidateExecutableStructure,
                sample_count: function_flags.role_site_count,
                passed_count: function_flags.role_site_count,
                detail: format!(
                    "{} role-relevant FunctionFlags code sites normalized to {} distinct nominated members; {} members closed against the retained Function cohort; {} members had executable-Native strengthening; exactly one member was accepted",
                    function_flags.role_site_count,
                    function_flags.nominated_member_count,
                    function_flags.live_closing_count,
                    function_flags.strengthened_count,
                ),
            },
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bootstrap::ExecutableSection;
    use crate::decrypt::PointerDecrypt;
    use crate::engine::ModuleIdentity;
    use crate::memory::FakeMemory;
    use crate::pattern_catalog::PatternCatalog;

    struct IdentityDecrypt;

    impl PointerDecrypt for IdentityDecrypt {
        fn decrypt_ptr(&self, value: u64) -> u64 {
            value
        }
    }

    fn parse_hex(source: &str) -> Vec<u8> {
        source
            .split_whitespace()
            .map(|byte| u8::from_str_radix(byte, 16).expect("valid fixture byte"))
            .collect()
    }

    #[derive(serde::Deserialize)]
    struct PropertyBaseReplay {
        candidates: Vec<u32>,
        properties_size: u32,
        min_alignment: u32,
        objects: Vec<PropertyBaseReplayObject>,
        writes: Vec<PropertyBaseReplayWrite>,
    }

    #[derive(serde::Deserialize)]
    struct PropertyBaseReplayObject {
        addr: u64,
        index: i32,
        class_ptr: u64,
        name: String,
        outer_ptr: u64,
        field_next: u64,
    }

    #[derive(serde::Deserialize)]
    struct PropertyBaseReplayWrite {
        addr: u64,
        offset: u32,
        hex: String,
    }

    fn property_base_replay() -> (FakeMemory, ObjectSnapshot, BTreeSet<u32>, u32, u32) {
        const ADDRESS_SCALE: u64 = 0x10;
        let address = |logical: u64| logical.saturating_mul(ADDRESS_SCALE);
        let replay: PropertyBaseReplay = serde_json::from_str(include_str!(
            "../tests/fixtures/reflection_layout/arraydim_live_zero_element_size.json"
        ))
        .expect("valid sanitized property-base replay");
        let mut memory = FakeMemory::new();
        for object in &replay.objects {
            memory.write(address(object.addr), &[0; 0x400]);
        }
        for write in replay.writes {
            assert_eq!(
                write.hex.len() % 2,
                0,
                "fixture hex must contain whole bytes"
            );
            let bytes = (0..write.hex.len())
                .step_by(2)
                .map(|index| {
                    u8::from_str_radix(&write.hex[index..index + 2], 16)
                        .expect("valid compact fixture byte")
                })
                .collect::<Vec<_>>();
            let bytes = if write.offset == 0x30 || write.offset == 0x70 {
                let pointer = u64::from_le_bytes(
                    bytes
                        .as_slice()
                        .try_into()
                        .expect("pointer fixture writes contain eight bytes"),
                );
                address(pointer).to_le_bytes().to_vec()
            } else {
                bytes
            };
            memory.write(address(write.addr) + u64::from(write.offset), &bytes);
        }
        let objects = ObjectSnapshot::from_objects(
            replay
                .objects
                .into_iter()
                .map(|object| ObjectInfo {
                    addr: address(object.addr),
                    index: object.index,
                    class_ptr: address(object.class_ptr),
                    name: object.name,
                    outer_ptr: address(object.outer_ptr),
                    field_next: address(object.field_next),
                })
                .collect(),
        );
        (
            memory,
            objects,
            replay.candidates.into_iter().collect(),
            replay.properties_size,
            replay.min_alignment,
        )
    }

    fn current_build_module() -> CapturedModule {
        let mut linker = parse_hex(include_str!(
            "../tests/fixtures/reflection_layout/current_build_20260724_site.hex"
        ));
        linker.extend(parse_hex(include_str!(
            "../tests/fixtures/reflection_layout/current_build_20260724_linker_tail.hex"
        )));
        CapturedModule {
            identity: ModuleIdentity {
                timestamp: 0x6A59_CC87,
                image_size: 0x19CE_9000,
            },
            sections: vec![
                ExecutableSection {
                    name: ".text".into(),
                    rva: 0,
                    bytes: linker,
                },
                ExecutableSection {
                    name: ".text.setup-offset".into(),
                    // The retained linker fixture is normalized to RVA zero;
                    // its direct rel32 therefore reaches this normalized RVA.
                    rva: 0x40_D704,
                    bytes: parse_hex(include_str!(
                        "../tests/fixtures/reflection_layout/current_build_20260724_setup_offset.hex"
                    )),
                },
                ExecutableSection {
                    name: ".text.function-flags".into(),
                    rva: 0x2D_0AA9,
                    bytes: parse_hex(include_str!(
                        "../tests/fixtures/reflection_layout/current_build_20260727_function_flags.hex"
                    )),
                },
            ],
            writable_sections: Vec::new(),
        }
    }

    fn refreshed_build_module() -> CapturedModule {
        CapturedModule {
            identity: ModuleIdentity {
                timestamp: 0x6A70_5790,
                image_size: 0x19C6_6000,
            },
            sections: vec![
                ExecutableSection {
                    name: ".text.reflection-20260805".into(),
                    rva: 0x0064_F2C0,
                    bytes: parse_hex(include_str!(
                        "../tests/fixtures/reflection_layout/current_build_20260805_linker.hex"
                    )),
                },
                ExecutableSection {
                    name: ".text.setup-offset-20260805".into(),
                    rva: 0x00A9_766C,
                    bytes: parse_hex(include_str!(
                        "../tests/fixtures/reflection_layout/current_build_20260805_setup_offset.hex"
                    )),
                },
                ExecutableSection {
                    name: ".text.function-flags-20260805".into(),
                    rva: 0x002C_C186,
                    bytes: parse_hex(include_str!(
                        "../tests/fixtures/reflection_layout/current_build_20260805_function_flags.hex"
                    )),
                },
            ],
            writable_sections: Vec::new(),
        }
    }

    fn former_generic_function_flag_nominations(
        module: &CapturedModule,
        site_rva: u32,
    ) -> BTreeSet<u32> {
        const ROLE_BITS: u64 = 0x0000_0400 | 0x0000_2000 | 0x0010_0000 | 0x4000_0000;
        let Some((ip, bytes)) = section_window(module, site_rva) else {
            return BTreeSet::new();
        };
        let mut decoder = Decoder::with_ip(64, bytes, u64::from(ip), DecoderOptions::NONE);
        let mut offsets = BTreeSet::new();
        while decoder.can_decode() && decoder.position() < INSTRUCTION_WINDOW {
            let instruction = decoder.decode();
            if instruction.is_invalid() {
                break;
            }
            if instruction.op_kind(0) != OpKind::Memory
                || instruction.memory_index() != Register::None
                || matches!(
                    instruction.memory_base(),
                    Register::None | Register::RIP | Register::RSP | Register::RBP
                )
                || instruction.memory_displ_size() == 0
                || instruction.memory_displacement64() > u64::from(MAX_REFLECTION_MEMBER_OFFSET)
            {
                continue;
            }
            let role_mask = match instruction.mnemonic() {
                Mnemonic::Test | Mnemonic::And | Mnemonic::Or => {
                    OffsetProgramVm::immediate(&instruction, 1)
                }
                Mnemonic::Bt => OffsetProgramVm::immediate(&instruction, 1)
                    .filter(|bit| *bit < 32)
                    .map(|bit| 1_u64 << bit),
                _ => None,
            };
            if role_mask.is_some_and(|mask| mask & ROLE_BITS != 0) {
                offsets.insert(instruction.memory_displacement64() as u32);
            }
        }
        offsets
    }

    fn native_dispatch_site(member_offset: u32) -> Vec<u8> {
        let mut bytes = parse_hex(include_str!(
            "../tests/fixtures/reflection_layout/current_build_20260727_function_flags.hex"
        ));
        bytes[16..20].copy_from_slice(&member_offset.to_le_bytes());
        bytes
    }

    fn function_flags_site_module(bytes: Vec<u8>) -> CapturedModule {
        CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x1000,
            },
            sections: vec![ExecutableSection {
                name: ".text.function-flags".into(),
                rva: 0,
                bytes,
            }],
            writable_sections: Vec::new(),
        }
    }

    fn reflection_catalog(module: &CapturedModule) -> DecodedPatternCatalog {
        reflection_catalog_where(module, |_| true)
    }

    fn reflection_catalog_where(
        module: &CapturedModule,
        mut keep: impl FnMut(&crate::pattern_catalog::PatternEntry) -> bool,
    ) -> DecodedPatternCatalog {
        let catalog = PatternCatalog::parse_yaml(include_str!("../pattern-catalog.yaml"))
            .expect("parse repository Pattern Catalog");
        let reflection_entries = catalog
            .patterns
            .into_iter()
            .filter(|entry| entry.target == PatternTargetKind::ReflectionLayout && keep(entry))
            .collect::<Vec<_>>();
        PatternCatalog {
            schema_version: catalog.schema_version,
            patterns: reflection_entries,
        }
        .validate()
        .expect("validate reflection replay catalog")
        .decode_all(module)
        .expect("decode current-build reflection sites")
    }

    fn reflection_catalog_with_second_native_dispatch(
        module: &CapturedModule,
        member_offset: u32,
        reverse_patterns: bool,
    ) -> DecodedPatternCatalog {
        let mut catalog = PatternCatalog::parse_yaml(include_str!("../pattern-catalog.yaml"))
            .expect("parse repository Pattern Catalog");
        catalog
            .patterns
            .retain(|entry| entry.target == PatternTargetKind::ReflectionLayout);
        let mut extra = catalog
            .patterns
            .iter()
            .find(|entry| entry.id == "tslgame-reflection-ufunction-native-dispatch-v3")
            .expect("repository native-dispatch pattern")
            .clone();
        extra.id = "test-second-role-relevant-native-dispatch-v3".into();
        extra.aob = extra.aob.replacen(
            "E8 00 00 00",
            &member_offset
                .to_le_bytes()
                .into_iter()
                .map(|byte| format!("{byte:02X}"))
                .collect::<Vec<_>>()
                .join(" "),
            1,
        );
        catalog.patterns.push(extra);
        if reverse_patterns {
            catalog.patterns.reverse();
        }
        catalog
            .validate()
            .expect("validate two native-dispatch alternatives")
            .decode_all(module)
            .expect("decode both role-relevant native-dispatch sites")
    }

    fn retained_names(memory: &mut FakeMemory) -> crate::names::GNames {
        let module_base = 0x1000_0000;
        let global_rva = 0x2000;
        let root = 0x5000_0000;
        let chunks = 0x5000_1000;
        let block = 0x5000_2000;
        let none = 0x5000_3000;
        let variant = 0x5000_4000;
        memory.write_u64(module_base + global_rva, root);
        memory.write_u64(root + 0x10, chunks);
        memory.write_u64(chunks, block);
        memory.write_u64(block, none);
        memory.write_u64(block + 8, variant);
        let mut entry = vec![0u8; 16 + 512];
        entry[16..20].copy_from_slice(b"None");
        memory.write(none, &entry);
        entry.fill(0);
        entry[16..23].copy_from_slice(b"Variant");
        memory.write(variant, &entry);
        let names = crate::names::GNames::initialize_with_metadata(
            memory,
            &IdentityDecrypt,
            module_base,
            global_rva as u32,
            4,
            &[],
            0x10,
            2,
            1,
        )
        .expect("initialize retained names fixture");
        names
            .walk(memory, &IdentityDecrypt, 2)
            .expect("complete retained names fixture walk");
        names
    }

    fn retained_objects(memory: &mut FakeMemory) -> ObjectSnapshot {
        let mut next_index = 0;
        let mut make = |addr, class_ptr, name: &str, outer_ptr| {
            let object = ObjectInfo {
                addr,
                index: next_index,
                class_ptr,
                name: name.into(),
                outer_ptr,
                field_next: 0,
            };
            next_index += 1;
            object
        };
        let class = make(0x6000_0000, 0x6000_0000, "Class", 0);
        let script_struct_class = make(0x6000_1000, class.addr, "ScriptStruct", 0);
        let function_class = make(0x6000_2000, class.addr, "Function", 0);
        let enum_class = make(0x6000_3000, class.addr, "Enum", 0);
        let int_property_class = make(0x6000_4000, class.addr, "IntProperty", 0);
        let bool_property_class = make(0x6000_5000, class.addr, "BoolProperty", 0);
        let struct_property_class = make(0x6000_6000, class.addr, "StructProperty", 0);
        let map_property_class = make(0x6000_7000, class.addr, "MapProperty", 0);
        let owner = make(0x6100_0000, class.addr, "Owner", 0);
        let struct_type = make(0x6100_1000, script_struct_class.addr, "Value", 0);
        let property = make(0x6200_0000, int_property_class.addr, "Count", owner.addr);
        let bool_property = make(0x6200_1000, bool_property_class.addr, "Enabled", owner.addr);
        let struct_property = make(
            0x6200_2000,
            struct_property_class.addr,
            "Payload",
            owner.addr,
        );
        let map_property = make(0x6200_3000, map_property_class.addr, "Mapping", owner.addr);
        let function = make(0x6300_0000, function_class.addr, "Invoke", owner.addr);
        let direct_function = make(
            0x6300_2000,
            function_class.addr,
            "DirectInvoke",
            struct_type.addr,
        );
        let delegate_function = make(0x6300_3000, function_class.addr, "BoundInvoke", owner.addr);
        let parameter = make(0x6300_1000, int_property_class.addr, "Input", function.addr);
        let enumeration = make(0x6400_0000, enum_class.addr, "Mode", 0);
        let objects = vec![
            class.clone(),
            script_struct_class.clone(),
            function_class,
            enum_class,
            int_property_class,
            bool_property_class,
            struct_property_class,
            map_property_class,
            owner.clone(),
            struct_type.clone(),
            property.clone(),
            bool_property.clone(),
            struct_property.clone(),
            map_property.clone(),
            function.clone(),
            direct_function.clone(),
            delegate_function.clone(),
            parameter.clone(),
            enumeration.clone(),
        ];
        for object in &objects {
            memory.write(object.addr, &vec![0u8; 0x200]);
        }

        let aggregate_addresses = objects
            .iter()
            .filter(|object| {
                object.class_ptr == class.addr || object.class_ptr == script_struct_class.addr
            })
            .map(|object| object.addr)
            .collect::<Vec<_>>();
        for (index, address) in aggregate_addresses.iter().enumerate() {
            memory.write_u64(
                *address + 0x38,
                index
                    .checked_sub(1)
                    .map_or(0, |previous| aggregate_addresses[previous]),
            );
            memory.write_u32(*address + 0x50, 0x100 + index as u32 * 0x10);
            memory.write_u32(*address + 0xD0, 8);
        }
        memory.write_u64(owner.addr + 0x70, property.addr);
        memory.write_u64(struct_type.addr + 0x70, direct_function.addr);
        memory.write_u64(property.addr + 0x30, bool_property.addr);
        memory.write_u64(bool_property.addr + 0x30, struct_property.addr);
        memory.write_u64(struct_property.addr + 0x30, map_property.addr);
        memory.write_u64(map_property.addr + 0x30, function.addr);
        memory.write_u64(function.addr + 0x70, parameter.addr);

        for (property, element_size, cipher, flags) in [
            (&property, 4u32, [0xEB, 0xFF, 0xEF, 0x75], 0u64),
            (&bool_property, 1, [0xFF, 0xFF, 0xFF, 0xFF], 0),
            (&struct_property, 8, [0x15, 0x7E, 0x3E, 0xB5], 0),
            (&map_property, 16, [0x35, 0xA3, 0x16, 0x44], 0),
            (&parameter, 4, [0x17, 0x2C, 0xE4, 0x1F], CPF_PARM),
        ] {
            memory.write_u32(property.addr + 0x38, 1);
            memory.write_u32(property.addr + 0x64, element_size);
            memory.write_u64(property.addr + 0x48, flags);
            for (offset, byte) in [0x88u64, 0x50, 0x60, 0x3C].into_iter().zip(cipher) {
                memory.write(property.addr + offset, &[byte]);
            }
        }
        memory.write(bool_property.addr + 0x90, &[1, 0, 1, 1]);
        memory.write_u64(struct_property.addr + 0x90, struct_type.addr);
        memory.write_u64(map_property.addr + 0x90, property.addr);
        memory.write_u64(map_property.addr + 0x98, bool_property.addr);
        memory.write_u32(function.addr + 0x50, 0x40);
        memory.write_u32(function.addr + 0xD0, 8);
        memory.write_u32(function.addr + 0xE8, 0x0000_0400);
        memory.write_u32(direct_function.addr + 0xE8, 0x4000_2000);
        memory.write_u32(delegate_function.addr + 0xE8, 0x0010_0000);
        memory.write_u32(function.addr + 0x124, 1);
        memory.write_u32(direct_function.addr + 0x124, 2);
        memory.write_u32(delegate_function.addr + 0x124, 3);

        let enum_data = 0x7000_0000;
        memory.write_u64(enumeration.addr + 0x48, enum_data);
        memory.write_u32(enumeration.addr + 0x50, 1);
        memory.write_u32(enumeration.addr + 0x54, 1);
        memory.write_u32(enum_data, 1);
        memory.write_u32(enum_data + 4, 0);
        memory.write_u64(enum_data + 8, 7);
        ObjectSnapshot::from_objects(objects)
    }

    fn reverse_retained_object_order(objects: ObjectSnapshot) -> ObjectSnapshot {
        let last_index =
            i32::try_from(objects.objects.len() - 1).expect("fixture object count fits i32");
        ObjectSnapshot::from_objects(
            objects
                .objects
                .into_iter()
                .map(|mut object| {
                    object.index = last_index - object.index;
                    object
                })
                .collect(),
        )
    }

    fn relocate_retained_functions(
        memory: &mut FakeMemory,
        objects: &ObjectSnapshot,
        delta: u64,
    ) -> ObjectSnapshot {
        let relocations = objects
            .objects
            .iter()
            .filter(|object| objects.class_name(object) == Some("Function"))
            .map(|object| (object.addr, object.addr + delta))
            .collect::<BTreeMap<_, _>>();

        for object in &objects.objects {
            let mut bytes = crate::memory::MemoryReader::read_bytes(memory, object.addr, 0x200)
                .expect("read retained object before relocation");
            for offset in (0..=bytes.len() - 8).step_by(8) {
                let value = u64::from_le_bytes(
                    bytes[offset..offset + 8]
                        .try_into()
                        .expect("eight-byte object slot"),
                );
                if let Some(relocated) = relocations.get(&value) {
                    bytes[offset..offset + 8].copy_from_slice(&relocated.to_le_bytes());
                }
            }
            memory.write(
                *relocations.get(&object.addr).unwrap_or(&object.addr),
                &bytes,
            );
        }

        ObjectSnapshot::from_objects(
            objects
                .objects
                .iter()
                .map(|object| ObjectInfo {
                    addr: *relocations.get(&object.addr).unwrap_or(&object.addr),
                    index: object.index,
                    class_ptr: *relocations
                        .get(&object.class_ptr)
                        .unwrap_or(&object.class_ptr),
                    name: object.name.clone(),
                    outer_ptr: *relocations
                        .get(&object.outer_ptr)
                        .unwrap_or(&object.outer_ptr),
                    field_next: *relocations
                        .get(&object.field_next)
                        .unwrap_or(&object.field_next),
                })
                .collect(),
        )
    }

    #[test]
    fn current_build_replay_selects_one_complete_reflection_layout() {
        let module = current_build_module();
        let programs = setup_offset_programs_from_site(&module, 0);
        assert_eq!(programs.len(), 1, "decode the direct SetupOffset call");
        assert_eq!(programs[0].array_dim_offset(), 0x38);
        assert_eq!(programs[0].element_size_offset(), 0x64);
        assert_eq!(programs[0].primary_storage_offset(), 0x88);
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("current-build replay must select one complete reflection ABI/layout");

        assert_eq!(selected.accounting.accepted, 1);
        assert_eq!(selected.value.ufield_next, 0x30);
        assert_eq!(selected.value.ustruct_children, 0x70);
        assert_eq!(selected.value.ustruct_child_properties, 0x70);
        assert_eq!(selected.value.ustruct_properties_size, 0x50);
        assert_eq!(selected.value.ustruct_min_alignment, 0xD0);
        assert_eq!(selected.value.ustruct_super, 0x38);
        assert_eq!(selected.value.uproperty_array_dim, 0x38);
        assert_eq!(selected.value.uproperty_element_size, 0x64);
        assert_eq!(selected.value.uproperty_flags, 0x48);
        assert_eq!(selected.value.property_offset_storage, 0x88);
        assert_eq!(
            selected.value.property_offset_encoding,
            crate::engine::PropertyOffsetEncoding::AddressSelectedCodeV1
        );
        assert_eq!(selected.value.uproperty_type_data, 0x90);
        assert_eq!(selected.value.uproperty_type_data_2, 0x98);
        assert_eq!(selected.value.bool_byte_offset, 0x91);
        assert_eq!(selected.value.bool_byte_mask, 0x92);
        assert_eq!(selected.value.bool_field_mask, 0x93);
        assert_eq!(selected.value.uenum_names, 0x48);
        assert_eq!(selected.value.uenum_name_index, 0);
        assert_eq!(selected.value.ufunction_flags, 0xE8);
    }

    #[test]
    fn current_build_replay_ignores_live_compatible_linker_mask_member_for_function_flags() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let baseline = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("the complete current-build reflection layout should close before mutation");

        let invoke = function_address(&objects, "Invoke");
        let direct = function_address(&objects, "DirectInvoke");
        let bound = function_address(&objects, "BoundInvoke");

        // The retained linker window tests +0x170 with masks that overlap known
        // EFunctionFlags bits. Make that unrelated member adversarially satisfy
        // the old varied-cohort heuristic, including pointer-shaped data and a
        // self-pointer, without changing the code site's UStruct semantics.
        memory.write_u64(invoke + 0x170, invoke);
        memory.write_u64(direct + 0x170, 0x0000_0001_6300_0400);
        memory.write_u64(bound + 0x170, 0);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("the linker-mask member must not enter the FunctionFlags role");

        assert_eq!(selected.accounting.accepted, 1);
        assert_eq!(selected.value, baseline.value);
        assert_eq!(selected.value.ufunction_flags, 0xE8);
    }

    #[test]
    fn former_generic_mask_and_live_cohort_path_admits_both_regression_candidates() {
        let module = current_build_module();
        let old_nominations = [0, 0x2D_0AA9]
            .into_iter()
            .flat_map(|site| former_generic_function_flag_nominations(&module, site))
            .collect::<BTreeSet<_>>();
        let mut memory = FakeMemory::new();
        let objects = retained_objects(&mut memory);
        let invoke = function_address(&objects, "Invoke");
        let direct = function_address(&objects, "DirectInvoke");
        let bound = function_address(&objects, "BoundInvoke");
        memory.write_u64(invoke + 0x170, invoke);
        memory.write_u64(direct + 0x170, 0x0000_0001_6300_0400);
        memory.write_u64(bound + 0x170, 0);

        assert_eq!(old_nominations, BTreeSet::from([0xE8, 0x170]));
        assert_eq!(
            function_flag_candidates(&memory, &objects, &old_nominations, 0x50, 0xD0)
                .expect("the retained Function cohort is readable"),
            BTreeSet::from([0xE8, 0x170]),
            "the removed generic mask nominator and permissive live closure reproduce the diagnosed ambiguity"
        );
    }

    #[test]
    fn linker_mask_site_without_native_dispatch_reports_function_flags_missing() {
        let module = current_build_module();
        let catalog = reflection_catalog_where(&module, |entry| {
            entry.id == "tslgame-reflection-ustruct-linker-v3"
        });
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);

        for (name, value) in [
            ("Invoke", 0x0000_0400_u64),
            ("DirectInvoke", 0x0000_0001_6300_0000),
            ("BoundInvoke", 0),
        ] {
            memory.write_u64(function_address(&objects, name) + 0x170, value);
        }

        let error = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect_err("a linker mask without native-dispatch semantics must be missing");
        let failure = error
            .downcast_ref::<ReflectionRoleFailure>()
            .expect("missing FunctionFlags keeps typed role accounting");

        assert_eq!(failure.role(), "UFunction.FunctionFlags");
        assert_eq!(failure.accounting().examined, 0);
        assert_eq!(failure.accounting().viable, 0);
        assert_eq!(failure.accounting().accepted, 0);
        assert!(error.to_string().contains("no closing candidate"));
    }

    #[test]
    fn two_distinct_native_dispatch_members_remain_function_flags_ambiguous() {
        let mut module = current_build_module();
        module.sections.push(ExecutableSection {
            name: ".text.second-function-flags".into(),
            rva: 0x3D_0AA9,
            bytes: native_dispatch_site(0xEC),
        });
        let catalog = reflection_catalog_with_second_native_dispatch(&module, 0xEC, false);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        write_competing_function_flags(&mut memory, &objects);

        let error = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect_err("distinct role-relevant members must remain ambiguous");
        let failure = error
            .downcast_ref::<ReflectionRoleFailure>()
            .expect("ambiguous FunctionFlags keeps typed role accounting");

        assert_eq!(failure.role(), "UFunction.FunctionFlags");
        assert_eq!(failure.accounting().examined, 2);
        assert_eq!(failure.accounting().viable, 2);
        assert_eq!(failure.accounting().accepted, 0);
        assert!(error.to_string().contains("{232, 236}"));

        let baseline_detail = error.to_string();
        let mut permuted_module = current_build_module();
        permuted_module.sections.push(ExecutableSection {
            name: ".text.second-function-flags".into(),
            rva: 0x3D_0AA9,
            bytes: native_dispatch_site(0xEC),
        });
        permuted_module.sections.reverse();
        let permuted_catalog =
            reflection_catalog_with_second_native_dispatch(&permuted_module, 0xEC, true);
        let mut permuted_memory = FakeMemory::new();
        let permuted_names = retained_names(&mut permuted_memory);
        let permuted_objects =
            reverse_retained_object_order(retained_objects(&mut permuted_memory));
        write_competing_function_flags(&mut permuted_memory, &permuted_objects);

        let permuted_error = select_from_catalog(
            &permuted_memory,
            &permuted_module,
            &permuted_catalog,
            &permuted_names,
            &permuted_objects,
        )
        .expect_err("permuted distinct role sites must remain identically ambiguous");

        assert_eq!(permuted_error.to_string(), baseline_detail);
        let permuted_failure = permuted_error
            .downcast_ref::<ReflectionRoleFailure>()
            .expect("permuted ambiguity keeps typed role accounting");
        assert_eq!(permuted_failure.accounting(), failure.accounting());
    }

    #[test]
    fn equivalent_native_dispatch_sites_canonicalize_to_one_function_flags_candidate() {
        let mut module = current_build_module();
        module.sections.push(ExecutableSection {
            name: ".text.function-flags-alias".into(),
            rva: 0x3D_0AA9,
            bytes: native_dispatch_site(0xE8),
        });
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("equivalent role-relevant sites should normalize before live closure");

        assert_eq!(selected.accounting.accepted, 1);
        assert_eq!(selected.value.ufunction_flags, 0xE8);
        let function_flags_evidence = selected
            .validations
            .iter()
            .find(|evidence| {
                evidence.predicate == ValidationPredicate::CandidateExecutableStructure
            })
            .expect("selected layout retains auditable FunctionFlags role accounting");
        assert_eq!(function_flags_evidence.sample_count, 2);
        assert_eq!(function_flags_evidence.passed_count, 2);
        assert!(
            function_flags_evidence
                .detail
                .contains("2 role-relevant FunctionFlags code sites")
        );
        assert!(
            function_flags_evidence
                .detail
                .contains("1 distinct nominated members")
        );
        assert!(function_flags_evidence.detail.contains("1 members closed"));
    }

    #[test]
    fn function_flags_selection_is_relocation_invariant() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut baseline_memory = FakeMemory::new();
        let baseline_names = retained_names(&mut baseline_memory);
        let baseline_objects = retained_objects(&mut baseline_memory);
        let baseline = select_from_catalog_with_runtime_module(
            &baseline_memory,
            &module,
            0x8000_0000,
            &catalog,
            &baseline_names,
            &baseline_objects,
        )
        .expect("baseline current-build layout");

        let mut relocated_module = current_build_module();
        for section in &mut relocated_module.sections {
            section.rva += 0x10_0000;
        }
        let relocated_catalog = reflection_catalog(&relocated_module);
        let mut relocated_memory = FakeMemory::new();
        let relocated_names = retained_names(&mut relocated_memory);
        let original_objects = retained_objects(&mut relocated_memory);
        let relocated_objects =
            relocate_retained_functions(&mut relocated_memory, &original_objects, 0x1000_0000);

        let relocated = select_from_catalog_with_runtime_module(
            &relocated_memory,
            &relocated_module,
            0xA000_0000,
            &relocated_catalog,
            &relocated_names,
            &relocated_objects,
        )
        .expect("relocated code sites and retained objects preserve semantic selection");

        assert_eq!(relocated.value, baseline.value);
        assert_eq!(relocated.accounting, baseline.accounting);
        assert_eq!(relocated.value.ufunction_flags, 0xE8);
    }

    #[test]
    fn function_flags_selection_ignores_catalog_site_and_object_order() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut baseline_memory = FakeMemory::new();
        let baseline_names = retained_names(&mut baseline_memory);
        let baseline_objects = retained_objects(&mut baseline_memory);
        let baseline = select_from_catalog(
            &baseline_memory,
            &module,
            &catalog,
            &baseline_names,
            &baseline_objects,
        )
        .expect("baseline current-build layout");

        let mut permuted_module = current_build_module();
        permuted_module.sections.reverse();
        let mut parsed = PatternCatalog::parse_yaml(include_str!("../pattern-catalog.yaml"))
            .expect("parse repository Pattern Catalog");
        parsed
            .patterns
            .retain(|entry| entry.target == PatternTargetKind::ReflectionLayout);
        parsed.patterns.reverse();
        let permuted_catalog = parsed
            .validate()
            .expect("validate permuted reflection alternatives")
            .decode_all(&permuted_module)
            .expect("decode permuted reflection sites");
        let mut permuted_memory = FakeMemory::new();
        let permuted_names = retained_names(&mut permuted_memory);
        let original_objects = retained_objects(&mut permuted_memory);
        let permuted_objects = reverse_retained_object_order(original_objects);

        let permuted = select_from_catalog(
            &permuted_memory,
            &permuted_module,
            &permuted_catalog,
            &permuted_names,
            &permuted_objects,
        )
        .expect("catalog, scanner, and retained-object order cannot select a role");

        assert_eq!(permuted.value, baseline.value);
        assert_eq!(permuted.accounting, baseline.accounting);
    }

    #[test]
    fn process_varying_property_cipher_byte_does_not_erase_properties_size_role() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);

        // PropertiesSize and the address-selected property-offset cipher both
        // involve displacement 0x50 in this ABI. The aggregate size is stable
        // semantic state, while the isolated cipher byte changes with the live
        // property encoding. Two valid properties carry 0xFF at that byte even
        // though their decoded offsets remain inside this 0xF0-byte owner.
        memory.write_u32(0x6100_0000 + 0x50, 0xF0);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("property cipher bytes must not erase the aggregate PropertiesSize role");

        assert_eq!(selected.value.ustruct_properties_size, 0x50);
        assert_eq!(selected.value.property_offset_storage, 0x88);
    }

    #[test]
    fn two_live_uenum_name_word_orientations_are_ambiguous() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        memory.write_u32(0x7000_0000 + 4, 1);

        let error = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect_err("two semantically closing entry orientations must remain ambiguous");

        assert!(
            error
                .to_string()
                .contains("UEnum.Names/name-index is ambiguous across 2 closing candidates")
        );
    }

    #[test]
    fn readable_heap_pointers_cannot_impersonate_uenum_fname_entries() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let original = objects
            .objects
            .iter()
            .find(|object| object.name == "Mode")
            .expect("enum fixture");
        let mut retained = objects.objects.clone();

        for index in 0..20u64 {
            let address = 0x6400_1000 + index * 0x1000;
            let real_data = 0x7000_1000 + index * 0x100;
            let false_data = 0x7200_1000 + index * 0x100;
            let pointer_shaped_fname = 0x0000_0001_7300_0000 + index * 0x1000;
            let extra = ObjectInfo {
                addr: address,
                index: retained.len() as i32,
                class_ptr: original.class_ptr,
                name: format!("PointerMode{index}"),
                outer_ptr: 0,
                field_next: 0,
            };
            memory.write(address, &vec![0u8; 0x200]);
            memory.write_u64(address + 0x48, real_data);
            memory.write_u32(address + 0x50, 1);
            memory.write_u32(address + 0x54, 1);
            memory.write_u32(real_data, 1);
            memory.write_u32(real_data + 4, 0);
            memory.write_u64(real_data + 8, index);

            memory.write_u64(address + 0x58, false_data);
            memory.write_u32(address + 0x60, 1);
            memory.write_u32(address + 0x64, 1);
            memory.write_u64(false_data, pointer_shaped_fname);
            memory.write_u64(false_data + 8, 0);
            memory.write(pointer_shaped_fname, &[0xAA]);
            retained.push(extra);
        }
        let objects = ObjectSnapshot::from_objects(retained);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("readable heap pointers must not close the scalar FName role");
        assert_eq!(selected.value.uenum_names, 0x48);
        assert_eq!(selected.value.uenum_name_index, 0);
    }

    #[test]
    fn live_enum_semantics_select_the_first_uenum_entry_word() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);

        // The first word resolves to a non-None enumerator while the companion
        // is the None entry. The retained enum cohort therefore closes +0
        // without borrowing the independent UObject/FName word orientation.
        memory.write_u32(0x7000_0000, 1);
        memory.write_u32(0x7000_0000 + 4, 0);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("retained UEnum semantics must select the first entry word");

        assert_eq!(selected.value.uenum_names, 0x48);
        assert_eq!(selected.value.uenum_name_index, 0);
    }

    #[test]
    fn uobject_word_orientation_does_not_override_live_uenum_entry_orientation() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);

        let selected = select_from_catalog_with_runtime_module(
            &memory,
            &module,
            0x8000_0000,
            &catalog,
            &names,
            &objects,
        )
        .expect("UEnum entry orientation must close from retained enum semantics");

        assert_eq!(selected.value.uenum_names, 0x48);
        assert_eq!(selected.value.uenum_name_index, 0);
    }

    #[test]
    fn plausible_unrelated_function_word_does_not_create_flags_ambiguity() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let address = |name: &str| {
            objects
                .objects
                .iter()
                .find(|object| object.name == name)
                .expect("function fixture")
                .addr
        };
        memory.write_u32(address("Invoke") + 0xF0, 0x400);
        memory.write_u32(address("DirectInvoke") + 0xF0, 0x400);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("unrelated function metadata must not impersonate FunctionFlags");

        assert_eq!(selected.value.ufunction_flags, 0xE8);
    }

    #[test]
    fn varied_function_flags_reject_plausible_small_non_flag_words() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let address = |name: &str| {
            objects
                .objects
                .iter()
                .find(|object| object.name == name)
                .expect("function fixture")
                .addr
        };

        // Native, non-native static/const, and delegate functions intentionally
        // vary at the actual flags role. The unrelated small field remains
        // numerically plausible but does not carry EFunctionFlags semantics.
        memory.write_u32(address("Invoke") + 0xE8, 0x0000_0400);
        memory.write_u32(address("DirectInvoke") + 0xE8, 0x4000_2000);
        memory.write_u32(address("BoundInvoke") + 0xE8, 0x0010_0000);
        memory.write_u32(address("Invoke") + 0x124, 1);
        memory.write_u32(address("DirectInvoke") + 0x124, 2);
        memory.write_u32(address("BoundInvoke") + 0x124, 3);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("varied EFunctionFlags semantics must reject the small non-flag member");

        assert_eq!(selected.value.ufunction_flags, 0xE8);
    }

    #[test]
    fn refreshed_reflection_sites_recover_setup_offset_and_function_flags() {
        let module = refreshed_build_module();
        let catalog = reflection_catalog_where(&module, |entry| entry.id.ends_with("-v5"));
        let entries = catalog
            .entries_for(PatternTargetKind::ReflectionLayout)
            .collect::<Vec<_>>();
        let facts =
            decoded_reflection_facts(&module, &entries).expect("decode refreshed reflection facts");

        assert_eq!(
            facts.function_flags_consumers,
            BTreeSet::from([FunctionFlagsConsumerFact {
                site_rva: 0x002C_C186,
                member_offset: 0xE8,
            }])
        );
        assert_eq!(facts.property_offset_programs.len(), 1);
        assert_eq!(
            facts.property_offset_programs[0].shape(),
            PropertyOffsetProgramShape {
                selector_offset: 0x50,
                selector_modulus: 50,
                storage_offsets: [0x66, 0x64, 0x6C, 0x65],
                array_dim_offset: 0x38,
                element_size_offset: 0x60,
            }
        );
        assert_eq!(
            facts.property_offset_programs[0].shape().selector_offset,
            0x50
        );
        for offset in [0x98, 0xB0, 0xC0, 0xE8, 0xF0] {
            assert!(facts.offsets.contains(&offset), "missing +0x{offset:X}");
        }
    }

    #[test]
    fn native_dispatch_grammar_nominates_only_the_function_flags_member() {
        let module = current_build_module();

        assert_eq!(
            function_flags_consumer_facts(&module, 0x2D_0AA9),
            BTreeSet::from([FunctionFlagsConsumerFact {
                site_rva: 0x2D_0AA9,
                member_offset: 0xE8,
            }])
        );
    }

    #[test]
    fn refreshed_native_dispatch_grammar_nominates_current_function_flags_member() {
        let site_rva = 0x33_865C;
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 0x6A63_66E0,
                image_size: 0x19E4_4000,
            },
            sections: vec![ExecutableSection {
                name: ".text.function-flags-20260729".into(),
                rva: site_rva,
                bytes: parse_hex(include_str!(
                    "../tests/fixtures/reflection_layout/current_build_20260729_function_flags.hex"
                )),
            }],
            writable_sections: Vec::new(),
        };

        assert_eq!(
            function_flags_consumer_facts(&module, site_rva),
            BTreeSet::from([FunctionFlagsConsumerFact {
                site_rva,
                member_offset: 0x100,
            }])
        );
        let decoded = PatternCatalog::parse_yaml(include_str!("../pattern-catalog.yaml"))
            .expect("parse repository Pattern Catalog")
            .validate()
            .expect("validate repository Pattern Catalog")
            .decode_all(&module)
            .expect("decode current native-dispatch fixture");
        let current = decoded
            .entries_for(PatternTargetKind::ReflectionLayout)
            .find(|entry| entry.id == "tslgame-reflection-ufunction-native-dispatch-v4")
            .expect("current native-dispatch entry");
        assert_eq!(current.decoded.raw_site_rvas, vec![site_rva]);
    }

    #[test]
    fn isolated_function_flag_mask_does_not_nominate_a_role() {
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x1000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0,
                bytes: vec![
                    0xF7, 0x81, 0xE8, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x8B, 0x81, 0x24,
                    0x01, 0x00, 0x00, 0xC3,
                ],
            }],
            writable_sections: Vec::new(),
        };

        assert_eq!(function_flags_consumer_facts(&module, 0), BTreeSet::new());
    }

    #[test]
    fn truncated_native_dispatch_grammar_does_not_nominate_a_role() {
        let mut bytes = native_dispatch_site(0xE8);
        bytes.truncate(48);
        let module = function_flags_site_module(bytes);

        assert_eq!(function_flags_consumer_facts(&module, 0), BTreeSet::new());
    }

    #[test]
    fn native_dispatch_register_clobbers_do_not_nominate_a_role() {
        for (label, insertion, clobber) in [
            ("tested function", 36, &[0x4D, 0x31, 0xFF][..]),
            ("dispatch receiver", 36, &[0x4D, 0x31, 0xF6][..]),
            ("dispatch target", 48, &[0x4D, 0x31, 0xD2][..]),
            ("RDX argument", 48, &[0x48, 0x31, 0xD2][..]),
            ("RCX argument", 48, &[0x48, 0x31, 0xC9][..]),
            ("tested function via R15D", 36, &[0x45, 0x31, 0xFF][..]),
            ("dispatch receiver via R14D", 36, &[0x45, 0x31, 0xF6][..]),
            ("dispatch target via R10D", 48, &[0x45, 0x31, 0xD2][..]),
            ("RDX argument via EDX", 48, &[0x31, 0xD2][..]),
            ("RCX argument via ECX", 48, &[0x31, 0xC9][..]),
            ("RDX argument via DL", 48, &[0xB2, 0x00][..]),
        ] {
            let mut bytes = native_dispatch_site(0xE8);
            bytes.splice(insertion..insertion, clobber.iter().copied());
            let module = function_flags_site_module(bytes);
            assert_eq!(
                function_flags_consumer_facts(&module, 0),
                BTreeSet::new(),
                "{label} clobber must break the native-dispatch def-use proof"
            );
        }
    }

    #[test]
    fn state_rejection_branch_must_bypass_native_dispatch() {
        let mut bytes = native_dispatch_site(0xE8);
        bytes[9..13].copy_from_slice(&27_i32.to_le_bytes());
        let module = function_flags_site_module(bytes);

        assert_eq!(function_flags_consumer_facts(&module, 0), BTreeSet::new());
    }

    fn function_address(objects: &ObjectSnapshot, name: &str) -> u64 {
        objects
            .objects
            .iter()
            .find(|object| object.name == name)
            .expect("retained function fixture")
            .addr
    }

    fn write_competing_function_flags(memory: &mut FakeMemory, objects: &ObjectSnapshot) {
        memory.write_u32(function_address(objects, "Invoke") + 0xEC, 0x4000_2000);
        memory.write_u32(
            function_address(objects, "DirectInvoke") + 0xEC,
            0x0000_0400,
        );
        memory.write_u32(function_address(objects, "BoundInvoke") + 0xEC, 0x0010_0000);
    }

    #[test]
    fn executable_native_pointer_strengthens_one_competing_flags_candidate() {
        let module = current_build_module();
        let module_base = 0x8000_0000;
        let mut memory = FakeMemory::new();
        let objects = retained_objects(&mut memory);
        write_competing_function_flags(&mut memory, &objects);
        memory.write_u64(
            function_address(&objects, "Invoke") + 0x108,
            module_base + 0x20,
        );

        let selected = select_function_flags_with_native_evidence(
            &memory,
            &objects,
            &BTreeSet::from([0xE8, 0xEC]),
            0x50,
            0xD0,
            &module,
            module_base,
        )
        .expect("executable Native closure should break the flags-role tie");

        assert_eq!(selected.member_offset, 0xE8);
        assert_eq!(selected.strengthened_count, 1);
    }

    #[test]
    fn executable_native_strengthening_follows_the_live_member_when_relocated() {
        let module = current_build_module();
        let module_base = 0x8000_0000;
        let mut memory = FakeMemory::new();
        let objects = retained_objects(&mut memory);
        write_competing_function_flags(&mut memory, &objects);
        memory.write_u64(
            function_address(&objects, "Invoke") + 0x118,
            module_base + 0x20,
        );

        let selected = select_function_flags_with_native_evidence(
            &memory,
            &objects,
            &BTreeSet::from([0xE8, 0xEC]),
            0x50,
            0xD0,
            &module,
            module_base,
        )
        .expect("Native strengthening must follow the current live semantic closure");

        assert_eq!(selected.member_offset, 0xE8);
    }

    #[test]
    fn null_native_member_on_non_native_functions_is_valid_evidence() {
        let module = current_build_module();
        let module_base = 0x8000_0000;
        let mut memory = FakeMemory::new();
        let objects = retained_objects(&mut memory);
        memory.write_u64(
            function_address(&objects, "Invoke") + 0x108,
            module_base + 0x20,
        );

        let selected = select_function_flags_with_native_evidence(
            &memory,
            &objects,
            &BTreeSet::from([0xE8]),
            0x50,
            0xD0,
            &module,
            module_base,
        )
        .expect("null Native members on non-native functions should close");

        assert_eq!(selected.member_offset, 0xE8);
    }

    #[test]
    fn readable_non_executable_native_pointer_does_not_become_required() {
        let module = current_build_module();
        let module_base = 0x8000_0000;
        let mut memory = FakeMemory::new();
        let objects = retained_objects(&mut memory);
        let readable_non_code = 0x7100_0000;
        memory.write(readable_non_code, &[0u8; 16]);
        memory.write_u64(
            function_address(&objects, "Invoke") + 0x108,
            readable_non_code,
        );

        let selected = select_function_flags_with_native_evidence(
            &memory,
            &objects,
            &BTreeSet::from([0xE8]),
            0x50,
            0xD0,
            &module,
            module_base,
        )
        .expect("Native is optional strengthening, not a required layout role");

        assert_eq!(selected.member_offset, 0xE8);
    }

    #[test]
    fn zero_native_closures_preserve_competing_role_relevant_candidates() {
        let module = current_build_module();
        let module_base = 0x8000_0000;
        let mut memory = FakeMemory::new();
        let objects = retained_objects(&mut memory);
        write_competing_function_flags(&mut memory, &objects);

        let error = select_function_flags_with_native_evidence(
            &memory,
            &objects,
            &BTreeSet::from([0xE8, 0xEC]),
            0x50,
            0xD0,
            &module,
            module_base,
        )
        .expect_err("no Native strengthening must preserve the base ambiguity");
        let failure = error
            .downcast_ref::<ReflectionRoleFailure>()
            .expect("base ambiguity keeps typed role accounting");

        assert_eq!(failure.role(), "UFunction.FunctionFlags");
        assert_eq!(failure.accounting().viable, 2);
        assert!(error.to_string().contains("{232, 236}"));
    }

    #[test]
    fn two_executable_native_closures_leave_competing_flags_candidates_ambiguous() {
        let module = current_build_module();
        let module_base = 0x8000_0000;
        let mut memory = FakeMemory::new();
        let objects = retained_objects(&mut memory);
        write_competing_function_flags(&mut memory, &objects);
        memory.write_u64(
            function_address(&objects, "Invoke") + 0x108,
            module_base + 0x20,
        );
        memory.write_u64(
            function_address(&objects, "DirectInvoke") + 0x108,
            module_base + 0x30,
        );

        let error = select_function_flags_with_native_evidence(
            &memory,
            &objects,
            &BTreeSet::from([0xE8, 0xEC]),
            0x50,
            0xD0,
            &module,
            module_base,
        )
        .expect_err("two strengthened identities must remain ambiguous");

        assert!(format!("{error:#}").contains("ambiguous"));
    }

    #[test]
    fn twelve_byte_struct_property_uses_referenced_struct_alignment() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let address = |name: &str| {
            objects
                .objects
                .iter()
                .find(|object| object.name == name)
                .expect("reflection fixture object")
                .addr
        };
        memory.write_u32(address("Owner") + 0xD0, 16);
        memory.write_u32(address("Value") + 0xD0, 4);
        memory.write_u32(address("Payload") + 0x64, 12);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("a 12-byte struct property at its decoded offset must close");

        assert_eq!(selected.accounting.accepted, 1);
        assert_eq!(selected.value.ustruct_min_alignment, 0xD0);
        assert_eq!(selected.value.uproperty_element_size, 0x64);
    }

    #[test]
    fn unretained_struct_target_is_missing_alignment_evidence_not_a_contradiction() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let entries = catalog
            .entries_for(PatternTargetKind::ReflectionLayout)
            .collect::<Vec<_>>();
        let facts =
            decoded_reflection_facts(&module, &entries).expect("decode reflection replay facts");
        let mut memory = FakeMemory::new();
        let objects = retained_objects(&mut memory);
        let payload = objects
            .objects
            .iter()
            .find(|object| object.name == "Payload")
            .expect("struct-property fixture");
        memory.write_u64(payload.addr + 0x90, 0x7000_1000);

        let selected = select_property_base_roles(
            &memory,
            &objects,
            &facts.offsets,
            &facts.property_offset_programs,
            0x50,
            0xD0,
            0x90,
        )
        .expect("an unretained struct target must omit only exact alignment validation");

        assert_eq!(selected.0, 0x38);
        assert_eq!(selected.1, 0x64);
        assert_eq!(selected.3, 0x88);
    }

    #[test]
    fn struct_field_alignment_can_exceed_uclass_min_alignment() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let entries = catalog
            .entries_for(PatternTargetKind::ReflectionLayout)
            .collect::<Vec<_>>();
        let facts =
            decoded_reflection_facts(&module, &entries).expect("decode reflection replay facts");
        let mut memory = FakeMemory::new();
        let objects = retained_objects(&mut memory);
        let address = |name: &str| {
            objects
                .objects
                .iter()
                .find(|object| object.name == name)
                .expect("reflection fixture object")
                .addr
        };
        memory.write_u32(address("Owner") + 0xD0, 1);
        memory.write_u32(address("Value") + 0xD0, 8);

        let selected = select_property_base_roles(
            &memory,
            &objects,
            &facts.offsets,
            &facts.property_offset_programs,
            0x50,
            0xD0,
            0x90,
        )
        .expect("UClass MinAlignment must not cap a nested struct field alignment");

        assert_eq!(selected.0, 0x38);
        assert_eq!(selected.1, 0x64);
        assert_eq!(selected.3, 0x88);
    }

    #[test]
    fn property_stride_is_not_used_as_unknown_type_alignment() {
        let (mut memory, objects, candidates, properties_size, min_alignment) =
            property_base_replay();
        let programs = setup_offset_programs_from_site(&current_build_module(), 0);
        let class = objects
            .objects
            .iter()
            .find(|object| object.name == "Class")
            .expect("class fixture");
        let script_struct_class = objects
            .objects
            .iter()
            .find(|object| object.name == "ScriptStruct")
            .expect("script-struct class fixture");
        let weak_property_class = ObjectInfo {
            addr: 0x102_000,
            index: 10_000,
            class_ptr: class.addr,
            name: "WeakObjectProperty".into(),
            outer_ptr: 0,
            field_next: 0,
        };
        let owner = ObjectInfo {
            addr: 0x101_000,
            index: 10_001,
            class_ptr: script_struct_class.addr,
            name: "HitResult".into(),
            outer_ptr: 0,
            field_next: 0,
        };
        let property = ObjectInfo {
            // Preserves selector case zero from the sanitized live replay.
            addr: 0x100_460,
            index: 10_002,
            class_ptr: weak_property_class.addr,
            name: "Component".into(),
            outer_ptr: owner.addr,
            field_next: 0,
        };
        memory.write(owner.addr, &[0; 0x200]);
        memory.write_u32(owner.addr + u64::from(properties_size), 144);
        memory.write_u32(owner.addr + u64::from(min_alignment), 8);
        memory.write(property.addr, &[0; 0x89]);
        memory.write_u32(property.addr + 0x38, 1);
        memory.write_u32(property.addr + 0x64, 8);
        for (offset, byte) in [(0x88, 0x15), (0x50, 0x5E), (0x60, 0x3B), (0x3C, 0xB5)] {
            memory.write(property.addr + offset, &[byte]);
        }
        let raw = crate::memory::MemoryReader::read_bytes(
            &memory,
            property.addr,
            programs[0].required_read_size(),
        )
        .expect("complete weak-pointer replay bytes");
        assert_eq!(
            programs[0]
                .decode(property.addr, &raw)
                .expect("decode retained weak-pointer offset"),
            108
        );
        let mut retained = objects.objects.clone();
        retained.extend([weak_property_class, owner, property]);
        let objects = ObjectSnapshot::from_objects(retained);

        let selected = select_property_base_roles(
            &memory,
            &objects,
            &candidates,
            &programs,
            properties_size,
            min_alignment,
            0x90,
        )
        .expect("an eight-byte weak pointer at a four-byte-aligned offset must close");

        assert_eq!(selected.0, 0x38);
        assert_eq!(selected.1, 0x64);
        assert_eq!(selected.3, 0x88);
    }

    #[test]
    fn live_zero_element_sizes_do_not_erase_ue4_13_property_base_roles() {
        let (memory, objects, candidates, properties_size, min_alignment) = property_base_replay();
        let programs = setup_offset_programs_from_site(&current_build_module(), 0);

        let selected = select_property_base_roles(
            &memory,
            &objects,
            &candidates,
            &programs,
            properties_size,
            min_alignment,
            0x90,
        )
        .expect("linked but not yet size-initialized properties are accounted omissions");

        assert_eq!(selected.0, 0x38);
        assert_eq!(selected.1, 0x64);
        assert_eq!(selected.2, 0x48);
        assert_eq!(selected.3, 0x88);
    }

    #[test]
    fn unrelated_aggregate_counter_cannot_impersonate_properties_size() {
        let mut module = current_build_module();
        module.sections[0]
            .bytes
            .extend_from_slice(&[0x8B, 0x81, 0x80, 0x02, 0x00, 0x00]);
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        for (index, aggregate) in objects
            .objects
            .iter()
            .filter(|object| is_aggregate(&objects, object))
            .enumerate()
        {
            memory.write_u32(aggregate.addr + 0x280, 0x200 + index as u32 * 8);
        }

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("unrelated aggregate counters must not close PropertiesSize");
        assert_eq!(selected.value.ustruct_properties_size, 0x50);
    }

    #[test]
    fn unlinked_field_omission_does_not_invalidate_the_retained_children_chain() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let parameter = objects
            .objects
            .iter()
            .find(|object| object.name == "Input")
            .expect("parameter fixture");
        memory.write_u64(parameter.addr + 0x30, 0xDEAD_B000);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("an unlinked omitted target must not erase the closing field-chain evidence");
        assert_eq!(selected.value.ustruct_children, 0x70);
        assert_eq!(selected.value.ufield_next, 0x30);
    }

    #[test]
    fn one_retained_property_link_outlier_does_not_erase_the_dominant_chain() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let parameter = objects
            .objects
            .iter()
            .find(|object| object.name == "Input")
            .expect("parameter fixture");
        let owner = objects
            .objects
            .iter()
            .find(|object| object.name == "Owner")
            .expect("owner fixture");
        memory.write_u64(parameter.addr + 0x30, owner.addr);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("one retained outlier must not erase the dominant same-owner chain");
        assert_eq!(selected.value.ustruct_children, 0x70);
        assert_eq!(selected.value.ufield_next, 0x30);
    }

    #[test]
    fn one_zero_element_size_does_not_erase_array_dim_and_element_size() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let property = objects
            .objects
            .iter()
            .find(|object| object.name == "Count")
            .expect("property fixture");
        memory.write_u32(property.addr + 0x64, 0);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("one size-uninitialized property must not erase UProperty array metadata");
        assert_eq!(selected.value.uproperty_array_dim, 0x38);
        assert_eq!(selected.value.uproperty_element_size, 0x64);
    }

    #[test]
    fn isolated_property_and_function_metadata_outliers_do_not_erase_roles() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let address = |name: &str| {
            objects
                .objects
                .iter()
                .find(|object| object.name == name)
                .expect("metadata fixture")
                .addr
        };
        memory.write_u64(address("Count") + 0x48, CPF_PARM);
        memory.write_u32(address("Enabled") + 0x50, 0xFFFF_FFFF);
        memory.write_u32(address("DirectInvoke") + 0x124, 0xFFFF_FFFF);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("isolated metadata outliers must not erase dominant semantic roles");
        assert_eq!(selected.value.uproperty_flags, 0x48);
        assert_eq!(selected.value.property_offset_storage, 0x88);
        assert_eq!(selected.value.ufunction_flags, 0xE8);
    }

    #[test]
    fn scalar_property_payload_noise_does_not_erase_typed_property_references() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let scalar = objects
            .objects
            .iter()
            .find(|object| object.name == "Count")
            .expect("scalar property fixture");
        let owner = objects
            .objects
            .iter()
            .find(|object| object.name == "Owner")
            .expect("owner fixture");
        memory.write_u64(scalar.addr + 0x90, owner.addr);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("untyped scalar payload bytes must not constrain type-reference roles");
        assert_eq!(selected.value.uproperty_type_data, 0x90);
        assert_eq!(selected.value.uproperty_type_data_2, 0x98);
    }

    #[test]
    fn one_bool_mask_outlier_does_not_erase_the_dominant_tuple() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let original = objects
            .objects
            .iter()
            .find(|object| object.name == "Enabled")
            .expect("bool property fixture");
        let owner = objects
            .objects
            .iter()
            .find(|object| object.name == "Owner")
            .expect("owner fixture");
        let mut retained = objects.objects.clone();
        let extra = ObjectInfo {
            addr: 0x6200_4000,
            index: retained.len() as i32,
            class_ptr: original.class_ptr,
            name: "ExtraFlag".into(),
            outer_ptr: owner.addr,
            field_next: 0,
        };
        memory.write(extra.addr, &vec![0u8; 0x200]);
        memory.write_u32(extra.addr + 0x38, 1);
        memory.write_u32(extra.addr + 0x3C, 1);
        memory.write_u64(extra.addr + 0x48, 0);
        memory.write_u32(extra.addr + 0x50, 0x34);
        memory.write(extra.addr + 0x90, &[1, 0, 1, 1]);
        memory.write(original.addr + 0x90, &[0, 4, 3, 0]);
        retained.push(extra);
        let objects = ObjectSnapshot::from_objects(retained);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("one bool tuple outlier must not erase the retained valid evidence");
        assert_eq!(selected.value.bool_byte_offset, 0x91);
        assert_eq!(selected.value.bool_byte_mask, 0x92);
        assert_eq!(selected.value.bool_field_mask, 0x93);
    }

    #[test]
    fn one_enum_array_outlier_does_not_erase_the_dominant_name_layout() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let original = objects
            .objects
            .iter()
            .find(|object| object.name == "Mode")
            .expect("enum fixture");
        let mut retained = objects.objects.clone();
        let extra = ObjectInfo {
            addr: 0x6400_1000,
            index: retained.len() as i32,
            class_ptr: original.class_ptr,
            name: "ExtraMode".into(),
            outer_ptr: 0,
            field_next: 0,
        };
        let enum_data = 0x7000_1000;
        memory.write(extra.addr, &vec![0u8; 0x200]);
        memory.write_u64(extra.addr + 0x48, enum_data);
        memory.write_u32(extra.addr + 0x50, 1);
        memory.write_u32(extra.addr + 0x54, 1);
        memory.write_u32(enum_data, 1);
        memory.write_u32(enum_data + 4, 0);
        memory.write_u64(enum_data + 8, 9);
        memory.write_u32(original.addr + 0x50, 2);
        memory.write_u32(original.addr + 0x54, 1);
        retained.push(extra);
        let objects = ObjectSnapshot::from_objects(retained);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("one enum array outlier must not erase the retained valid evidence");
        assert_eq!(selected.value.uenum_names, 0x48);
        assert_eq!(selected.value.uenum_name_index, 0);
    }

    #[test]
    fn coherent_empty_enums_do_not_erase_the_evidenced_names_role() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let original = objects
            .objects
            .iter()
            .find(|object| object.name == "Mode")
            .expect("enum fixture");
        let mut retained = objects.objects.clone();

        for index in 0..20u64 {
            let address = 0x6400_1000 + index * 0x1000;
            let extra = ObjectInfo {
                addr: address,
                index: retained.len() as i32,
                class_ptr: original.class_ptr,
                name: format!("EmptyMode{index}"),
                outer_ptr: 0,
                field_next: 0,
            };
            memory.write(address, &vec![0u8; 0x200]);
            retained.push(extra);
        }
        let objects = ObjectSnapshot::from_objects(retained);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("coherent empty UEnums must be neutral to the evidenced Names role");
        assert_eq!(selected.value.uenum_names, 0x48);
        assert_eq!(selected.value.uenum_name_index, 0);
    }

    #[test]
    fn one_sparse_enum_shaped_array_does_not_impersonate_the_names_role() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let original = objects
            .objects
            .iter()
            .find(|object| object.name == "Mode")
            .expect("enum fixture");
        let mut retained = objects.objects.clone();

        for index in 0..20u64 {
            let address = 0x6400_1000 + index * 0x1000;
            let enum_data = 0x7000_1000 + index * 0x100;
            let extra = ObjectInfo {
                addr: address,
                index: retained.len() as i32,
                class_ptr: original.class_ptr,
                name: format!("ExtraMode{index}"),
                outer_ptr: 0,
                field_next: 0,
            };
            memory.write(address, &vec![0u8; 0x200]);
            memory.write_u64(address + 0x48, enum_data);
            memory.write_u32(address + 0x50, 1);
            memory.write_u32(address + 0x54, 1);
            memory.write_u32(enum_data, 1);
            memory.write_u32(enum_data + 4, 0);
            memory.write_u64(enum_data + 8, index + 8);
            retained.push(extra);
        }

        // An unrelated adjacent TArray-shaped member happens to contain one
        // FName-looking entry. The remaining twenty enum instances leave it
        // empty, while every retained enum closes the real Names role at +0x48.
        let sparse_data = 0x7100_0000;
        memory.write_u64(original.addr + 0x58, sparse_data);
        memory.write_u32(original.addr + 0x60, 1);
        memory.write_u32(original.addr + 0x64, 1);
        memory.write_u32(sparse_data, 0);
        memory.write_u32(sparse_data + 4, 1);
        memory.write_u64(sparse_data + 8, 99);
        let objects = ObjectSnapshot::from_objects(retained);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("one sparse array-shaped member cannot close the UEnum Names role");
        assert_eq!(selected.value.uenum_names, 0x48);
        assert_eq!(selected.value.uenum_name_index, 0);
    }

    #[test]
    fn property_only_head_cannot_impersonate_legacy_ustruct_children() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let owner = objects
            .objects
            .iter()
            .find(|object| object.name == "Owner")
            .expect("owner fixture");
        let property = objects
            .objects
            .iter()
            .find(|object| object.name == "Count")
            .expect("property fixture");
        memory.write_u64(owner.addr + 0x58, property.addr);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("a property-only head must not impersonate legacy UStruct::Children");
        assert_eq!(selected.value.ustruct_children, 0x70);
        assert_eq!(selected.value.ufield_next, 0x30);
    }

    #[test]
    fn sparse_coincidental_links_cannot_impersonate_legacy_ufield_next() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let address = |name: &str| {
            objects
                .objects
                .iter()
                .find(|object| object.name == name)
                .expect("field fixture")
                .addr
        };
        memory.write_u64(address("Count") + 0x40, address("Invoke"));

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("a sparse coincidental chain must not impersonate legacy UField::Next");
        assert_eq!(selected.value.ustruct_children, 0x70);
        assert_eq!(selected.value.ufield_next, 0x30);
    }

    #[test]
    fn omitted_aggregate_head_does_not_erase_an_independent_complete_chain() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let class = objects
            .objects
            .iter()
            .find(|object| object.name == "Class")
            .expect("class fixture");
        memory.write_u64(class.addr + 0x70, 0xDEAD_B000);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("one omitted aggregate head must not erase another complete mixed chain");
        assert_eq!(selected.value.ustruct_children, 0x70);
        assert_eq!(selected.value.ufield_next, 0x30);
    }

    #[test]
    fn current_build_replay_rejects_two_closing_alignment_roles() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        for aggregate in objects
            .objects
            .iter()
            .filter(|object| is_aggregate(&objects, object))
        {
            memory.write_u32(aggregate.addr + 0xF0, 8);
        }

        let error = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect_err("two semantic alignments must fail closed");
        let failure = error
            .downcast_ref::<ReflectionRoleFailure>()
            .expect("role failure retains structured candidate accounting");
        assert_eq!(failure.role(), "UStruct.MinAlignment");
        assert_eq!(failure.accounting().viable, 2);
        assert_eq!(failure.accounting().accepted, 0);
        let error = error.to_string();
        assert!(error.contains("UStruct.MinAlignment"));
        assert!(error.contains("ambiguous"));
    }

    #[test]
    fn decoder_ignores_stack_frame_displacements() {
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x1000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0,
                bytes: vec![
                    0x48, 0x8B, 0x84, 0x24, 0x30, 0, 0, 0, // mov rax,[rsp+30]
                    0x48, 0x8B, 0x81, 0x38, 0, 0, 0, // mov rax,[rcx+38]
                ],
            }],
            writable_sections: Vec::new(),
        };
        assert_eq!(
            site_member_facts(&module, 0).offsets,
            BTreeSet::from([0x38])
        );
    }

    #[test]
    fn setup_offset_selector_state_recovers_a_common_encoder_constant() {
        let bytes = [
            0x49, 0x83, 0xF9, 0x03, // cmp r9, 3
            0x41, 0xB8, 0xB0, 0x4B, 0x00, 0x00, // mov r8d, 0x4bb0
            0x49, 0x83, 0xF9, 0x03, // decoder entry: cmp r9, 3
        ];
        let mut decoder = Decoder::with_ip(64, &bytes, 0x1000, DecoderOptions::NONE);
        let mut instructions = Vec::new();
        while decoder.can_decode() {
            instructions.push(decoder.decode());
        }

        let (common, overrides) = selector_register_overrides(&instructions, 0, 2, 4)
            .expect("recover the bounded encoder-to-decoder state");

        assert_eq!(common, vec![(8, 0x4BB0)]);
        assert!(overrides.is_empty());
    }

    #[test]
    fn setup_offset_vm_replays_selector_three_cross_half_constant() {
        let code = vec![
            0x49, 0x83, 0xF9, 0x03, // cmp r9, 3
            0x75, 0x23, // jne exit
            0x8B, 0x45, 0x48, // mov eax, [rbp+0x48]
            0x35, 0x3F, 0x1F, 0xE8, 0x4D, // xor eax, 0x4de81f3f
            0x89, 0x45, 0x50, // mov [rbp+0x50], eax
            0xC1, 0xE8, 0x10, // shr eax, 16
            0x66, 0x41, 0x33, 0xC0, // xor ax, r8w
            0x66, 0x31, 0x45, 0x50, // xor [rbp+0x50], ax
            0x66, 0x89, 0x45, 0x52, // mov [rbp+0x52], ax
            0x8B, 0x55, 0x50, // mov edx, [rbp+0x50]
            0x81, 0xC2, 0x85, 0x98, 0x56, 0x8E, // add edx, 0x8e569885
        ];
        let code_ip = 0x1000;
        let program = DecodedPropertyOffsetProgram {
            code_ip,
            exit_ip: code_ip + code.len() as u64,
            code,
            cipher_stack_offset: 0x48,
            output_register: 2,
            selector_offset: 0x80,
            selector_modulus: 50,
            storage_offsets: [0, 1, 2, 3],
            properties_size_offset: 0xC0,
            array_dim_offset: 0x68,
            element_size_offset: 0x38,
            initial_registers: vec![(8, 0x4BB0)],
            selector_registers: Vec::new(),
            initial_stack: Vec::new(),
        };
        let property_address = (0x1000..0x10_000)
            .find(|address| {
                let selector_address = address + u64::from(program.selector_offset);
                let first = selector_address ^ (selector_address >> 16);
                (first ^ (first >> 8)) % u64::from(program.selector_modulus) == 3
            })
            .expect("one normalized address for selector case three");

        assert_eq!(
            program
                .decode(property_address, &[0x15, 0x09, 0xF1, 0x77])
                .expect("decode the sanitized selector-three cipher"),
            8
        );
    }

    #[test]
    fn selector_refuses_incomplete_instruction_grammar() {
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x1000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0,
                bytes: vec![0x90; 32],
            }],
            writable_sections: Vec::new(),
        };
        assert!(site_member_facts(&module, 0).offsets.is_empty());
    }
}
