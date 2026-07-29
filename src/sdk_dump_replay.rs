//! Self-contained current-build SDK Dump outcome replay.
//!
//! Agent/operator command:
//! `cargo test sdk_dump_replay::command_scoped_driver_sdk_dump_replay -- --exact --nocapture`

use crate::bootstrap::{CapturedModule, ExecutableSection};
use crate::driver::{DriverMappingKind, DriverPagingEvidence, DriverPagingLevel};
use crate::engine::{EngineDefinition, TargetExtraction, Ue4Layout};
use crate::memory::{FakeMemory, MemoryReadOutcome, MemoryReadResult, MemoryReader, MemoryTuning};
use crate::sdk_snapshot::RequestedOutputs;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};
use std::thread::JoinHandle;

const MODULE_BASE: u64 = 0x1000_0000;
const GAME_VERSION: &str = "v2607.1.1.101";
const XE_DATA_RVA: u32 = 0x10CF_1828;
const GNAMES_RVA: u32 = 0x1293_7030;
const GOBJECTS_RVA: u32 = 0x1266_EF70;
const PRIMARY_XE_MASK: u64 = 0xA5A5_A5A5_A5A5_A5A5;
const SECONDARY_XE_MASK: u64 = 0x5A5A_5A5A_5A5A_5A5A;
const GNAMES_ROOT: u64 = 0x5000_0000;
const GNAMES_CHUNKS: u64 = 0x5000_1000;
const GNAMES_BLOCKS: u64 = 0x5001_0000;
const GNAMES_BLOCK_STRIDE: u64 = 0x0003_0000;
const GNAMES_ENTRIES: u64 = 0x5200_0000;
const CURRENT_BUILD_GNAMES_CHUNK_SIZE: u64 = 0x3F30;
const CURRENT_BUILD_GNAMES_ELEMENTS: usize = 1_145_997;
const CURRENT_BUILD_GNAMES_CHUNKS: usize = 71;
const GOBJECTS_ARRAY: u64 = 0x6000_0000;
const GOBJECTS_COUNT: usize = 125_862;
const GOBJECT_ITEM_SIZE: u64 = 0x18;
const REPLAY_PROCESS_ID: u64 = 0xCAFE;
const REPLAY_PACKET_COMMAND: u8 = 0xAA;
const REPLAY_PACKET_RESPONSE: u8 = 0xBB;
const REPLAY_CMD_DRIVER_INFO: u8 = 0x02;
const REPLAY_CMD_READ_MEMORY_V2: u8 = 0x0C;
const REPLAY_CMD_BATCH_READ_V2: u8 = 0x0D;
const REPLAY_XOR_KEY: &[u8] = b"MySecretKey12345";

const fn gnames_block(index: usize) -> u64 {
    GNAMES_BLOCKS + index as u64 * GNAMES_BLOCK_STRIDE
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DriverBatchMode {
    Resident,
    SafelyRecoverable,
    MappingChangedOnce,
    NonResidentGNames,
    InvalidGObjects,
    PartialGNames,
    ZeroFilledGNamesWithFailedDirectReads,
    ZeroFilledGObjectsWithFailedDirectReads,
}

#[derive(Default)]
struct ReplayMetrics {
    direct_commands: AtomicUsize,
    direct_connections_closed: AtomicUsize,
    batch_commands: AtomicUsize,
    batch_requests: AtomicUsize,
    control_commands: AtomicUsize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ReplayMetricsSnapshot {
    direct_commands: usize,
    direct_connections_closed: usize,
    batch_commands: usize,
    batch_requests: usize,
    control_commands: usize,
}

impl ReplayMetrics {
    fn snapshot(&self) -> ReplayMetricsSnapshot {
        ReplayMetricsSnapshot {
            direct_commands: self.direct_commands.load(Ordering::Relaxed),
            direct_connections_closed: self.direct_connections_closed.load(Ordering::Relaxed),
            batch_commands: self.batch_commands.load(Ordering::Relaxed),
            batch_requests: self.batch_requests.load(Ordering::Relaxed),
            control_commands: self.control_commands.load(Ordering::Relaxed),
        }
    }
}

struct DriverReplayServer {
    address: String,
    metrics: Arc<ReplayMetrics>,
    stop: Arc<AtomicBool>,
    accept_thread: Option<JoinHandle<()>>,
}

impl DriverReplayServer {
    fn start(memory: Arc<DriverReplayMemory>, malformed_batch_once: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind replay driver");
        listener
            .set_nonblocking(true)
            .expect("make replay listener nonblocking");
        let address = listener.local_addr().unwrap().to_string();
        let metrics = Arc::new(ReplayMetrics::default());
        let stop = Arc::new(AtomicBool::new(false));
        let malformed_batch = Arc::new(AtomicBool::new(malformed_batch_once));
        let thread_metrics = Arc::clone(&metrics);
        let thread_stop = Arc::clone(&stop);
        let accept_thread = std::thread::spawn(move || {
            while !thread_stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        stream
                            .set_nonblocking(false)
                            .expect("make accepted replay connection blocking");
                        let memory = Arc::clone(&memory);
                        let metrics = Arc::clone(&thread_metrics);
                        let malformed_batch = Arc::clone(&malformed_batch);
                        std::thread::spawn(move || {
                            handle_replay_connection(stream, memory, metrics, malformed_batch);
                        });
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(std::time::Duration::from_millis(1));
                    }
                    Err(error) => panic!("replay driver accept failed: {error}"),
                }
            }
        });
        Self {
            address,
            metrics,
            stop,
            accept_thread: Some(accept_thread),
        }
    }
}

impl Drop for DriverReplayServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = TcpStream::connect(&self.address);
        if let Some(thread) = self.accept_thread.take() {
            thread.join().expect("join replay driver listener");
        }
    }
}

fn replay_xor(bytes: &[u8]) -> Vec<u8> {
    bytes
        .iter()
        .enumerate()
        .map(|(index, byte)| byte ^ REPLAY_XOR_KEY[index % REPLAY_XOR_KEY.len()])
        .collect()
}

fn read_replay_command(stream: &mut TcpStream) -> std::io::Result<Option<(u8, Vec<u8>)>> {
    let mut encrypted_header = [0u8; 6];
    match stream.read_exact(&mut encrypted_header) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error),
    }
    let header = replay_xor(&encrypted_header);
    if header[0] != REPLAY_PACKET_COMMAND {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "invalid replay command packet",
        ));
    }
    let size = u32::from_le_bytes(header[2..6].try_into().unwrap()) as usize;
    let mut encrypted_data = vec![0; size];
    stream.read_exact(&mut encrypted_data)?;
    let mut encrypted_packet = encrypted_header.to_vec();
    encrypted_packet.extend_from_slice(&encrypted_data);
    let packet = replay_xor(&encrypted_packet);
    Ok(Some((packet[1], packet[6..].to_vec())))
}

fn write_replay_response(
    stream: &mut TcpStream,
    status: u8,
    response: &[u8],
) -> std::io::Result<()> {
    let mut packet = Vec::with_capacity(6 + response.len());
    packet.push(REPLAY_PACKET_RESPONSE);
    packet.push(status);
    packet.extend_from_slice(&(response.len() as u32).to_le_bytes());
    packet.extend_from_slice(response);
    stream.write_all(&replay_xor(&packet))
}

