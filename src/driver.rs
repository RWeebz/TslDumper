//! Read-only client for the existing kernel-driver TCP memory transport.

use parking_lot::Mutex;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
use std::time::{Duration, Instant};

const CMD_GET_MODULE_BASE: u8 = 0x06;
#[cfg(test)]
const CMD_GET_PROCESS_ID: u8 = 0x05;
const CMD_GET_DRIVER_INFO: u8 = 0x02;
const CMD_READ_MEMORY: u8 = 0x07;
const CMD_READ_MEMORY_V2: u8 = 0x0C;
const CMD_BATCH_READ_V2: u8 = 0x0D;
const STATUS_OK: u8 = 0x00;
const PACKET_ID_COMMAND: u8 = 0xAA;
const PACKET_ID_RESPONSE: u8 = 0xBB;
const XOR_KEY: &[u8] = b"MySecretKey12345";
const DRIVER_IO_TIMEOUT: Duration = Duration::from_secs(30);
const HIGH_VOLUME_DEBUG_INTERVAL: u64 = 10_000;
const LEGACY_READ_RETRIES: usize = 1;
pub const READ_PROTOCOL_VERSION: u8 = 2;
const DRIVER_INFO_SIZE: usize = 8;
pub const READ_RESULT_HEADER_SIZE: usize = 100;
pub const BATCH_RESULT_HEADER_SIZE: usize = 4;

pub const MAX_DATA_BUFFER: usize = 2 * 1024 * 1024;
const MAX_DIRECT_READ_BYTES: usize = MAX_DATA_BUFFER - READ_RESULT_HEADER_SIZE;