fn encode_replay_result(result: &MemoryReadResult) -> Option<Vec<u8>> {
    let outcome = match result.outcome {
        MemoryReadOutcome::Success => 0,
        MemoryReadOutcome::Partial => 1,
        MemoryReadOutcome::NonResident => 2,
        MemoryReadOutcome::Invalid => 3,
        MemoryReadOutcome::MappingChanged => 4,
        MemoryReadOutcome::PageTableReadFailed => 5,
        MemoryReadOutcome::ProcessUnavailable => 6,
        MemoryReadOutcome::TransportFailed | MemoryReadOutcome::Failed => return None,
    };
    let evidence = result.evidence.clone().unwrap_or(DriverPagingEvidence {
        mapping: DriverMappingKind::None,
        failing_level: DriverPagingLevel::None,
        retry_count: 0,
        raw_valid_mask: 0,
        nt_status: 0,
        physical_copy_transferred: result.bytes.len() as u32,
        failing_address: result.address,
        directory_table_base: 0,
        physical_address: 0,
        pml4e: 0,
        pdpte: 0,
        pde: 0,
        pte: 0,
        prototype_pte_address: 0,
        prototype_pte: 0,
    });
    let mapping = match evidence.mapping {
        DriverMappingKind::None => 0,
        DriverMappingKind::Resident4K => 1,
        DriverMappingKind::Resident2M => 2,
        DriverMappingKind::Resident1G => 3,
        DriverMappingKind::Transition => 4,
        DriverMappingKind::Prototype => 5,
        DriverMappingKind::DemandZero => 6,
        DriverMappingKind::PagefileOrCompressed => 7,
        DriverMappingKind::Invalid => 8,
        DriverMappingKind::PageTableReadFailure => 9,
    };
    let level = match evidence.failing_level {
        DriverPagingLevel::None => 0,
        DriverPagingLevel::Pml4 => 1,
        DriverPagingLevel::Pdpt => 2,
        DriverPagingLevel::Pd => 3,
        DriverPagingLevel::Pt => 4,
        DriverPagingLevel::Prototype => 5,
        DriverPagingLevel::PhysicalCopy => 6,
    };
    let mut bytes = vec![0; crate::driver::READ_RESULT_HEADER_SIZE];
    bytes[0] = crate::driver::READ_PROTOCOL_VERSION;
    bytes[1] = outcome;
    bytes[2] = mapping;
    bytes[3] = level;
    bytes[4] = evidence.retry_count;
    bytes[5] = evidence.raw_valid_mask;
    bytes[6..8].copy_from_slice(&(crate::driver::READ_RESULT_HEADER_SIZE as u16).to_le_bytes());
    bytes[8..12].copy_from_slice(&evidence.nt_status.to_le_bytes());
    bytes[12..16].copy_from_slice(&(result.requested as u32).to_le_bytes());
    bytes[16..20].copy_from_slice(&(result.bytes.len() as u32).to_le_bytes());
    bytes[20..24].copy_from_slice(&evidence.physical_copy_transferred.to_le_bytes());
    bytes[28..36].copy_from_slice(&evidence.failing_address.to_le_bytes());
    bytes[36..44].copy_from_slice(&evidence.directory_table_base.to_le_bytes());
    bytes[44..52].copy_from_slice(&evidence.physical_address.to_le_bytes());
    bytes[52..60].copy_from_slice(&evidence.pml4e.to_le_bytes());
    bytes[60..68].copy_from_slice(&evidence.pdpte.to_le_bytes());
    bytes[68..76].copy_from_slice(&evidence.pde.to_le_bytes());
    bytes[76..84].copy_from_slice(&evidence.pte.to_le_bytes());
    bytes[84..92].copy_from_slice(&evidence.prototype_pte_address.to_le_bytes());
    bytes[92..100].copy_from_slice(&evidence.prototype_pte.to_le_bytes());
    bytes.extend_from_slice(&result.bytes);
    Some(bytes)
}

struct DriverReplayMemory {
    inner: FakeMemory,
    mode: DriverBatchMode,
    gobjects_end: u64,
    changed_once: parking_lot::Mutex<std::collections::BTreeSet<(u64, usize)>>,
}

impl DriverReplayMemory {
    fn is_gnames_entry_pointer(&self, address: u64, size: usize) -> bool {
        if size != 8 || address < GNAMES_BLOCKS {
            return false;
        }
        let relative = address - GNAMES_BLOCKS;
        let block = relative / GNAMES_BLOCK_STRIDE;
        let within = relative % GNAMES_BLOCK_STRIDE;
        block < CURRENT_BUILD_GNAMES_CHUNKS as u64
            && within < CURRENT_BUILD_GNAMES_CHUNK_SIZE * 8
            && within.is_multiple_of(8)
    }

    fn is_gobjects_slot(&self, address: u64, size: usize) -> bool {
        size == 8
            && (GOBJECTS_ARRAY..self.gobjects_end).contains(&address)
            && (address - GOBJECTS_ARRAY).is_multiple_of(GOBJECT_ITEM_SIZE)
    }

    fn is_gnames_chunk_pointer(&self, address: u64, size: usize) -> bool {
        size == 8
            && (GNAMES_CHUNKS..GNAMES_CHUNKS + CURRENT_BUILD_GNAMES_CHUNKS as u64 * 8)
                .contains(&address)
    }

    fn base_read(&self, address: u64, size: usize) -> anyhow::Result<Vec<u8>> {
        match self.inner.read_bytes(address, size) {
            Ok(bytes) => Ok(bytes),
            Err(_) if self.is_gnames_entry_pointer(address, size) => Ok(vec![0; size]),
            Err(_) if self.is_gobjects_slot(address, size) => Ok(vec![0; size]),
            Err(error) => Err(error),
        }
    }

    fn paging_evidence(&self, address: u64, mapping: DriverMappingKind) -> DriverPagingEvidence {
        DriverPagingEvidence {
            mapping,
            failing_level: DriverPagingLevel::Pt,
            retry_count: 0,
            raw_valid_mask: 0x0F,
            nt_status: 0,
            physical_copy_transferred: 0,
            failing_address: address,
            directory_table_base: 0x1234_5000,
            physical_address: 0x9000_0000,
            pml4e: 0x1001,
            pdpte: 0x2001,
            pde: 0x3001,
            pte: 0x9000_0801,
            prototype_pte_address: 0,
            prototype_pte: 0,
        }
    }

    fn classified(
        &self,
        address: u64,
        size: usize,
        outcome: MemoryReadOutcome,
        mapping: DriverMappingKind,
        bytes: Vec<u8>,
    ) -> MemoryReadResult {
        let mut evidence = self.paging_evidence(address, mapping);
        evidence.physical_copy_transferred = bytes.len() as u32;
        MemoryReadResult {
            address,
            requested: size,
            outcome,
            bytes,
            evidence: Some(evidence),
            detail: None,
        }
    }
}

impl MemoryReader for DriverReplayMemory {
    fn read_bytes(&self, address: u64, size: usize) -> anyhow::Result<Vec<u8>> {
        self.read_outcome(address, size).into_full_bytes()
    }

    fn read_outcome(&self, address: u64, size: usize) -> MemoryReadResult {
        if self.mode == DriverBatchMode::ZeroFilledGNamesWithFailedDirectReads
            && self.is_gnames_chunk_pointer(address, size)
        {
            return MemoryReadResult {
                address,
                requested: size,
                outcome: MemoryReadOutcome::Failed,
                bytes: vec![0; size],
                evidence: None,
                detail: Some(format!(
                    "simulated Kernel Driver direct-read transport error while reading 0x{address:016X}"
                )),
            };
        }
        if self.mode == DriverBatchMode::ZeroFilledGObjectsWithFailedDirectReads
            && self.is_gobjects_slot(address, size)
        {
            return MemoryReadResult {
                address,
                requested: size,
                outcome: MemoryReadOutcome::Failed,
                bytes: vec![0; size],
                evidence: None,
                detail: Some(format!(
                    "simulated Kernel Driver direct-read transport error while reading 0x{address:016X}"
                )),
            };
        }
        if self.mode == DriverBatchMode::NonResidentGNames
            && self.is_gnames_chunk_pointer(address, size)
        {
            return self.classified(
                address,
                size,
                MemoryReadOutcome::NonResident,
                DriverMappingKind::DemandZero,
                Vec::new(),
            );
        }
        if self.mode == DriverBatchMode::InvalidGObjects && self.is_gobjects_slot(address, size) {
            return self.classified(
                address,
                size,
                MemoryReadOutcome::Invalid,
                DriverMappingKind::Invalid,
                Vec::new(),
            );
        }
        if self.mode == DriverBatchMode::PartialGNames
            && self.is_gnames_chunk_pointer(address, size)
        {
            return self.classified(
                address,
                size,
                MemoryReadOutcome::Partial,
                DriverMappingKind::Resident4K,
                vec![0; size / 2],
            );
        }
        if self.mode == DriverBatchMode::MappingChangedOnce
            && (self.is_gnames_chunk_pointer(address, size) || self.is_gobjects_slot(address, size))
            && self.changed_once.lock().insert((address, size))
        {
            return self.classified(
                address,
                size,
                MemoryReadOutcome::MappingChanged,
                DriverMappingKind::Transition,
                Vec::new(),
            );
        }
        match self.base_read(address, size) {
            Ok(bytes) => self.classified(
                address,
                size,
                MemoryReadOutcome::Success,
                if self.mode == DriverBatchMode::SafelyRecoverable
                    || self.mode == DriverBatchMode::ZeroFilledGObjectsWithFailedDirectReads
                {
                    DriverMappingKind::Transition
                } else {
                    DriverMappingKind::Resident4K
                },
                bytes,
            ),
            Err(error) => MemoryReadResult {
                address,
                requested: size,
                outcome: MemoryReadOutcome::Failed,
                bytes: Vec::new(),
                evidence: None,
                detail: Some(format!("{error:#}")),
            },
        }
    }
}

fn handle_replay_connection(
    mut stream: TcpStream,
    memory: Arc<DriverReplayMemory>,
    metrics: Arc<ReplayMetrics>,
    malformed_batch_once: Arc<AtomicBool>,
) {
    loop {
        let (command, data) = match read_replay_command(&mut stream) {
            Ok(Some(command)) => command,
            Ok(None) => return,
            Err(error) => {
                eprintln!("replay connection ended with read error: {error}");
                return;
            }
        };
        match command {
            REPLAY_CMD_DRIVER_INFO => {
                metrics.control_commands.fetch_add(1, Ordering::Relaxed);
                if write_replay_response(&mut stream, 0, b"KDRV\x02\x00\x00\x00").is_err() {
                    return;
                }
            }
            REPLAY_CMD_READ_MEMORY_V2 => {
                metrics.direct_commands.fetch_add(1, Ordering::Relaxed);
                if data.len() != 24
                    || data[0] != crate::driver::READ_PROTOCOL_VERSION
                    || data[1..4] != [0; 3]
                    || u64::from_le_bytes(data[4..12].try_into().unwrap()) != REPLAY_PROCESS_ID
                {
                    let _ = write_replay_response(&mut stream, 0xFF, &[]);
                    metrics
                        .direct_connections_closed
                        .fetch_add(1, Ordering::Relaxed);
                    return;
                }
                let address = u64::from_le_bytes(data[12..20].try_into().unwrap());
                let size = u32::from_le_bytes(data[20..24].try_into().unwrap()) as usize;
                let result = memory.read_outcome(address, size);
                if let Some(response) = encode_replay_result(&result) {
                    let _ = write_replay_response(&mut stream, 0, &response);
                }
                metrics
                    .direct_connections_closed
                    .fetch_add(1, Ordering::Relaxed);
                // READ_MEMORY_V2 is deliberately command-scoped.
                return;
            }
            REPLAY_CMD_BATCH_READ_V2 => {
                metrics.batch_commands.fetch_add(1, Ordering::Relaxed);
                if data.len() < 16
                    || data[0] != crate::driver::READ_PROTOCOL_VERSION
                    || data[1..4] != [0; 3]
                    || u64::from_le_bytes(data[4..12].try_into().unwrap()) != REPLAY_PROCESS_ID
                {
                    let _ = write_replay_response(&mut stream, 0xFF, &[]);
                    return;
                }
                let count = u16::from_le_bytes(data[12..14].try_into().unwrap()) as usize;
                if data[14..16] != [0; 2] || data.len() != 16 + count * 12 {
                    let _ = write_replay_response(&mut stream, 0xFF, &[]);
                    return;
                }
                metrics.batch_requests.fetch_add(count, Ordering::Relaxed);
                if malformed_batch_once.swap(false, Ordering::Relaxed) {
                    let _ = write_replay_response(
                        &mut stream,
                        0,
                        &[crate::driver::READ_PROTOCOL_VERSION, 0, 0, 0],
                    );
                    continue;
                }
                let mut response = vec![
                    crate::driver::READ_PROTOCOL_VERSION,
                    0,
                    count as u8,
                    (count >> 8) as u8,
                ];
                for index in 0..count {
                    let offset = 16 + index * 12;
                    let address = u64::from_le_bytes(data[offset..offset + 8].try_into().unwrap());
                    let size = u32::from_le_bytes(data[offset + 8..offset + 12].try_into().unwrap())
                        as usize;
                    let result = memory.read_outcome(address, size);
                    let Some(encoded) = encode_replay_result(&result) else {
                        // A transport failure is represented by ending the
                        // batch connection without fabricating a response.
                        return;
                    };
                    response.extend_from_slice(&encoded);
                }
                if write_replay_response(&mut stream, 0, &response).is_err() {
                    return;
                }
            }
            _ => {
                let _ = write_replay_response(&mut stream, 0xFF, &[]);
                return;
            }
        }
    }
}

struct CurrentBuildFixture {
    module: CapturedModule,
    memory: DriverReplayMemory,
    engine: EngineDefinition,
}

fn pattern_bytes(pattern: &str) -> Vec<u8> {
    pattern
        .split_whitespace()
        .map(|token| {
            if token == "??" {
                0
            } else {
                u8::from_str_radix(token, 16).expect("valid embedded locator byte")
            }
        })
        .collect()
}