/// Conservative response budget for scattered batch reads. The protocol
/// permits 2 MiB, but the live transport is only proven reliable below a page.
pub const BATCH_SAFE_RESPONSE_BYTES: usize = 3_800;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriverReadProtocol {
    Legacy,
    ClassifiedV2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriverReadOutcome {
    Success,
    Partial,
    NonResident,
    Invalid,
    MappingChanged,
    PageTableReadFailed,
    ProcessUnavailable,
}

impl DriverReadOutcome {
    fn decode(value: u8) -> Result<Self, DriverError> {
        match value {
            0 => Ok(Self::Success),
            1 => Ok(Self::Partial),
            2 => Ok(Self::NonResident),
            3 => Ok(Self::Invalid),
            4 => Ok(Self::MappingChanged),
            5 => Ok(Self::PageTableReadFailed),
            6 => Ok(Self::ProcessUnavailable),
            _ => Err(DriverError::InvalidResponse),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriverMappingKind {
    None,
    Resident4K,
    Resident2M,
    Resident1G,
    Transition,
    Prototype,
    DemandZero,
    PagefileOrCompressed,
    Invalid,
    PageTableReadFailure,
}

impl DriverMappingKind {
    fn decode(value: u8) -> Result<Self, DriverError> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::Resident4K),
            2 => Ok(Self::Resident2M),
            3 => Ok(Self::Resident1G),
            4 => Ok(Self::Transition),
            5 => Ok(Self::Prototype),
            6 => Ok(Self::DemandZero),
            7 => Ok(Self::PagefileOrCompressed),
            8 => Ok(Self::Invalid),
            9 => Ok(Self::PageTableReadFailure),
            _ => Err(DriverError::InvalidResponse),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriverPagingLevel {
    None,
    Pml4,
    Pdpt,
    Pd,
    Pt,
    Prototype,
    PhysicalCopy,
}

impl DriverPagingLevel {
    fn decode(value: u8) -> Result<Self, DriverError> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::Pml4),
            2 => Ok(Self::Pdpt),
            3 => Ok(Self::Pd),
            4 => Ok(Self::Pt),
            5 => Ok(Self::Prototype),
            6 => Ok(Self::PhysicalCopy),
            _ => Err(DriverError::InvalidResponse),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriverPagingEvidence {
    pub mapping: DriverMappingKind,
    pub failing_level: DriverPagingLevel,
    pub retry_count: u8,
    pub raw_valid_mask: u8,
    pub nt_status: i32,
    pub physical_copy_transferred: u32,
    pub failing_address: u64,
    pub directory_table_base: u64,
    pub physical_address: u64,
    pub pml4e: u64,
    pub pdpte: u64,
    pub pde: u64,
    pub pte: u64,
    pub prototype_pte_address: u64,
    pub prototype_pte: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriverReadResult {
    pub outcome: DriverReadOutcome,
    pub requested: u32,
    pub transferred: u32,
    pub bytes: Vec<u8>,
    pub evidence: DriverPagingEvidence,
}

static DRIVER_REQUEST_SEQUENCE: AtomicU64 = AtomicU64::new(0);
static HIGH_VOLUME_REQUEST_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn xor_cipher(data: &[u8]) -> Vec<u8> {
    data.iter()
        .enumerate()
        .map(|(index, byte)| byte ^ XOR_KEY[index % XOR_KEY.len()])
        .collect()
}

fn direct_read_layout(address: u64, size: u64) -> Result<(u32, usize), DriverError> {
    let requested = u32::try_from(size).map_err(|_| DriverError::BufferTooLarge)?;
    if requested == 0 || address.checked_add(size).is_none() {
        return Err(DriverError::InvalidRequest);
    }
    let capacity = usize::try_from(requested).map_err(|_| DriverError::BufferTooLarge)?;
    Ok((requested, capacity))
}

fn direct_read_chunk_size(remaining: u64) -> Result<u32, DriverError> {
    u32::try_from(remaining.min(MAX_DIRECT_READ_BYTES as u64))
        .map_err(|_| DriverError::BufferTooLarge)
}

fn legacy_read_chunk_size(remaining: u64) -> Result<u32, DriverError> {
    u32::try_from(remaining.min(MAX_DATA_BUFFER as u64)).map_err(|_| DriverError::BufferTooLarge)
}

#[derive(Debug)]
pub enum DriverError {
    Io(std::io::Error),
    InvalidRequest,
    InvalidResponse,
    InvalidStatus(u8),
    LegacyReadFailed(u8),
    LegacyPartialRead { requested: u32, transferred: u32 },
    BufferTooLarge,
    UnsupportedProtocol(u8),
}

impl From<std::io::Error> for DriverError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl std::fmt::Display for DriverError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "driver I/O error: {error}"),
            Self::InvalidRequest => formatter.write_str("invalid driver request"),
            Self::InvalidResponse => formatter.write_str("invalid driver response"),
            Self::InvalidStatus(status) => {
                write!(formatter, "driver returned status 0x{status:02X}")
            }
            Self::LegacyReadFailed(status) => {
                write!(
                    formatter,
                    "legacy driver read failed with status 0x{status:02X}"
                )
            }
            Self::LegacyPartialRead {
                requested,
                transferred,
            } => write!(
                formatter,
                "legacy driver read returned 0x{transferred:X} of 0x{requested:X} bytes"
            ),
            Self::BufferTooLarge => formatter.write_str("driver buffer limit exceeded"),
            Self::UnsupportedProtocol(version) => write!(
                formatter,
                "kernel-driver protocol version {version} is unsupported; version {READ_PROTOCOL_VERSION} is required"
            ),
        }
    }
}

impl std::error::Error for DriverError {}

#[derive(Clone)]
pub struct DriverClient {
    stream: Arc<Mutex<TcpStream>>,
    read_gate: Arc<Mutex<()>>,
}

impl DriverClient {
    pub fn connect(address: &str) -> Result<Self, DriverError> {
        let started = Instant::now();
        let stream = TcpStream::connect(address)?;
        stream.set_read_timeout(Some(DRIVER_IO_TIMEOUT))?;
        stream.set_write_timeout(Some(DRIVER_IO_TIMEOUT))?;
        tracing::debug!(
            address,
            elapsed_ms = started.elapsed().as_millis(),
            "Kernel driver connection established"
        );
        Ok(Self {
            stream: Arc::new(Mutex::new(stream)),
            read_gate: Arc::new(Mutex::new(())),
        })
    }

    #[cfg(test)]
    pub fn get_process_id(&self, process_name: String) -> Result<u64, DriverError> {
        let (status, response) = self.send_command(CMD_GET_PROCESS_ID, process_name.as_bytes())?;
        require_ok(status)?;
        read_response_u64(&response)
    }

    pub fn negotiate_read_protocol(&self) -> Result<DriverReadProtocol, DriverError> {
        let (status, response) = self.send_command(CMD_GET_DRIVER_INFO, &[])?;
        require_ok(status)?;
        if response == b"1" {
            return Ok(DriverReadProtocol::Legacy);
        }
        if response.len() != DRIVER_INFO_SIZE || &response[..4] != b"KDRV" {
            return Err(DriverError::InvalidResponse);
        }
        let version = response[4];
        if version != READ_PROTOCOL_VERSION || response[5..].iter().any(|byte| *byte != 0) {
            return Err(DriverError::UnsupportedProtocol(version));
        }
        Ok(DriverReadProtocol::ClassifiedV2)
    }

    pub fn get_module_base(
        &self,
        process_id: u64,
        module_name: String,
    ) -> Result<u64, DriverError> {
        let mut request = Vec::with_capacity(8 + module_name.len() * 2);
        request.extend_from_slice(&process_id.to_le_bytes());
        for character in module_name.encode_utf16() {
            request.extend_from_slice(&character.to_le_bytes());
        }
        let (status, response) = self.send_command(CMD_GET_MODULE_BASE, &request)?;
        require_ok(status)?;
        read_response_u64(&response)
    }

    pub fn read_memory_result(
        &self,
        process_id: u64,
        address: u64,
        size: u64,
    ) -> Result<DriverReadResult, DriverError> {
        let (requested, capacity) = direct_read_layout(address, size)?;
        let _read = self.read_gate.lock();
        let mut output = Vec::new();
        output
            .try_reserve(capacity)
            .map_err(|_| DriverError::BufferTooLarge)?;
        let mut remaining = size;
        let mut cursor = address;
        let mut last = None;
        while remaining > 0 {
            let chunk_size = direct_read_chunk_size(remaining)?;
            let mut result =
                self.read_memory_chunk_command_scoped(process_id, cursor, chunk_size)?;
            output.append(&mut result.bytes);
            let complete =
                result.outcome == DriverReadOutcome::Success && result.transferred == chunk_size;
            last = Some(result);
            if !complete {
                break;
            }
            cursor = cursor
                .checked_add(chunk_size as u64)
                .ok_or(DriverError::InvalidResponse)?;
            remaining -= chunk_size as u64;
        }
        let mut result = last.ok_or(DriverError::InvalidResponse)?;
        result.requested = requested;
        result.transferred =
            u32::try_from(output.len()).map_err(|_| DriverError::BufferTooLarge)?;
        result.bytes = output;
        if result.transferred == result.requested {
            result.outcome = DriverReadOutcome::Success;
        } else if result.transferred > 0 {
            result.outcome = DriverReadOutcome::Partial;
        }
        Ok(result)
    }

    pub fn read_memory_legacy(
        &self,
        process_id: u64,
        address: u64,
        size: u64,
    ) -> Result<Vec<u8>, DriverError> {
        let (_, capacity) = direct_read_layout(address, size)?;
        let _read = self.read_gate.lock();
        let mut output = Vec::new();
        output
            .try_reserve(capacity)
            .map_err(|_| DriverError::BufferTooLarge)?;
        let mut remaining = size;
        let mut cursor = address;
        while remaining > 0 {
            let chunk_size = legacy_read_chunk_size(remaining)?;
            let mut bytes = self.read_memory_legacy_chunk(process_id, cursor, chunk_size)?;
            if bytes.len() > chunk_size as usize {
                return Err(DriverError::InvalidResponse);
            }
            if bytes.len() < chunk_size as usize {
                return Err(DriverError::LegacyPartialRead {
                    requested: chunk_size,
                    transferred: u32::try_from(bytes.len())
                        .map_err(|_| DriverError::InvalidResponse)?,
                });
            }
            output.append(&mut bytes);
            cursor = cursor
                .checked_add(u64::from(chunk_size))
                .ok_or(DriverError::InvalidResponse)?;
            remaining -= u64::from(chunk_size);
        }
        Ok(output)
    }

    fn read_memory_legacy_chunk(
        &self,
        process_id: u64,
        address: u64,
        size: u32,
    ) -> Result<Vec<u8>, DriverError> {
        let mut request = Vec::with_capacity(20);
        request.extend_from_slice(&process_id.to_le_bytes());
        request.extend_from_slice(&address.to_le_bytes());
        request.extend_from_slice(&size.to_le_bytes());
        for attempt in 0..=LEGACY_READ_RETRIES {
            let (status, response) = self.send_command(CMD_READ_MEMORY, &request)?;
            if status == STATUS_OK {
                return Ok(response);
            }
            if attempt == LEGACY_READ_RETRIES {
                return Err(DriverError::LegacyReadFailed(status));
            }
            tracing::debug!(
                process_id,
                address = format_args!("0x{address:016X}"),
                size,
                status,
                "Retrying transient legacy Kernel Driver read failure"
            );
        }
        unreachable!("bounded legacy read attempts always return")
    }

    /// Issues one version-2 read on a fresh TCP connection and closes that
    /// connection when the classified result has been received.
    #[cfg(test)]
    pub fn read_memory_result_command_scoped(
        &self,
        process_id: u64,
        address: u64,
        size: u32,
    ) -> Result<DriverReadResult, DriverError> {
        self.read_memory_result(process_id, address, size as u64)
    }

    fn read_memory_chunk_command_scoped(
        &self,
        process_id: u64,
        address: u64,
        size: u32,
    ) -> Result<DriverReadResult, DriverError> {
        let driver_address = self.stream.lock().peer_addr()?;
        let command_client = Self::connect(&driver_address.to_string())?;
        command_client.read_memory_chunk(process_id, address, size)
    }

    pub fn read_memory_batch_results(
        &self,
        process_id: u64,
        requests: &[(u64, u32)],
    ) -> Result<Vec<DriverReadResult>, DriverError> {
        if requests.is_empty() {
            return Ok(Vec::new());
        }
        if requests
            .iter()
            .any(|&(address, size)| size == 0 || address.checked_add(size as u64).is_none())
        {
            return Err(DriverError::InvalidRequest);
        }
        let _read = self.read_gate.lock();
        let count = u16::try_from(requests.len()).map_err(|_| DriverError::BufferTooLarge)?;
        let request_size = 16usize
            .checked_add(
                requests
                    .len()
                    .checked_mul(12)
                    .ok_or(DriverError::BufferTooLarge)?,
            )
            .ok_or(DriverError::BufferTooLarge)?;
        let requested_payload_size = requests
            .iter()
            .try_fold(0usize, |total, (_, size)| total.checked_add(*size as usize))
            .ok_or(DriverError::BufferTooLarge)?;
        let maximum_response_size = BATCH_RESULT_HEADER_SIZE
            .checked_add(
                requests
                    .len()
                    .checked_mul(READ_RESULT_HEADER_SIZE)
                    .ok_or(DriverError::BufferTooLarge)?,
            )
            .and_then(|size| size.checked_add(requested_payload_size))
            .ok_or(DriverError::BufferTooLarge)?;
        if request_size > MAX_DATA_BUFFER || maximum_response_size > MAX_DATA_BUFFER {
            return Err(DriverError::BufferTooLarge);
        }

        let mut request = Vec::with_capacity(request_size + 6);
        request.push(READ_PROTOCOL_VERSION);
        request.extend_from_slice(&[0; 3]);
        request.extend_from_slice(&process_id.to_le_bytes());
        request.extend_from_slice(&count.to_le_bytes());
        request.extend_from_slice(&[0; 2]);
        for &(address, size) in requests {
            request.extend_from_slice(&address.to_le_bytes());
            request.extend_from_slice(&size.to_le_bytes());
        }
        let (status, response) = self.send_command(CMD_BATCH_READ_V2, &request)?;
        require_ok(status)?;
        if response.len() < BATCH_RESULT_HEADER_SIZE
            || response[0] != READ_PROTOCOL_VERSION
            || response[1] != 0
            || u16::from_le_bytes([response[2], response[3]]) != count
        {
            return Err(DriverError::InvalidResponse);
        }

        let mut cursor = BATCH_RESULT_HEADER_SIZE;
        let mut results = Vec::with_capacity(requests.len());
        for &(_, expected) in requests {
            results.push(parse_read_result(&response, &mut cursor, expected)?);
        }
        if cursor != response.len() {
            return Err(DriverError::InvalidResponse);
        }
        Ok(results)
    }

    fn read_memory_chunk(
        &self,
        process_id: u64,
        address: u64,
        size: u32,
    ) -> Result<DriverReadResult, DriverError> {
        let mut request = Vec::with_capacity(24);
        request.push(READ_PROTOCOL_VERSION);
        request.extend_from_slice(&[0; 3]);
        request.extend_from_slice(&process_id.to_le_bytes());
        request.extend_from_slice(&address.to_le_bytes());
        request.extend_from_slice(&size.to_le_bytes());
        let (status, response) = self.send_command(CMD_READ_MEMORY_V2, &request)?;
        require_ok(status)?;
        let mut cursor = 0usize;
        let result = parse_read_result(&response, &mut cursor, size)?;
        if cursor != response.len() {
            return Err(DriverError::InvalidResponse);
        }
        Ok(result)
    }

    fn send_command(&self, command_id: u8, data: &[u8]) -> Result<(u8, Vec<u8>), DriverError> {
        if data.len() > MAX_DATA_BUFFER {
            return Err(DriverError::BufferTooLarge);
        }
        let request_id = DRIVER_REQUEST_SEQUENCE.fetch_add(1, Ordering::Relaxed) + 1;
        let high_volume = matches!(
            command_id,
            CMD_READ_MEMORY | CMD_READ_MEMORY_V2 | CMD_BATCH_READ_V2
        );
        let high_volume_id =
            high_volume.then(|| HIGH_VOLUME_REQUEST_SEQUENCE.fetch_add(1, Ordering::Relaxed) + 1);
        let log_request = !high_volume
            || high_volume_id.is_some_and(|id| id == 1 || id % HIGH_VOLUME_DEBUG_INTERVAL == 0);
        let command = command_name(command_id);
        let started = Instant::now();
        if log_request {
            tracing::debug!(
                request_id,
                high_volume_id,
                command,
                request_bytes = data.len(),
                "Kernel driver request started"
            );
        }

        let mut packet = Vec::with_capacity(6 + data.len());
        packet.push(PACKET_ID_COMMAND);
        packet.push(command_id);
        packet.extend_from_slice(&(data.len() as u32).to_le_bytes());
        packet.extend_from_slice(data);

        let mut stream = self.stream.lock();
        stream.write_all(&xor_cipher(&packet))?;
        stream.flush()?;

        let mut encrypted_header = [0u8; 6];
        stream.read_exact(&mut encrypted_header)?;
        let preview = xor_cipher(&encrypted_header);
        if preview[0] != PACKET_ID_RESPONSE {
            return Err(DriverError::InvalidResponse);
        }
        let response_size = u32::from_le_bytes(
            preview[2..6]
                .try_into()
                .map_err(|_| DriverError::InvalidResponse)?,
        ) as usize;
        if response_size > MAX_DATA_BUFFER {
            return Err(DriverError::BufferTooLarge);
        }

        let (status, response) = if response_size == 0 {
            (preview[1], Vec::new())
        } else {
            let mut encrypted_data = vec![0u8; response_size];
            stream.read_exact(&mut encrypted_data)?;
            let mut encrypted_response = encrypted_header.to_vec();
            encrypted_response.extend_from_slice(&encrypted_data);
            let response = xor_cipher(&encrypted_response);
            if response[0] != PACKET_ID_RESPONSE || response.len() != response_size + 6 {
                return Err(DriverError::InvalidResponse);
            }
            (response[1], response[6..].to_vec())
        };
        if log_request {
            tracing::debug!(
                request_id,
                high_volume_id,
                command,
                status,
                response_bytes = response.len(),
                elapsed_ms = started.elapsed().as_millis(),
                "Kernel driver request completed"
            );
        }
        Ok((status, response))
    }
}

fn require_ok(status: u8) -> Result<(), DriverError> {
    if status == STATUS_OK {
        Ok(())
    } else {
        Err(DriverError::InvalidStatus(status))
    }
}

fn read_response_u64(response: &[u8]) -> Result<u64, DriverError> {
    let bytes: [u8; 8] = response
        .try_into()
        .map_err(|_| DriverError::InvalidResponse)?;
    Ok(u64::from_le_bytes(bytes))
}

fn command_name(command_id: u8) -> &'static str {
    match command_id {
        CMD_GET_MODULE_BASE => "get_module_base",
        #[cfg(test)]
        CMD_GET_PROCESS_ID => "get_process_id",
        CMD_GET_DRIVER_INFO => "get_driver_info",
        CMD_READ_MEMORY => "read_memory",
        CMD_READ_MEMORY_V2 => "read_memory_v2",
        CMD_BATCH_READ_V2 => "batch_read_v2",
        _ => "unknown",
    }
}

fn parse_read_result(
    response: &[u8],
    cursor: &mut usize,
    expected_requested: u32,
) -> Result<DriverReadResult, DriverError> {
    let header = response
        .get(*cursor..cursor.saturating_add(READ_RESULT_HEADER_SIZE))
        .ok_or(DriverError::InvalidResponse)?;
    if header[0] != READ_PROTOCOL_VERSION
        || u16::from_le_bytes([header[6], header[7]]) as usize != READ_RESULT_HEADER_SIZE
        || header[5] & !0x1F != 0
        || u32::from_le_bytes(
            header[24..28]
                .try_into()
                .map_err(|_| DriverError::InvalidResponse)?,
        ) != 0
    {
        return Err(DriverError::InvalidResponse);
    }
    let outcome = DriverReadOutcome::decode(header[1])?;
    let mapping = DriverMappingKind::decode(header[2])?;
    let failing_level = DriverPagingLevel::decode(header[3])?;
    let requested = u32::from_le_bytes(
        header[12..16]
            .try_into()
            .map_err(|_| DriverError::InvalidResponse)?,
    );
    let transferred = u32::from_le_bytes(
        header[16..20]
            .try_into()
            .map_err(|_| DriverError::InvalidResponse)?,
    );
    if requested != expected_requested || transferred > requested {
        return Err(DriverError::InvalidResponse);
    }
    match outcome {
        DriverReadOutcome::Success if transferred != requested => {
            return Err(DriverError::InvalidResponse);
        }
        DriverReadOutcome::Partial if transferred == 0 || transferred == requested => {
            return Err(DriverError::InvalidResponse);
        }
        DriverReadOutcome::NonResident
        | DriverReadOutcome::Invalid
        | DriverReadOutcome::MappingChanged
        | DriverReadOutcome::PageTableReadFailed
        | DriverReadOutcome::ProcessUnavailable
            if transferred != 0 =>
        {
            return Err(DriverError::InvalidResponse);
        }
        _ => {}
    }
    let data_start = cursor.saturating_add(READ_RESULT_HEADER_SIZE);
    let data_end = data_start
        .checked_add(transferred as usize)
        .ok_or(DriverError::InvalidResponse)?;
    let bytes = response
        .get(data_start..data_end)
        .ok_or(DriverError::InvalidResponse)?
        .to_vec();
    let u64_at = |offset: usize| {
        header[offset..offset + 8]
            .try_into()
            .map(u64::from_le_bytes)
            .map_err(|_| DriverError::InvalidResponse)
    };
    let evidence = DriverPagingEvidence {
        mapping,
        failing_level,
        retry_count: header[4],
        raw_valid_mask: header[5],
        nt_status: i32::from_le_bytes(
            header[8..12]
                .try_into()
                .map_err(|_| DriverError::InvalidResponse)?,
        ),
        physical_copy_transferred: u32::from_le_bytes(
            header[20..24]
                .try_into()
                .map_err(|_| DriverError::InvalidResponse)?,
        ),
        failing_address: u64_at(28)?,
        directory_table_base: u64_at(36)?,
        physical_address: u64_at(44)?,
        pml4e: u64_at(52)?,
        pdpte: u64_at(60)?,
        pde: u64_at(68)?,
        pte: u64_at(76)?,
        prototype_pte_address: u64_at(84)?,
        prototype_pte: u64_at(92)?,
    };
    *cursor = data_end;
    Ok(DriverReadResult {
        outcome,
        requested,
        transferred,
        bytes,
        evidence,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    fn encoded_result(outcome: u8, mapping: u8, requested: u32, bytes: &[u8]) -> Vec<u8> {
        let mut header = vec![0u8; READ_RESULT_HEADER_SIZE];
        header[0] = READ_PROTOCOL_VERSION;
        header[1] = outcome;
        header[2] = mapping;
        header[3] = 4;
        header[4] = 1;
        header[5] = 0x0F;
        header[6..8].copy_from_slice(&(READ_RESULT_HEADER_SIZE as u16).to_le_bytes());
        header[8..12].copy_from_slice(&0i32.to_le_bytes());
        header[12..16].copy_from_slice(&requested.to_le_bytes());
        header[16..20].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
        header[20..24].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
        header[28..36].copy_from_slice(&0x5000_1000u64.to_le_bytes());
        header[36..44].copy_from_slice(&0x1234_5000u64.to_le_bytes());
        header[44..52].copy_from_slice(&0xABCD_0000u64.to_le_bytes());
        header[52..60].copy_from_slice(&0x1001u64.to_le_bytes());
        header[60..68].copy_from_slice(&0x2001u64.to_le_bytes());
        header[68..76].copy_from_slice(&0x3001u64.to_le_bytes());
        header[76..84].copy_from_slice(&0x4001u64.to_le_bytes());
        header.extend_from_slice(bytes);
        header
    }

    // The arguments map one-for-one to the wire-format header fields used by
    // protocol fixtures, so keeping them explicit makes malformed cases clear.
    #[allow(clippy::too_many_arguments)]
    fn encoded_result_with_evidence(
        outcome: u8,
        mapping: u8,
        failing_level: u8,
        retry_count: u8,
        raw_valid_mask: u8,
        nt_status: i32,
        requested: u32,
        physical_copy: u32,
        failing_address: u64,
        directory_table_base: u64,
        physical_address: u64,
        pml4e: u64,
        pdpte: u64,
        pde: u64,
        pte: u64,
        prototype_pte_address: u64,
        prototype_pte: u64,
        bytes: &[u8],
    ) -> Vec<u8> {
        let mut header = vec![0u8; READ_RESULT_HEADER_SIZE];
        header[0] = READ_PROTOCOL_VERSION;
        header[1] = outcome;
        header[2] = mapping;
        header[3] = failing_level;
        header[4] = retry_count;
        header[5] = raw_valid_mask;
        header[6..8].copy_from_slice(&(READ_RESULT_HEADER_SIZE as u16).to_le_bytes());
        header[8..12].copy_from_slice(&nt_status.to_le_bytes());
        header[12..16].copy_from_slice(&requested.to_le_bytes());
        header[16..20].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
        header[20..24].copy_from_slice(&physical_copy.to_le_bytes());
        header[28..36].copy_from_slice(&failing_address.to_le_bytes());
        header[36..44].copy_from_slice(&directory_table_base.to_le_bytes());
        header[44..52].copy_from_slice(&physical_address.to_le_bytes());
        header[52..60].copy_from_slice(&pml4e.to_le_bytes());
        header[60..68].copy_from_slice(&pdpte.to_le_bytes());
        header[68..76].copy_from_slice(&pde.to_le_bytes());
        header[76..84].copy_from_slice(&pte.to_le_bytes());
        header[84..92].copy_from_slice(&prototype_pte_address.to_le_bytes());
        header[92..100].copy_from_slice(&prototype_pte.to_le_bytes());
        header.extend_from_slice(bytes);
        header
    }

    #[test]
    fn command_scoped_read_memory_v2_uses_a_fresh_connection_and_returns_classified_result() {
        const SUCCESS: u8 = 0;
        const RESIDENT_4K: u8 = 1;
        const PT_LEVEL: u8 = 4;
        const ALL_PAGE_TABLE_ENTRIES_VALID: u8 = 0x0F;
        const PROCESS_ID: u64 = 0x1122_3344;
        const ADDRESS: u64 = 0x7FFE_1000;
        const SIZE: u32 = 4;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let driver_address = listener.local_addr().unwrap().to_string();
        let response = encoded_result_with_evidence(
            SUCCESS,
            RESIDENT_4K,
            PT_LEVEL,
            0,
            ALL_PAGE_TABLE_ENTRIES_VALID,
            0,
            SIZE,
            SIZE,
            ADDRESS,
            0x1234_5000,
            0xABCD_0000,
            0x1001,
            0x2001,
            0x3001,
            0x4001,
            0,
            0,
            &[0xDE, 0xAD, 0xBE, 0xEF],
        );
        let server = thread::spawn(move || {
            let (_persistent_connection, _) = listener.accept().unwrap();
            let (mut command_connection, _) = listener.accept().unwrap();

            let mut encrypted_header = [0u8; 6];
            command_connection
                .read_exact(&mut encrypted_header)
                .unwrap();
            let header = xor_cipher(&encrypted_header);
            assert_eq!(header[0], PACKET_ID_COMMAND);
            assert_eq!(header[1], CMD_READ_MEMORY_V2);
            assert_eq!(u32::from_le_bytes(header[2..6].try_into().unwrap()), 24);

            let mut encrypted_request = vec![0u8; 24];
            command_connection
                .read_exact(&mut encrypted_request)
                .unwrap();
            let mut encrypted_packet = encrypted_header.to_vec();
            encrypted_packet.extend_from_slice(&encrypted_request);
            let request = xor_cipher(&encrypted_packet);
            assert_eq!(request[6], READ_PROTOCOL_VERSION);
            assert_eq!(&request[7..10], &[0; 3]);
            assert_eq!(
                u64::from_le_bytes(request[10..18].try_into().unwrap()),
                PROCESS_ID
            );
            assert_eq!(
                u64::from_le_bytes(request[18..26].try_into().unwrap()),
                ADDRESS
            );
            assert_eq!(
                u32::from_le_bytes(request[26..30].try_into().unwrap()),
                SIZE
            );

            let mut response_packet = Vec::with_capacity(6 + response.len());
            response_packet.push(PACKET_ID_RESPONSE);
            response_packet.push(STATUS_OK);
            response_packet.extend_from_slice(&(response.len() as u32).to_le_bytes());
            response_packet.extend_from_slice(&response);
            command_connection
                .write_all(&xor_cipher(&response_packet))
                .unwrap();
        });

        let client = DriverClient::connect(&driver_address).unwrap();
        let clone = client.clone();
        assert!(
            Arc::ptr_eq(&client.read_gate, &clone.read_gate),
            "DriverClient clones must share the single-flight read gate",
        );
        let result = client
            .read_memory_result_command_scoped(PROCESS_ID, ADDRESS, SIZE)
            .unwrap();

        assert_eq!(result.outcome, DriverReadOutcome::Success);
        assert_eq!(result.requested, SIZE);
        assert_eq!(result.transferred, SIZE);
        assert_eq!(result.bytes, vec![0xDE, 0xAD, 0xBE, 0xEF]);
        assert_eq!(result.evidence.mapping, DriverMappingKind::Resident4K);
        assert_eq!(result.evidence.failing_address, ADDRESS);
        server.join().unwrap();
    }

    #[test]
    fn legacy_read_memory_returns_an_exact_payload_over_the_persistent_direct_command() {
        const PROCESS_ID: u64 = 0x1122_3344;
        const ADDRESS: u64 = 0x7FFE_1000;
        const SIZE: u32 = 4;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let driver_address = listener.local_addr().unwrap().to_string();
        let server = thread::spawn(move || {
            let (mut command_connection, _) = listener.accept().unwrap();

            let mut encrypted_header = [0u8; 6];
            command_connection
                .read_exact(&mut encrypted_header)
                .unwrap();
            let header = xor_cipher(&encrypted_header);
            assert_eq!(header[0], PACKET_ID_COMMAND);
            assert_eq!(header[1], 0x07);
            assert_eq!(u32::from_le_bytes(header[2..6].try_into().unwrap()), 20);

            let mut encrypted_request = vec![0u8; 20];
            command_connection
                .read_exact(&mut encrypted_request)
                .unwrap();
            let mut encrypted_packet = encrypted_header.to_vec();
            encrypted_packet.extend_from_slice(&encrypted_request);
            let request = xor_cipher(&encrypted_packet);
            assert_eq!(
                u64::from_le_bytes(request[6..14].try_into().unwrap()),
                PROCESS_ID
            );
            assert_eq!(
                u64::from_le_bytes(request[14..22].try_into().unwrap()),
                ADDRESS
            );
            assert_eq!(
                u32::from_le_bytes(request[22..26].try_into().unwrap()),
                SIZE
            );

            let bytes = [0xDE, 0xAD, 0xBE, 0xEF];
            let mut response = Vec::with_capacity(6 + bytes.len());
            response.push(PACKET_ID_RESPONSE);
            response.push(STATUS_OK);
            response.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            response.extend_from_slice(&bytes);
            command_connection
                .write_all(&xor_cipher(&response))
                .unwrap();
        });

        let client = DriverClient::connect(&driver_address).unwrap();
        let bytes = client
            .read_memory_legacy(PROCESS_ID, ADDRESS, u64::from(SIZE))
            .unwrap();

        assert_eq!(bytes, vec![0xDE, 0xAD, 0xBE, 0xEF]);
        server.join().unwrap();
    }

    #[test]
    fn legacy_read_memory_preserves_an_explicit_driver_read_failure() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let driver_address = listener.local_addr().unwrap().to_string();
        let server = thread::spawn(move || {
            let (mut command_connection, _) = listener.accept().unwrap();
            for _ in 0..=LEGACY_READ_RETRIES {
                let mut request = [0u8; 26];
                command_connection.read_exact(&mut request).unwrap();

                let response = [PACKET_ID_RESPONSE, 0x01, 0, 0, 0, 0];
                command_connection
                    .write_all(&xor_cipher(&response))
                    .unwrap();
            }
        });

        let client = DriverClient::connect(&driver_address).unwrap();
        let error = client.read_memory_legacy(7, 0x1000, 4).unwrap_err();

        assert!(matches!(error, DriverError::LegacyReadFailed(0x01)));
        server.join().unwrap();
    }

    #[test]
    fn legacy_read_memory_retries_one_transient_driver_failure() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let driver_address = listener.local_addr().unwrap().to_string();
        let server = thread::spawn(move || {
            let (mut command_connection, _) = listener.accept().unwrap();
            let mut request = [0u8; 26];
            command_connection.read_exact(&mut request).unwrap();
            let failed = [PACKET_ID_RESPONSE, 0x01, 0, 0, 0, 0];
            command_connection.write_all(&xor_cipher(&failed)).unwrap();

            command_connection.read_exact(&mut request).unwrap();
            let bytes = [0xDE, 0xAD, 0xBE, 0xEF];
            let mut succeeded = Vec::with_capacity(6 + bytes.len());
            succeeded.push(PACKET_ID_RESPONSE);
            succeeded.push(STATUS_OK);
            succeeded.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            succeeded.extend_from_slice(&bytes);
            command_connection
                .write_all(&xor_cipher(&succeeded))
                .unwrap();
        });

        let client = DriverClient::connect(&driver_address).unwrap();

        assert_eq!(
            client.read_memory_legacy(7, 0x1000, 4).unwrap(),
            vec![0xDE, 0xAD, 0xBE, 0xEF]
        );
        server.join().unwrap();
    }

    #[test]
    fn legacy_read_memory_rejects_a_short_successful_payload() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let driver_address = listener.local_addr().unwrap().to_string();
        let server = thread::spawn(move || {
            let (mut command_connection, _) = listener.accept().unwrap();
            let mut request = [0u8; 26];
            command_connection.read_exact(&mut request).unwrap();

            let payload = [0xAA, 0xBB];
            let mut response = Vec::with_capacity(6 + payload.len());
            response.push(PACKET_ID_RESPONSE);
            response.push(STATUS_OK);
            response.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            response.extend_from_slice(&payload);
            command_connection
                .write_all(&xor_cipher(&response))
                .unwrap();
        });

        let client = DriverClient::connect(&driver_address).unwrap();
        let error = client.read_memory_legacy(7, 0x1000, 4).unwrap_err();

        assert!(matches!(
            error,
            DriverError::LegacyPartialRead {
                requested: 4,
                transferred: 2
            }
        ));
        server.join().unwrap();
    }

    #[test]
    fn protocol_negotiation_selects_legacy_reads_for_the_version_one_driver() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let driver_address = listener.local_addr().unwrap().to_string();
        let server = thread::spawn(move || {
            let (mut connection, _) = listener.accept().unwrap();
            let mut encrypted_request = [0u8; 6];
            connection.read_exact(&mut encrypted_request).unwrap();
            let request = xor_cipher(&encrypted_request);
            assert_eq!(
                request,
                [PACKET_ID_COMMAND, CMD_GET_DRIVER_INFO, 0, 0, 0, 0]
            );

            let response = [PACKET_ID_RESPONSE, STATUS_OK, 1, 0, 0, 0, b'1'];
            connection.write_all(&xor_cipher(&response)).unwrap();
        });

        let client = DriverClient::connect(&driver_address).unwrap();

        assert_eq!(
            client.negotiate_read_protocol().unwrap(),
            DriverReadProtocol::Legacy
        );
        server.join().unwrap();
    }

    #[test]
    fn direct_read_sizes_are_rejected_or_divided_without_truncation() {
        assert!(matches!(
            direct_read_layout(0x1000, 0),
            Err(DriverError::InvalidRequest)
        ));
        assert!(matches!(
            direct_read_layout(0, u32::MAX as u64 + 1),
            Err(DriverError::BufferTooLarge)
        ));
        assert!(matches!(
            direct_read_layout(u64::MAX - 3, 8),
            Err(DriverError::InvalidRequest)
        ));
        assert_eq!(
            direct_read_layout(0, u32::MAX as u64).unwrap(),
            (u32::MAX, u32::MAX as usize)
        );

        let total = MAX_DIRECT_READ_BYTES as u64 + 1;
        let first = direct_read_chunk_size(total).unwrap();
        let second = direct_read_chunk_size(total - first as u64).unwrap();
        assert_eq!(first as usize, MAX_DIRECT_READ_BYTES);
        assert_eq!(second, 1);
        assert_eq!(
            first as usize + READ_RESULT_HEADER_SIZE,
            MAX_DATA_BUFFER,
            "a direct response must include its classified-result header",
        );
    }

    #[test]
    fn versioned_result_accepts_a_physically_read_all_zero_value() {
        let response = encoded_result(0, 1, 8, &[0; 8]);
        let mut cursor = 0;
        let result = parse_read_result(&response, &mut cursor, 8).unwrap();

        assert_eq!(result.outcome, DriverReadOutcome::Success);
        assert_eq!(result.bytes, vec![0; 8]);
        assert_eq!(result.evidence.mapping, DriverMappingKind::Resident4K);
        assert_eq!(cursor, response.len());
    }

    #[test]
    fn versioned_result_preserves_nonresident_evidence_without_payload() {
        let response = encoded_result(2, 6, 8, &[]);
        let mut cursor = 0;
        let result = parse_read_result(&response, &mut cursor, 8).unwrap();

        assert_eq!(result.outcome, DriverReadOutcome::NonResident);
        assert_eq!(result.transferred, 0);
        assert!(result.bytes.is_empty());
        assert_eq!(result.evidence.mapping, DriverMappingKind::DemandZero);
        assert_eq!(result.evidence.failing_address, 0x5000_1000);
    }

    #[test]
    fn versioned_result_rejects_inconsistent_or_unknown_contract_values() {
        let mut truncated_success = encoded_result(0, 1, 8, &[0; 4]);
        let mut cursor = 0;
        assert!(parse_read_result(&truncated_success, &mut cursor, 8).is_err());

        truncated_success[1] = 0xFF;
        let mut cursor = 0;
        assert!(parse_read_result(&truncated_success, &mut cursor, 8).is_err());

        let mut wrong_version = encoded_result(2, 6, 8, &[]);
        wrong_version[0] = 1;
        let mut cursor = 0;
        assert!(parse_read_result(&wrong_version, &mut cursor, 8).is_err());
    }

    // ── Ticket 01: Deterministic physical paging repro ──

    const CR3: u64 = 0x8765_4000;
    const RESIDENT_PHYSICAL: u64 = 0xA000_8000;
    const VIRTUAL_ADDRESS: u64 = 0x7FFE_1000;

    const PML4E_VALID: u64 = 0x0000_0000_0200_1067;
    const PDPTE_VALID: u64 = 0x0000_0000_0300_2067;
    const PDE_VALID: u64 = 0x0000_0000_0400_3067;
    const PTE_RESIDENT: u64 = 0x0000_000A_0008_0867;
    const PTE_DEMAND_ZERO: u64 = 0x0000_0000_0000_0000;
    const PDPTE_1G: u64 = 0x0000_000C_0000_08E7;
    const PDE_2M: u64 = 0x0000_000B_0000_08E7;

    fn decoded<F>(response: &[u8], requested: u32, assert: F) -> DriverReadResult
    where
        F: FnOnce(&DriverReadResult),
    {
        let mut cursor = 0;
        let result = parse_read_result(response, &mut cursor, requested).unwrap();
        assert_eq!(cursor, response.len());
        assert(&result);
        result
    }

    #[test]
    fn deterministic_resident_4k_page_walk_captures_all_paging_evidence() {
        let response = encoded_result_with_evidence(
            0,
            1,
            4,
            0,
            0x0F,
            0,
            64,
            64,
            VIRTUAL_ADDRESS,
            CR3,
            RESIDENT_PHYSICAL,
            PML4E_VALID,
            PDPTE_VALID,
            PDE_VALID,
            PTE_RESIDENT,
            0,
            0,
            &[0xDE; 64],
        );

        let result = decoded(&response, 64, |r| {
            assert_eq!(r.outcome, DriverReadOutcome::Success);
            assert_eq!(r.evidence.mapping, DriverMappingKind::Resident4K);
            assert_eq!(r.evidence.failing_level, DriverPagingLevel::Pt);
            assert_eq!(r.evidence.nt_status, 0);
            assert_eq!(r.evidence.physical_copy_transferred, 64);
        });

        assert_eq!(result.evidence.failing_address, VIRTUAL_ADDRESS);
        assert_eq!(result.evidence.directory_table_base, CR3);
        assert_eq!(result.evidence.physical_address, RESIDENT_PHYSICAL);
        assert_eq!(result.evidence.pml4e, PML4E_VALID);
        assert_eq!(result.evidence.pdpte, PDPTE_VALID);
        assert_eq!(result.evidence.pde, PDE_VALID);
        assert_eq!(result.evidence.pte, PTE_RESIDENT);
        assert_eq!(result.bytes, vec![0xDE; 64]);
        assert_eq!(result.transferred, 64);
        assert_eq!(result.requested, 64);
    }

    #[test]
    fn deterministic_demand_zero_page_captures_all_non_resident_evidence() {
        let response = encoded_result_with_evidence(
            2,
            6,
            4,
            0,
            0x03,
            0,
            64,
            0,
            VIRTUAL_ADDRESS,
            CR3,
            0,
            PML4E_VALID,
            PDPTE_VALID,
            PDE_VALID,
            PTE_DEMAND_ZERO,
            0,
            0,
            &[],
        );

        let result = decoded(&response, 64, |r| {
            assert_eq!(r.outcome, DriverReadOutcome::NonResident);
            assert_eq!(r.evidence.mapping, DriverMappingKind::DemandZero);
            assert_eq!(r.evidence.failing_level, DriverPagingLevel::Pt);
            assert_eq!(r.transferred, 0);
        });

        assert_eq!(result.evidence.failing_address, VIRTUAL_ADDRESS);
        assert_eq!(result.evidence.directory_table_base, CR3);
        assert_eq!(result.evidence.pml4e, PML4E_VALID);
        assert_eq!(result.evidence.pml4e & 1, 1);
        assert_eq!(result.evidence.pdpte, PDPTE_VALID);
        assert_eq!(result.evidence.pdpte & 1, 1);
        assert_eq!(result.evidence.pde, PDE_VALID);
        assert_eq!(result.evidence.pde & 1, 1);
        assert_eq!(result.evidence.pte, PTE_DEMAND_ZERO);
        assert_eq!(result.evidence.pte & 1, 0);
        assert!(result.bytes.is_empty());
    }

    #[test]
    fn deterministic_untouched_page_becomes_readable_after_target_touch() {
        let demand_zero = encoded_result_with_evidence(
            2,
            6,
            4,
            0,
            0x03,
            0,
            64,
            0,
            VIRTUAL_ADDRESS,
            CR3,
            0,
            PML4E_VALID,
            PDPTE_VALID,
            PDE_VALID,
            PTE_DEMAND_ZERO,
            0,
            0,
            &[],
        );
        let result = decoded(&demand_zero, 64, |r| {
            assert_eq!(r.outcome, DriverReadOutcome::NonResident);
            assert_eq!(r.bytes.len(), 0);
        });
        assert_eq!(result.evidence.pte, PTE_DEMAND_ZERO);
        assert_eq!(result.evidence.pte & 1, 0);

        let resident = encoded_result_with_evidence(
            0,
            1,
            4,
            0,
            0x0F,
            0,
            64,
            64,
            VIRTUAL_ADDRESS,
            CR3,
            RESIDENT_PHYSICAL,
            PML4E_VALID,
            PDPTE_VALID,
            PDE_VALID,
            PTE_RESIDENT,
            0,
            0,
            &[0xCC; 64],
        );
        let result = decoded(&resident, 64, |r| {
            assert_eq!(r.outcome, DriverReadOutcome::Success);
        });
        assert_eq!(result.evidence.pte, PTE_RESIDENT);
        assert_eq!(result.evidence.pte & 1, 1);
        assert_eq!(result.evidence.physical_address, RESIDENT_PHYSICAL);
        assert_eq!(result.bytes, vec![0xCC; 64]);
    }

    // ── Ticket 02: Classify physical page-walk outcomes ──

    #[test]
    fn every_driver_mapping_kind_encodes_and_decodes_with_correct_page_table_evidence() {
        let cases: &[(u8, DriverMappingKind, &str)] = &[
            (1, DriverMappingKind::Resident4K, "Resident4K"),
            (2, DriverMappingKind::Resident2M, "Resident2M"),
            (3, DriverMappingKind::Resident1G, "Resident1G"),
            (4, DriverMappingKind::Transition, "Transition"),
            (5, DriverMappingKind::Prototype, "Prototype"),
            (6, DriverMappingKind::DemandZero, "DemandZero"),
            (
                7,
                DriverMappingKind::PagefileOrCompressed,
                "PagefileOrCompressed",
            ),
            (8, DriverMappingKind::Invalid, "Invalid"),
            (
                9,
                DriverMappingKind::PageTableReadFailure,
                "PageTableReadFailure",
            ),
        ];

        for &(code, variant, label) in cases {
            let decoded = DriverMappingKind::decode(code).expect(label);
            assert_eq!(decoded, variant, "mapping kind {label} decode mismatch");
        }

        let unknown = DriverMappingKind::decode(0xFF);
        assert!(unknown.is_err(), "unknown mapping kind must fail");
    }

    #[test]
    fn every_driver_paging_level_encodes_and_decodes_for_page_walk_diagnostics() {
        let cases: &[(u8, DriverPagingLevel, &str)] = &[
            (1, DriverPagingLevel::Pml4, "Pml4"),
            (2, DriverPagingLevel::Pdpt, "Pdpt"),
            (3, DriverPagingLevel::Pd, "Pd"),
            (4, DriverPagingLevel::Pt, "Pt"),
            (5, DriverPagingLevel::Prototype, "Prototype"),
            (6, DriverPagingLevel::PhysicalCopy, "PhysicalCopy"),
        ];

        for &(code, variant, label) in cases {
            let decoded = DriverPagingLevel::decode(code).expect(label);
            assert_eq!(decoded, variant, "paging level {label} decode mismatch");
        }

        let unknown = DriverPagingLevel::decode(0xFF);
        assert!(unknown.is_err(), "unknown paging level must fail");
    }

    #[test]
    fn every_driver_read_outcome_encodes_and_decodes_with_consistency_validation() {
        let cases: &[(u8, DriverReadOutcome, &str)] = &[
            (0, DriverReadOutcome::Success, "Success"),
            (1, DriverReadOutcome::Partial, "Partial"),
            (2, DriverReadOutcome::NonResident, "NonResident"),
            (3, DriverReadOutcome::Invalid, "Invalid"),
            (4, DriverReadOutcome::MappingChanged, "MappingChanged"),
            (
                5,
                DriverReadOutcome::PageTableReadFailed,
                "PageTableReadFailed",
            ),
            (
                6,
                DriverReadOutcome::ProcessUnavailable,
                "ProcessUnavailable",
            ),
        ];

        for &(code, variant, label) in cases {
            let decoded = DriverReadOutcome::decode(code).expect(label);
            assert_eq!(decoded, variant, "read outcome {label} decode mismatch");
        }

        let unknown = DriverReadOutcome::decode(0xFF);
        assert!(unknown.is_err(), "unknown read outcome must fail");
    }

    #[test]
    fn complete_page_walk_round_trip_covers_resident_4k_2m_and_1g_mappings() {
        let cases: &[(&str, u8, u64, u64, u32)] = &[
            ("4KiB resident", 1, PTE_RESIDENT, RESIDENT_PHYSICAL, 64),
            ("2MiB resident", 2, PDE_2M, 0x0B00_0000_0000, 128),
            ("1GiB resident", 3, PDPTE_1G, 0x0C00_0000_0000, 256),
        ];

        for &(label, mapping, pte_value, physical, payload_size) in cases {
            let response = encoded_result_with_evidence(
                0,
                mapping,
                4,
                0,
                0x0F,
                0,
                payload_size,
                payload_size,
                VIRTUAL_ADDRESS,
                CR3,
                physical,
                PML4E_VALID,
                PDPTE_VALID,
                PDE_VALID,
                pte_value,
                0,
                0,
                &vec![0xEF; payload_size as usize],
            );

            let result = decoded(&response, payload_size, |r| {
                assert_eq!(r.outcome, DriverReadOutcome::Success, "{label}");
                assert_eq!(
                    r.evidence.mapping,
                    DriverMappingKind::decode(mapping).unwrap(),
                    "{label}"
                );
            });

            assert_eq!(result.bytes.len(), payload_size as usize, "{label}");
            assert_eq!(result.evidence.physical_address, physical, "{label}");
        }
    }

    #[test]
    fn non_success_page_walk_classifies_failing_level_and_raw_entry_for_each_paging_stage() {
        let cases: &[(u8, u8, u64, u64, u64, u64, &str)] = &[
            (
                5,
                1,
                0xFFFF_FFFF_FFFF_FFFF,
                PDPTE_VALID,
                PDE_VALID,
                PTE_RESIDENT,
                "non-canonical PML4E",
            ),
            (
                3,
                2,
                PML4E_VALID,
                0xFFFF_FFFF_FFFF_FFFF,
                PDE_VALID,
                PTE_RESIDENT,
                "non-canonical PDPTE",
            ),
            (
                3,
                3,
                PML4E_VALID,
                PDPTE_VALID,
                0xFFFF_FFFF_FFFF_FFFF,
                PTE_RESIDENT,
                "non-canonical PDE",
            ),
            (
                2,
                4,
                PML4E_VALID,
                PDPTE_VALID,
                PDE_VALID,
                PTE_DEMAND_ZERO,
                "demand-zero final-level PTE",
            ),
        ];

        for &(outcome, level, pml4e, pdpte, pde, pte, label) in cases {
            let response = encoded_result_with_evidence(
                outcome,
                8,
                level,
                0,
                0x03,
                0xC000_0001u32 as i32,
                64,
                0,
                VIRTUAL_ADDRESS,
                CR3,
                0,
                pml4e,
                pdpte,
                pde,
                pte,
                0,
                0,
                &[],
            );

            decoded(&response, 64, |r| {
                assert_eq!(
                    r.evidence.failing_level,
                    DriverPagingLevel::decode(level).unwrap(),
                    "{label}"
                );
                assert_eq!(r.evidence.pml4e, pml4e, "{label}");
                assert_eq!(r.evidence.pdpte, pdpte, "{label}");
                assert_eq!(r.evidence.pde, pde, "{label}");
                assert_eq!(r.evidence.pte, pte, "{label}");
                assert_eq!(r.transferred, 0, "{label}");
            });
        }
    }

    // ── Ticket 03: Read safely recoverable software-PTE pages ──

    const PTE_TRANSITION: u64 = 0x0000_000D_0000_0400;
    const PTE_PROTOTYPE: u64 = 0x0000_0000_5000_0800;
    const PTE_PAGEFILE: u64 = 0x0000_0000_0000_0006;
    const PROTOTYPE_PTE_LOCATION: u64 = 0xFFFF_8000_ABCD_E000;
    const RECOVERED_PHYSICAL: u64 = 0xD000_4000;
    const PROTOTYPE_PTE_VALUE: u64 = 0x0000_000E_0000_0867;

    #[test]
    fn transition_pte_recovery_path_captures_provable_physical_frame_in_evidence() {
        let response = encoded_result_with_evidence(
            0,
            4,
            6,
            1,
            0x0F,
            0,
            128,
            128,
            VIRTUAL_ADDRESS,
            CR3,
            RECOVERED_PHYSICAL,
            PML4E_VALID,
            PDPTE_VALID,
            PDE_VALID,
            PTE_TRANSITION,
            0,
            0,
            &[0xAB; 128],
        );

        let result = decoded(&response, 128, |r| {
            assert_eq!(r.outcome, DriverReadOutcome::Success);
            assert_eq!(r.evidence.mapping, DriverMappingKind::Transition);
            assert_eq!(r.evidence.failing_level, DriverPagingLevel::PhysicalCopy);
            assert_eq!(r.evidence.retry_count, 1);
        });

        assert_eq!(result.evidence.pte, PTE_TRANSITION);
        assert_eq!(result.evidence.pte & 1, 0);
        assert!(result.evidence.pte & (1 << 10) != 0);
        assert_eq!(result.evidence.physical_address, RECOVERED_PHYSICAL);
        assert_eq!(result.bytes, vec![0xAB; 128]);
        assert_eq!(result.transferred, 128);
    }

    #[test]
    fn prototype_pte_recovery_captures_prototype_pte_address_and_value_in_evidence() {
        let response = encoded_result_with_evidence(
            0,
            5,
            5,
            2,
            0x0F,
            0,
            64,
            64,
            VIRTUAL_ADDRESS,
            CR3,
            RECOVERED_PHYSICAL,
            PML4E_VALID,
            PDPTE_VALID,
            PDE_VALID,
            PTE_PROTOTYPE,
            PROTOTYPE_PTE_LOCATION,
            PROTOTYPE_PTE_VALUE,
            &[0xFF; 64],
        );

        let result = decoded(&response, 64, |r| {
            assert_eq!(r.outcome, DriverReadOutcome::Success);
            assert_eq!(r.evidence.mapping, DriverMappingKind::Prototype);
            assert_eq!(r.evidence.failing_level, DriverPagingLevel::Prototype);
            assert_eq!(r.evidence.retry_count, 2);
        });

        assert_eq!(result.evidence.pte, PTE_PROTOTYPE);
        assert_eq!(result.evidence.pte & 1, 0);
        assert!(result.evidence.pte & (1 << 10) == 0);
        assert_eq!(result.evidence.pte & (1 << 11), 0x800);
        assert_eq!(
            result.evidence.prototype_pte_address,
            PROTOTYPE_PTE_LOCATION
        );
        assert_eq!(result.evidence.prototype_pte, PROTOTYPE_PTE_VALUE);
        assert_eq!(result.evidence.physical_address, RECOVERED_PHYSICAL);
        assert_eq!(result.bytes, vec![0xFF; 64]);
    }

    #[test]
    fn non_recoverable_software_pte_states_return_classified_outcome_without_payload() {
        let cases: &[(u8, u8, u64, &str)] = &[
            (2, 6, PTE_DEMAND_ZERO, "demand-zero"),
            (2, 7, PTE_PAGEFILE, "pagefile-or-compressed"),
        ];

        for &(outcome, mapping, pte, label) in cases {
            let response = encoded_result_with_evidence(
                outcome,
                mapping,
                4,
                0,
                0x03,
                0xC000_0001u32 as i32,
                64,
                0,
                VIRTUAL_ADDRESS,
                CR3,
                0,
                PML4E_VALID,
                PDPTE_VALID,
                PDE_VALID,
                pte,
                0,
                0,
                &[],
            );

            decoded(&response, 64, |r| {
                assert_eq!(
                    r.outcome,
                    DriverReadOutcome::decode(outcome).unwrap(),
                    "{label}"
                );
                assert_eq!(
                    r.evidence.mapping,
                    DriverMappingKind::decode(mapping).unwrap(),
                    "{label}"
                );
                assert_eq!(r.transferred, 0, "{label}");
                assert!(r.bytes.is_empty(), "{label}");
                assert_eq!(
                    r.evidence.physical_address, 0,
                    "{label} has no physical address"
                );
            });
        }
    }

    #[test]
    fn partial_physical_copy_preserves_transferred_bytes_and_underlying_status() {
        let partial_response = encoded_result_with_evidence(
            1,
            1,
            6,
            0,
            0x0F,
            0,
            128,
            48,
            VIRTUAL_ADDRESS,
            CR3,
            RESIDENT_PHYSICAL,
            PML4E_VALID,
            PDPTE_VALID,
            PDE_VALID,
            PTE_RESIDENT,
            0,
            0,
            &[0x12; 48],
        );

        let result = decoded(&partial_response, 128, |r| {
            assert_eq!(r.outcome, DriverReadOutcome::Partial);
            assert_eq!(r.evidence.mapping, DriverMappingKind::Resident4K);
        });

        assert_eq!(result.transferred, 48);
        assert_eq!(result.requested, 128);
        assert_eq!(result.bytes, vec![0x12; 48]);
        assert_eq!(result.evidence.physical_copy_transferred, 48);
        assert_eq!(result.evidence.physical_address, RESIDENT_PHYSICAL);
    }

    #[test]
    fn process_unavailable_and_page_table_read_failure_are_distinct_outcomes_with_context() {
        let pt_failure = encoded_result_with_evidence(
            5,
            9,
            2,
            0,
            0x01,
            0xC000_0221u32 as i32,
            32,
            0,
            VIRTUAL_ADDRESS,
            CR3,
            0,
            0xFFFF_FFFF_FFFF_FFFF,
            0,
            0,
            0,
            0,
            0,
            &[],
        );

        let result = decoded(&pt_failure, 32, |r| {
            assert_eq!(r.outcome, DriverReadOutcome::PageTableReadFailed);
            assert_eq!(r.evidence.mapping, DriverMappingKind::PageTableReadFailure);
            assert_eq!(r.evidence.failing_level, DriverPagingLevel::Pdpt);
        });
        assert_eq!(result.evidence.nt_status, 0xC000_0221u32 as i32);
        assert_eq!(result.evidence.raw_valid_mask, 0x01);

        let unavailable =
            encoded_result_with_evidence(6, 9, 0, 0, 0x00, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, &[]);

        decoded(&unavailable, 0, |r| {
            assert_eq!(r.outcome, DriverReadOutcome::ProcessUnavailable);
            assert_eq!(r.evidence.failing_level, DriverPagingLevel::None);
        });
    }

    #[test]
    fn concurrent_page_table_change_retry_count_and_failing_level_are_preserved() {
        let response = encoded_result_with_evidence(
            4,
            4,
            4,
            3,
            0x0F,
            0,
            64,
            0,
            VIRTUAL_ADDRESS,
            CR3,
            0,
            PML4E_VALID,
            PDPTE_VALID,
            PDE_VALID,
            PTE_TRANSITION,
            0,
            0,
            &[],
        );

        let result = decoded(&response, 64, |r| {
            assert_eq!(r.outcome, DriverReadOutcome::MappingChanged);
            assert_eq!(r.evidence.mapping, DriverMappingKind::Transition);
        });

        assert_eq!(result.evidence.retry_count, 3);
        assert_eq!(result.evidence.failing_level, DriverPagingLevel::Pt);
        assert_eq!(result.evidence.pte, PTE_TRANSITION);
        assert_eq!(result.transferred, 0);
    }
}