fn materialize_direct(
    locator: crate::engine::LocatorDefinition,
    match_rva: u32,
    target_rva: u32,
) -> Vec<u8> {
    let mut bytes = pattern_bytes(locator.pattern);
    let TargetExtraction::RipRelative32 {
        displacement_offset,
        instruction_end_offset,
    } = locator.extraction
    else {
        panic!("fixture locator must use direct RIP-relative extraction");
    };
    let displacement = target_rva as i64 - (match_rva + instruction_end_offset as u32) as i64;
    bytes[displacement_offset..displacement_offset + 4]
        .copy_from_slice(&(displacement as i32).to_le_bytes());
    bytes
}

fn current_build_module(engine: &EngineDefinition) -> CapturedModule {
    let common_rva = 0x0027_F4BC;
    let mut common = materialize_direct(engine.xe_decrypt.locator, common_rva, XE_DATA_RVA);
    let TargetExtraction::RipRelative32 {
        displacement_offset,
        instruction_end_offset,
    } = engine.gobjects.locator.extraction
    else {
        panic!("current GObjects locator must be RIP-relative");
    };
    let displacement = GOBJECTS_RVA as i64 - (common_rva + instruction_end_offset as u32) as i64;
    common[displacement_offset..displacement_offset + 4]
        .copy_from_slice(&(displacement as i32).to_le_bytes());

    let consumer_rva = 0x0034_2BAD;
    let helper_rva = 0x02C2_DA20;
    let mut consumer = pattern_bytes(engine.gnames.locator.pattern);
    let TargetExtraction::RelativeCallThenRipRelative32 {
        call_displacement_offset,
        call_instruction_end_offset,
        target_displacement_offset,
        target_instruction_end_offset,
    } = engine.gnames.locator.extraction
    else {
        panic!("current GNames locator must follow the Chunked Name Entry Array consumer call");
    };
    let call_displacement =
        helper_rva as i64 - (consumer_rva + call_instruction_end_offset as u32) as i64;
    consumer[call_displacement_offset..call_displacement_offset + 4]
        .copy_from_slice(&(call_displacement as i32).to_le_bytes());
    let mut helper = vec![0; target_instruction_end_offset + 4];
    let target_displacement =
        GNAMES_RVA as i64 - (helper_rva + target_instruction_end_offset as u32) as i64;
    helper[target_displacement_offset..target_displacement_offset + 4]
        .copy_from_slice(&(target_displacement as i32).to_le_bytes());

    CapturedModule {
        identity: engine.evidenced_module,
        writable_sections: vec![],
        sections: vec![
            ExecutableSection {
                name: ".bootstrap".into(),
                rva: common_rva,
                bytes: common,
            },
            ExecutableSection {
                name: ".gnames-consumer".into(),
                rva: consumer_rva,
                bytes: consumer,
            },
            ExecutableSection {
                name: ".gnames-helper".into(),
                rva: helper_rva,
                bytes: helper,
            },
        ],
    }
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

fn write_name(memory: &mut FakeMemory, block: u64, entry_index: u64, entry: u64, name: &str) {
    memory.write_u64(block + entry_index * 8, entry);
    let mut payload = vec![0; 16 + 512];
    payload[..8].copy_from_slice(&PRIMARY_XE_MASK.to_le_bytes());
    payload[16..16 + name.len()].copy_from_slice(name.as_bytes());
    memory.write(entry, &payload);
}

fn write_object(
    memory: &mut FakeMemory,
    layout: &Ue4Layout,
    address: u64,
    slot: usize,
    class: u64,
    name_index: u32,
    outer: u64,
) {
    memory.write_u64(GOBJECTS_ARRAY + slot as u64 * GOBJECT_ITEM_SIZE, address);
    let object_read_size = layout
        .uobject_size
        .max(layout.ufield_next.saturating_add(8) as usize)
        .max(layout.ustruct_super.saturating_add(8) as usize)
        .max(layout.ustruct_min_alignment.saturating_add(4) as usize)
        .max(layout.uproperty_type_data_2.saturating_add(8) as usize)
        .max(layout.uproperty_flags.saturating_add(8) as usize);
    let mut raw = vec![0; object_read_size];
    raw[layout.uobject_internal_index as usize..layout.uobject_internal_index as usize + 4]
        .copy_from_slice(&(slot as u32).to_le_bytes());
    raw[layout.uobject_class as usize..layout.uobject_class as usize + 8]
        .copy_from_slice(&class.to_le_bytes());
    raw[layout.uobject_name_index as usize..layout.uobject_name_index as usize + 4]
        .copy_from_slice(&name_index.to_le_bytes());
    raw[layout.uobject_outer as usize..layout.uobject_outer as usize + 8]
        .copy_from_slice(&outer.to_le_bytes());
    memory.write(address, &raw);
}

fn current_build_fixture(mode: DriverBatchMode) -> CurrentBuildFixture {
    let mut engine = crate::engine::current_engine();
    engine.layout = Ue4Layout::default();
    let module = current_build_module(&engine);
    let mut memory = FakeMemory::new();

    let unkeyed_function = 0x6100_0000;
    let keyed_function = 0x6100_1000;
    let secondary_function = 0x6100_2000;
    memory.write_u64(MODULE_BASE + XE_DATA_RVA as u64, unkeyed_function);
    memory.write_u64(
        MODULE_BASE + engine.xe_decrypt.keyed_data_rva as u64,
        keyed_function,
    );
    memory.write_u64(
        MODULE_BASE + engine.xe_decrypt.secondary_keyed_data_rva as u64,
        secondary_function,
    );
    memory.write(unkeyed_function, &frozen_xe_shellcode(false, false));
    memory.write(keyed_function, &frozen_xe_shellcode(true, false));
    memory.write(secondary_function, &frozen_xe_shellcode(true, true));

    let chunk_size = engine.gnames.chunk_size as u64;
    assert_eq!(chunk_size, CURRENT_BUILD_GNAMES_CHUNK_SIZE);
    assert_eq!(engine.item_layout.stride, GOBJECT_ITEM_SIZE);
    assert_eq!(
        (CURRENT_BUILD_GNAMES_ELEMENTS as u64).div_ceil(chunk_size),
        CURRENT_BUILD_GNAMES_CHUNKS as u64
    );
    memory.write_u64(
        MODULE_BASE + GNAMES_RVA as u64,
        GNAMES_ROOT ^ PRIMARY_XE_MASK,
    );
    memory.write_u64(
        GNAMES_ROOT,
        CURRENT_BUILD_GNAMES_CHUNKS as u64 ^ PRIMARY_XE_MASK,
    );
    memory.write_u64(
        GNAMES_ROOT + 8,
        CURRENT_BUILD_GNAMES_ELEMENTS as u64 ^ PRIMARY_XE_MASK,
    );
    memory.write_u64(
        GNAMES_ROOT + engine.gnames.chunks_offset,
        GNAMES_CHUNKS ^ PRIMARY_XE_MASK,
    );
    for index in 0..CURRENT_BUILD_GNAMES_CHUNKS {
        memory.write_u64(GNAMES_CHUNKS + index as u64 * 8, gnames_block(index));
    }
    for (index, name) in [
        "None",
        "Class",
        "IntProperty",
        "Package",
        "Game",
        "TestActor",
        "Health",
    ]
    .into_iter()
    .enumerate()
    {
        write_name(
            &mut memory,
            gnames_block(0),
            index as u64,
            GNAMES_ENTRIES + index as u64 * 0x1000,
            name,
        );
    }
    memory.write_u64(gnames_block(0) + 7 * 8, 0);
    for (block, index, entry_offset, name) in [
        (gnames_block(0), chunk_size - 1, 7, "Boundary0End"),
        (gnames_block(1), 0, 8, "Boundary1Start"),
        (gnames_block(1), chunk_size - 1, 9, "Boundary1End"),
        (gnames_block(2), 0, 10, "Boundary2Start"),
    ] {
        write_name(
            &mut memory,
            block,
            index,
            GNAMES_ENTRIES + entry_offset * 0x1000,
            name,
        );
    }

    memory.write_u32(
        MODULE_BASE + (GOBJECTS_RVA - 0x10) as u64,
        GOBJECTS_COUNT as u32,
    );
    memory.write_u64(
        MODULE_BASE + GOBJECTS_RVA as u64,
        GOBJECTS_ARRAY ^ PRIMARY_XE_MASK,
    );
    let meta_class = 0x7000_0000;
    let int_property_class = 0x7000_1000;
    let package_class = 0x7000_2000;
    let package = 0x7000_3000;
    let actor = 0x7000_4000;
    let property = 0x7000_5000;
    write_object(&mut memory, &engine.layout, meta_class, 0, meta_class, 1, 0);
    write_object(
        &mut memory,
        &engine.layout,
        int_property_class,
        1,
        meta_class,
        2,
        0,
    );
    write_object(
        &mut memory,
        &engine.layout,
        package_class,
        2,
        meta_class,
        3,
        0,
    );
    write_object(&mut memory, &engine.layout, package, 3, package_class, 4, 0);
    write_object(
        &mut memory,
        &engine.layout,
        actor,
        4,
        meta_class,
        5,
        package,
    );
    write_object(
        &mut memory,
        &engine.layout,
        property,
        5,
        int_property_class,
        6,
        actor,
    );
    memory.write_u64(GOBJECTS_ARRAY + 6 * engine.item_layout.stride, 0);

    memory.write_u64(actor + engine.layout.ustruct_child_properties, property);
    memory.write_u32(actor + engine.layout.ustruct_properties_size, 0x10);
    memory.write_u32(actor + engine.layout.ustruct_min_alignment, 4);
    memory.write_u32(property + engine.layout.uproperty_array_dim, 1);
    memory.write_u32(property + engine.layout.uproperty_element_size, 4);
    memory.write_u32(property + engine.layout.uproperty_offset, 4);

    CurrentBuildFixture {
        module,
        memory: DriverReplayMemory {
            inner: memory,
            mode,
            gobjects_end: GOBJECTS_ARRAY + GOBJECTS_COUNT as u64 * engine.item_layout.stride,
            changed_once: parking_lot::Mutex::new(Default::default()),
        },
        engine,
    }
}

fn install_module_image(memory: &mut FakeMemory, module: &CapturedModule) {
    let pe_offset = 0x80usize;
    let coff = pe_offset + 4;
    let optional_size = 0xF0usize;
    let optional = coff + 20;
    let section_table = optional + optional_size;
    let mut headers = vec![0; 0x1000];
    headers[..2].copy_from_slice(b"MZ");
    headers[0x3C..0x40].copy_from_slice(&(pe_offset as u32).to_le_bytes());
    headers[pe_offset..pe_offset + 4].copy_from_slice(b"PE\0\0");
    headers[coff + 2..coff + 4].copy_from_slice(&(module.sections.len() as u16).to_le_bytes());
    headers[coff + 4..coff + 8].copy_from_slice(&module.identity.timestamp.to_le_bytes());
    headers[coff + 16..coff + 18].copy_from_slice(&(optional_size as u16).to_le_bytes());
    headers[optional + 0x38..optional + 0x3C]
        .copy_from_slice(&module.identity.image_size.to_le_bytes());
    for (index, section) in module.sections.iter().enumerate() {
        let offset = section_table + index * 40;
        let name = section.name.as_bytes();
        headers[offset..offset + name.len().min(8)].copy_from_slice(&name[..name.len().min(8)]);
        headers[offset + 8..offset + 12]
            .copy_from_slice(&(section.bytes.len() as u32).to_le_bytes());
        headers[offset + 12..offset + 16].copy_from_slice(&section.rva.to_le_bytes());
        headers[offset + 36..offset + 40].copy_from_slice(&0x2000_0000u32.to_le_bytes());
        memory.write(MODULE_BASE + section.rva as u64, &section.bytes);
    }
    memory.write(MODULE_BASE, &headers);
}

fn compact_driver_fixture(mode: DriverBatchMode) -> CurrentBuildFixture {
    const COMPACT_GNAMES_ELEMENTS: u64 = 8;
    const COMPACT_GOBJECTS_COUNT: u32 = 7;

    let mut fixture = current_build_fixture(mode);
    fixture
        .memory
        .inner
        .write_u64(GNAMES_ROOT, 1 ^ PRIMARY_XE_MASK);
    fixture
        .memory
        .inner
        .write_u64(GNAMES_ROOT + 8, COMPACT_GNAMES_ELEMENTS ^ PRIMARY_XE_MASK);
    fixture.memory.inner.write_u32(
        MODULE_BASE + (GOBJECTS_RVA - 0x10) as u64,
        COMPACT_GOBJECTS_COUNT,
    );
    fixture.memory.gobjects_end =
        GOBJECTS_ARRAY + COMPACT_GOBJECTS_COUNT as u64 * fixture.engine.item_layout.stride;
    install_module_image(&mut fixture.memory.inner, &fixture.module);
    fixture
}

fn capture_and_emit_replay(
    fixture: &CurrentBuildFixture,
    walk_batch_slots: usize,
    output: &Path,
) -> anyhow::Result<crate::sdk_runtime::TraversalSummary> {
    capture_and_emit_from_module(
        &fixture.memory,
        &fixture.module,
        &fixture.engine,
        walk_batch_slots,
        output,
    )
}

fn capture_and_emit_from_module(
    memory: &impl MemoryReader,
    module: &CapturedModule,
    engine: &EngineDefinition,
    walk_batch_slots: usize,
    output: &Path,
) -> anyhow::Result<crate::sdk_runtime::TraversalSummary> {
    let resolved = crate::bootstrap::resolve_current_bootstrap(module, engine)?;
    assert_eq!(resolved.xe_decrypt_rva, XE_DATA_RVA);
    assert_eq!(resolved.gnames_rva, GNAMES_RVA);
    assert_eq!(resolved.gobjects_array_rva, GOBJECTS_RVA);
    let decrypt = crate::decrypt::XeDecrypt::from_discovery(
        memory,
        MODULE_BASE,
        &crate::bootstrap_discovery::test_discovered_decrypt(
            &engine.xe_decrypt,
            resolved.xe_decrypt_rva,
        ),
    )?;
    let bootstrap = crate::bootstrap_discovery::test_discovered_bootstrap(
        engine.clone(),
        resolved,
        GAME_VERSION.into(),
        module.identity,
    );
    let result = crate::sdk_runtime::capture_single_pass(
        memory,
        &decrypt,
        MODULE_BASE,
        bootstrap,
        Some(module),
        &module.writable_sections,
        MemoryTuning::new(Some(1), Some(1), Some(walk_batch_slots))?,
    )?;
    result.capture.snapshot.emit_with_registries(
        RequestedOutputs {
            cpp_directory: Some(output.to_path_buf()),
            index_path: Some(output.join("sdk-index.json")),
        },
        Some(&result.capture.registries),
        &crate::canonical_names::ValidatedCanonicalCatalog::load_reviewed()?,
    )?;
    Ok(result.summary)
}

fn run_driver_protocol_replay(
    mode: DriverBatchMode,
    walk_batch_slots: usize,
    output: &Path,
    malformed_batch_once: bool,
) -> (
    anyhow::Result<crate::sdk_runtime::TraversalSummary>,
    ReplayMetricsSnapshot,
) {
    let CurrentBuildFixture {
        module,
        memory,
        engine,
    } = compact_driver_fixture(mode);
    let memory = Arc::new(memory);
    let server = DriverReplayServer::start(Arc::clone(&memory), malformed_batch_once);
    let client = crate::driver::DriverClient::connect(&server.address)
        .expect("connect production DriverClient to replay server");
    let protocol = client
        .negotiate_read_protocol()
        .expect("negotiate replay read protocol");
    let live = crate::memory::LiveMemory::with_protocol(&client, REPLAY_PROCESS_ID, protocol);
    let result = (|| {
        let captured = crate::bootstrap::capture_executable_sections(&live, MODULE_BASE)?;
        assert_eq!(captured.identity, module.identity);
        assert_eq!(captured.sections.len(), module.sections.len());
        for (actual, expected) in captured.sections.iter().zip(&module.sections) {
            assert_eq!(actual.rva, expected.rva);
            assert_eq!(actual.bytes, expected.bytes);
        }
        capture_and_emit_from_module(&live, &captured, &engine, walk_batch_slots, output)
    })();
    let metrics = server.metrics.snapshot();
    drop(client);
    drop(server);
    (result, metrics)
}

fn temp_dir(label: &str) -> PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock after epoch")
        .as_nanos();
    std::env::temp_dir().join(format!("dumper_{label}_{nonce}"))
}

fn emitted_files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn visit(root: &Path, directory: &Path, output: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in std::fs::read_dir(directory).expect("read replay artifact directory") {
            let path = entry.expect("read replay artifact entry").path();
            if path.is_dir() {
                visit(root, &path, output);
            } else {
                let relative: PathBuf =
                    path.strip_prefix(root).expect("artifact below root").into();
                if relative == Path::new("sdk-index.json") {
                    let mut snapshot = crate::sdk_snapshot::SdkSnapshot::load(&path)
                        .expect("load replay SDK index for deterministic comparison");
                    let capture_id =
                        crate::sdk_snapshot::CaptureId::new("normalized-replay-capture")
                            .expect("valid normalized capture ID");
                    snapshot.provenance.capture_id = capture_id.clone();
                    for record in &mut snapshot.bootstrap_discoveries {
                        match record {
                            crate::sdk_snapshot::BootstrapDiscoveryRecord::Decrypt(evidence) => {
                                evidence.capture_id = capture_id.clone();
                                for dependency in &mut evidence.dependencies {
                                    dependency.capture_id = capture_id.clone();
                                }
                            }
                            crate::sdk_snapshot::BootstrapDiscoveryRecord::GNames(evidence) => {
                                evidence.capture_id = capture_id.clone();
                                for dependency in &mut evidence.dependencies {
                                    dependency.capture_id = capture_id.clone();
                                }
                            }
                            crate::sdk_snapshot::BootstrapDiscoveryRecord::GObjects(evidence) => {
                                evidence.capture_id = capture_id.clone();
                                for dependency in &mut evidence.dependencies {
                                    dependency.capture_id = capture_id.clone();
                                }
                            }
                            crate::sdk_snapshot::BootstrapDiscoveryRecord::UObjectLayout(
                                evidence,
                            ) => {
                                evidence.capture_id = capture_id.clone();
                                for dependency in &mut evidence.dependencies {
                                    dependency.capture_id = capture_id.clone();
                                }
                            }
                            crate::sdk_snapshot::BootstrapDiscoveryRecord::ReflectionLayout(
                                evidence,
                            ) => {
                                evidence.capture_id = capture_id.clone();
                                for dependency in &mut evidence.dependencies {
                                    dependency.capture_id = capture_id.clone();
                                }
                            }
                        }
                    }
                    for record in &mut snapshot.runtime_discoveries {
                        record.capture_id = capture_id.clone();
                        for dependency in &mut record.dependencies {
                            dependency.capture_id = capture_id.clone();
                        }
                    }
                    output.insert(relative, serde_json::to_vec(&snapshot).unwrap());
                } else if relative == Path::new("canonical-name-overlay.json") {
                    let mut overlay: serde_json::Value = serde_json::from_slice(
                        &std::fs::read(&path).expect("read replay canonical overlay"),
                    )
                    .expect("parse replay canonical overlay");
                    overlay["capture_id"] =
                        serde_json::Value::String("normalized-replay-capture".into());
                    output.insert(relative, serde_json::to_vec(&overlay).unwrap());
                } else {
                    output.insert(
                        relative,
                        std::fs::read(&path).expect("read replay artifact"),
                    );
                }
            }
        }
    }
    let mut output = BTreeMap::new();
    visit(root, root, &mut output);
    output
}

#[test]
fn command_scoped_driver_sdk_dump_replay() {
    let root = temp_dir("command_scoped_driver_sdk_dump");
    let first_output = root.join("first-small-batches");
    let second_output = root.join("second-malformed-batch-fallback");
    let (first, first_metrics) =
        run_driver_protocol_replay(DriverBatchMode::Resident, 2, &first_output, false);
    let first = first.expect("command-scoped driver SDK Dump replay");
    let (second, second_metrics) =
        run_driver_protocol_replay(DriverBatchMode::Resident, 64, &second_output, true);
    let second = second.expect("repeat replay with malformed batch fallback");

    assert_eq!(first, second);
    assert_eq!(first.names_reported, 8);
    assert_eq!(first.names_accepted, 7);
    assert_eq!(first.names_empty, 1);
    assert_eq!(first.objects_reported, 7);
    assert_eq!(first.objects_accepted, 6);
    assert_eq!(first.objects_empty, 1);
    assert_eq!(emitted_files(&first_output), emitted_files(&second_output));
    for (label, metrics) in [("first", first_metrics), ("second", second_metrics)] {
        assert_eq!(metrics.control_commands, 1);
        assert!(metrics.direct_commands > 1);
        assert_eq!(
            metrics.direct_commands, metrics.direct_connections_closed,
            "the replay server must close every direct-read connection",
        );
        assert!(metrics.batch_commands > 0, "{label}: {metrics:?}");
        assert!(metrics.batch_requests > 0, "{label}: {metrics:?}");
    }
    assert!(
        second_metrics.direct_commands > first_metrics.direct_commands,
        "the malformed batch must fall back through ordered direct reads",
    );
    let snapshot = crate::sdk_snapshot::SdkSnapshot::load(&first_output.join("sdk-index.json"))
        .expect("load driver replay SDK Snapshot");
    assert!(!snapshot.packages.is_empty());
    assert!(
        !std::fs::read(first_output.join("NamesDump.txt"))
            .unwrap()
            .is_empty()
    );
    assert!(
        !std::fs::read(first_output.join("ObjectsDump.txt"))
            .unwrap()
            .is_empty()
    );
    assert!(
        !std::fs::read(first_output.join("DUMP/Game_classes.h"))
            .unwrap()
            .is_empty()
    );

    for (mode, label, expected) in [
        (
            DriverBatchMode::NonResidentGNames,
            "non-resident",
            ["non-resident=8", "mapping=DemandZero"],
        ),
        (
            DriverBatchMode::PartialGNames,
            "partial",
            ["partial=8", "mapping=Resident4K"],
        ),
        (
            DriverBatchMode::InvalidGObjects,
            "invalid",
            ["invalid-mapping=7", "mapping=Invalid"],
        ),
    ] {
        let failure_output = root.join(label);
        std::fs::create_dir_all(failure_output.join("DUMP")).unwrap();
        for relative in [
            "NamesDump.txt",
            "ObjectsDump.txt",
            "sdk-index.json",
            "DUMP/Existing_classes.h",
        ] {
            std::fs::write(failure_output.join(relative), b"preserve-me").unwrap();
        }
        let (result, metrics) = run_driver_protocol_replay(mode, 8, &failure_output, false);
        let error = format!(
            "{:#}",
            result.expect_err("classified unreliable replay must fail closed")
        );
        assert!(error.contains(expected[0]), "{label}: {error}");
        assert!(error.contains(expected[1]), "{label}: {error}");
        assert_eq!(metrics.direct_commands, metrics.direct_connections_closed);
        assert!(metrics.batch_commands > 0);
        for relative in [
            "NamesDump.txt",
            "ObjectsDump.txt",
            "sdk-index.json",
            "DUMP/Existing_classes.h",
        ] {
            assert_eq!(
                std::fs::read(failure_output.join(relative)).unwrap(),
                b"preserve-me",
                "{label} replaced {relative}",
            );
        }
    }

    let preserved = root.join("transport-failed");
    std::fs::create_dir_all(preserved.join("DUMP")).unwrap();
    for relative in [
        "NamesDump.txt",
        "ObjectsDump.txt",
        "sdk-index.json",
        "DUMP/Existing_classes.h",
    ] {
        std::fs::write(preserved.join(relative), b"preserve-me").unwrap();
    }
    let (failed, failed_metrics) = run_driver_protocol_replay(
        DriverBatchMode::ZeroFilledGObjectsWithFailedDirectReads,
        8,
        &preserved,
        false,
    );
    let error = format!(
        "{:#}",
        failed.expect_err("transport-failed replay must fail closed")
    );
    assert!(error.contains("transport-failed=7"), "{error}");
    assert!(error.contains("Kernel Driver transport failed"), "{error}");
    assert_eq!(
        failed_metrics.direct_commands,
        failed_metrics.direct_connections_closed
    );
    for relative in [
        "NamesDump.txt",
        "ObjectsDump.txt",
        "sdk-index.json",
        "DUMP/Existing_classes.h",
    ] {
        assert_eq!(
            std::fs::read(preserved.join(relative)).unwrap(),
            b"preserve-me"
        );
    }
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn current_build_sdk_dump_replay_verifies_success_and_unreliable_reads() {
    let root = temp_dir("current_build_sdk_dump_replay");
    let one_worker_output = root.join("one-worker-small-batches");
    let four_worker_output = root.join("four-workers-large-batches");

    let one_worker = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .expect("one-worker replay pool");
    let one_summary = one_worker
        .install(|| {
            capture_and_emit_replay(
                &current_build_fixture(DriverBatchMode::Resident),
                2_048,
                &one_worker_output,
            )
        })
        .expect("verified current-build replay");
    let four_workers = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .expect("four-worker replay pool");
    let four_summary = four_workers
        .install(|| {
            capture_and_emit_replay(
                &current_build_fixture(DriverBatchMode::Resident),
                65_536,
                &four_worker_output,
            )
        })
        .expect("parallel verified current-build replay");

    assert_eq!(one_summary, four_summary);
    assert_eq!(one_summary.configured_gnames_chunk_size, 0x3F30);
    assert_eq!(one_summary.names_reported, CURRENT_BUILD_GNAMES_ELEMENTS);
    assert!(one_summary.names_accepted > 0);
    assert!(one_summary.names_empty > 0);
    assert_eq!(one_summary.names_empty, CURRENT_BUILD_GNAMES_ELEMENTS - 11);
    assert_eq!(one_summary.objects_reported, GOBJECTS_COUNT);
    assert_eq!(one_summary.objects_accepted, 6);
    assert_eq!(one_summary.objects_empty, GOBJECTS_COUNT - 6);
    assert_eq!(
        emitted_files(&one_worker_output),
        emitted_files(&four_worker_output)
    );
    let snapshot =
        crate::sdk_snapshot::SdkSnapshot::load(&one_worker_output.join("sdk-index.json"))
            .expect("load green replay index");
    assert_eq!(snapshot.provenance.build.game_version, GAME_VERSION);
    assert_eq!(snapshot.provenance.build.module.timestamp, 0x6A57_791B);
    assert_eq!(snapshot.provenance.build.module.image_size, 0x1A61_E000);
    assert!(!snapshot.packages.is_empty());
    assert!(
        std::fs::read_to_string(one_worker_output.join("NamesDump.txt"))
            .unwrap()
            .contains("None")
    );
    assert!(
        std::fs::read_to_string(one_worker_output.join("ObjectsDump.txt"))
            .unwrap()
            .contains("Game.TestActor")
    );
    assert!(
        std::fs::read_to_string(one_worker_output.join("DUMP/Game_classes.h"))
            .unwrap()
            .contains("int32_t Health")
    );

    let gnames_failure = capture_and_emit_replay(
        &current_build_fixture(DriverBatchMode::ZeroFilledGNamesWithFailedDirectReads),
        8_192,
        &root.join("unreliable-gnames"),
    )
    .expect_err("unreliable GNames driver replay must fail non-zero");
    let gnames_failure = format!("{gnames_failure:#}");
    assert!(gnames_failure.contains("unusable GNames Walk"));
    assert!(gnames_failure.contains("unreadable=1145997"));
    assert!(gnames_failure.contains("0x0000000050001000"));
    assert!(gnames_failure.contains("simulated Kernel Driver direct-read transport error"));
    assert!(!root.join("unreliable-gnames/NamesDump.txt").exists());
    assert!(!root.join("unreliable-gnames/ObjectsDump.txt").exists());
    assert!(!root.join("unreliable-gnames/sdk-index.json").exists());

    let failure_output = root.join("unreliable-driver");
    std::fs::create_dir_all(failure_output.join("DUMP")).unwrap();
    for relative in [
        "NamesDump.txt",
        "ObjectsDump.txt",
        "sdk-index.json",
        "DUMP/Existing_classes.h",
    ] {
        std::fs::write(failure_output.join(relative), b"preserve-me").unwrap();
    }
    let failure = capture_and_emit_replay(
        &current_build_fixture(DriverBatchMode::ZeroFilledGObjectsWithFailedDirectReads),
        8_192,
        &failure_output,
    )
    .expect_err("unreliable driver replay must fail non-zero");
    let failure = format!("{failure:#}");
    assert!(failure.contains("unusable GObjects Walk"));
    assert!(failure.contains("unreadable=125862"));
    assert!(failure.contains("0x0000000060000000"));
    assert!(failure.contains("simulated Kernel Driver direct-read transport error"));
    assert!(!failure.contains("SDK dump completed"));
    for relative in [
        "NamesDump.txt",
        "ObjectsDump.txt",
        "sdk-index.json",
        "DUMP/Existing_classes.h",
    ] {
        assert_eq!(
            std::fs::read(failure_output.join(relative)).unwrap(),
            b"preserve-me"
        );
    }

    println!(
        "current-build SDK Dump replay: green names={}/{}, objects={}/{}, packages={}; unreliable GNames rejected with: {}; unreliable GObjects rejected with: {}",
        one_summary.names_accepted,
        one_summary.names_reported,
        one_summary.objects_accepted,
        one_summary.objects_reported,
        snapshot.packages.len(),
        gnames_failure,
        failure,
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn physical_only_paging_classifies_every_outcome_through_gnames_and_gobjects_walks() {
    let fixture = current_build_fixture(DriverBatchMode::NonResidentGNames);
    let error = format!(
        "{:#}",
        capture_and_emit_replay(&fixture, 8_192, &temp_dir("non_resident_gnames"))
            .expect_err("non-resident GNames chunks must fail")
    );
    assert!(error.contains("unusable GNames Walk"));
    assert!(
        error.contains("non-resident=1145997"),
        "expected 1145997 non-resident entries, got: {error}"
    );

    let fixture = current_build_fixture(DriverBatchMode::InvalidGObjects);
    let error = format!(
        "{:#}",
        capture_and_emit_replay(&fixture, 8_192, &temp_dir("invalid_gobjects"))
            .expect_err("invalid GObjects slots must fail")
    );
    assert!(error.contains("unusable GObjects Walk"));
    assert!(
        error.contains("invalid-mapping=125862"),
        "expected 125862 invalid GObjects slots, got: {error}"
    );

    let fixture = current_build_fixture(DriverBatchMode::PartialGNames);
    let error = format!(
        "{:#}",
        capture_and_emit_replay(&fixture, 8_192, &temp_dir("partial_gnames"))
            .expect_err("partial GNames reads must fail")
    );
    assert!(error.contains("unusable GNames Walk"));
    assert!(
        error.contains("partial=1145997"),
        "expected 1145997 partial reads, got: {error}"
    );

    let root = temp_dir("mapping_changed");
    let summary = capture_and_emit_replay(
        &current_build_fixture(DriverBatchMode::MappingChangedOnce),
        8_192,
        &root,
    )
    .expect("mapping-changed GNames must recover on retry");
    assert_eq!(summary.names_mapping_changed, 0);
    assert!(summary.names_accepted > 0);
    assert_eq!(summary.objects_mapping_changed, 0);
    assert!(summary.objects_accepted > 0);
    let snapshot = crate::sdk_snapshot::SdkSnapshot::load(&root.join("sdk-index.json"))
        .expect("mapping-changed replay produces valid index");
    assert!(!snapshot.packages.is_empty());
    let _ = std::fs::remove_dir_all(root);

    let root = temp_dir("safely_recoverable");
    let summary = capture_and_emit_replay(
        &current_build_fixture(DriverBatchMode::SafelyRecoverable),
        8_192,
        &root,
    )
    .expect("safely recoverable transition pages must produce valid capture");
    assert!(summary.names_accepted > 0);
    assert!(summary.objects_accepted > 0);
    let snapshot = crate::sdk_snapshot::SdkSnapshot::load(&root.join("sdk-index.json"))
        .expect("safely recoverable replay produces valid index");
    assert!(!snapshot.packages.is_empty());
    assert!(
        std::fs::read_to_string(root.join("NamesDump.txt"))
            .unwrap()
            .contains("None")
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn physical_only_paging_preserves_artifacts_when_capture_is_rejected() {
    let root = temp_dir("reject_artifacts");
    std::fs::create_dir_all(root.join("DUMP")).unwrap();
    for relative in [
        "NamesDump.txt",
        "ObjectsDump.txt",
        "sdk-index.json",
        "DUMP/Existing_classes.h",
    ] {
        std::fs::write(root.join(relative), b"preserve-me").unwrap();
    }

    let _ = capture_and_emit_replay(
        &current_build_fixture(DriverBatchMode::NonResidentGNames),
        8_192,
        &root,
    )
    .expect_err("non-resident GNames must be rejected");

    for relative in [
        "NamesDump.txt",
        "ObjectsDump.txt",
        "sdk-index.json",
        "DUMP/Existing_classes.h",
    ] {
        assert_eq!(
            std::fs::read(root.join(relative)).unwrap(),
            b"preserve-me",
            "artifact {relative} was overwritten during rejected capture"
        );
    }
    let _ = std::fs::remove_dir_all(root);
}

#[test]
#[ignore = "requires a running current-build TslGame and the explicit kernel driver"]
fn live_physical_only_kernel_driver_probe() {
    let tuning = crate::memory::MemoryTuning::default();
    let attached = crate::memory::AttachedProcess::attach(
        crate::memory::MemoryTransport::Driver,
        "TslGame.exe",
        "127.0.0.1:9095",
        tuning,
    )
    .unwrap();
    let game_version =
        crate::game_version::detect_from_memory(&attached.memory, attached.module_base).unwrap();
    let engine = crate::engine::current_engine();
    let module =
        crate::bootstrap::capture_executable_sections(&attached.memory, attached.module_base)
            .unwrap();
    assert_eq!(module.identity, engine.evidenced_module);
    let resolved = crate::bootstrap::resolve_current_bootstrap(&module, &engine).unwrap();
    let decrypt = crate::decrypt::XeDecrypt::from_discovery(
        &attached.memory,
        attached.module_base,
        &crate::bootstrap_discovery::test_discovered_decrypt(
            &engine.xe_decrypt,
            resolved.xe_decrypt_rva,
        ),
    )
    .unwrap();
    let bootstrap = crate::bootstrap_discovery::test_discovered_bootstrap(
        engine,
        resolved,
        game_version.clone(),
        module.identity,
    );
    let result = crate::sdk_runtime::capture_single_pass(
        &attached.memory,
        &decrypt,
        attached.module_base,
        bootstrap,
        Some(&module),
        &module.writable_sections,
        attached.tuning,
    )
    .unwrap();

    let summary = result.summary;
    println!(
        "Live physical-only probe: game={game_version}, module={}, names=reported={} accepted={} empty={} non_resident={} invalid_mapping={} partial={} mapping_changed={} transport_failed={} unreadable={} undecodable={}, objects=reported={} accepted={} empty={} non_resident={} invalid_mapping={} partial={} mapping_changed={} transport_failed={} unreadable={} undecodable={}, reflection_omissions={}",
        module.identity,
        summary.names_reported,
        summary.names_accepted,
        summary.names_empty,
        summary.names_non_resident,
        summary.names_invalid_mapping,
        summary.names_partial,
        summary.names_mapping_changed,
        summary.names_transport_failed,
        summary.names_unreadable,
        summary.names_undecodable,
        summary.objects_reported,
        summary.objects_accepted,
        summary.objects_empty,
        summary.objects_non_resident,
        summary.objects_invalid_mapping,
        summary.objects_partial,
        summary.objects_mapping_changed,
        summary.objects_transport_failed,
        summary.objects_unreadable,
        summary.objects_undecodable,
        summary.reflection_omissions,
    );
    assert!(summary.names_accepted > 0);
    assert!(summary.objects_accepted > 0);
    assert!(!result.capture.snapshot.packages.is_empty());
}
