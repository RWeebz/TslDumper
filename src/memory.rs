use crate::driver::{
    DriverClient, DriverPagingEvidence, DriverReadOutcome as WireReadOutcome, DriverReadProtocol,
    DriverReadResult,
};
use anyhow::Context;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

pub const DEFAULT_WALK_BATCH_SLOTS: usize = 4_096;
pub const MAX_READ_WORKERS: usize = 64;
pub const MAX_COMPUTE_WORKERS: usize = 256;
pub const MAX_WALK_BATCH_SLOTS: usize = 65_536;
pub const DRIVER_MAX_IN_FLIGHT_READS: usize = 1;
const REGISTRY_MAPPING_CHANGE_RETRIES: usize = 1;
static CONFIGURED_COMPUTE_WORKERS: OnceLock<usize> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryReadOutcome {
    Success,
    Partial,
    NonResident,
    Invalid,
    MappingChanged,
    PageTableReadFailed,
    ProcessUnavailable,
    TransportFailed,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryReadResult {
    pub address: u64,
    pub requested: usize,
    pub outcome: MemoryReadOutcome,
    pub bytes: Vec<u8>,
    pub evidence: Option<DriverPagingEvidence>,
    pub detail: Option<String>,
}

impl MemoryReadResult {
    pub(crate) fn success(address: u64, requested: usize, bytes: Vec<u8>) -> Self {
        Self {
            address,
            requested,
            outcome: MemoryReadOutcome::Success,
            bytes,
            evidence: None,
            detail: None,
        }
    }

    fn failure(
        address: u64,
        requested: usize,
        outcome: MemoryReadOutcome,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            address,
            requested,
            outcome,
            bytes: Vec::new(),
            evidence: None,
            detail: Some(detail.into()),
        }
    }

    pub fn is_full_success(&self) -> bool {
        self.outcome == MemoryReadOutcome::Success && self.bytes.len() == self.requested
    }

    pub fn diagnostic(&self) -> String {
        if let Some(evidence) = &self.evidence {
            format!(
                "Kernel Driver {:?} at 0x{:016X}+0x{:X}: transferred 0x{:X}, mapping={:?}, level={:?}, NTSTATUS=0x{:08X}, physical-copy=0x{:X}, CR3=0x{:016X}, physical=0x{:016X}, raw=[PML4E=0x{:016X}, PDPTE=0x{:016X}, PDE=0x{:016X}, PTE=0x{:016X}, prototype@0x{:016X}=0x{:016X}]",
                self.outcome,
                evidence.failing_address,
                self.requested,
                self.bytes.len(),
                evidence.mapping,
                evidence.failing_level,
                evidence.nt_status as u32,
                evidence.physical_copy_transferred,
                evidence.directory_table_base,
                evidence.physical_address,
                evidence.pml4e,
                evidence.pdpte,
                evidence.pde,
                evidence.pte,
                evidence.prototype_pte_address,
                evidence.prototype_pte,
            )
        } else {
            self.detail.clone().unwrap_or_else(|| {
                format!(
                    "memory read {:?} at 0x{:016X}+0x{:X}",
                    self.outcome, self.address, self.requested
                )
            })
        }
    }

    pub fn into_full_bytes(self) -> anyhow::Result<Vec<u8>> {
        if self.is_full_success() {
            Ok(self.bytes)
        } else {
            anyhow::bail!(self.diagnostic())
        }
    }
}

impl From<(u64, DriverReadResult)> for MemoryReadResult {
    fn from((address, result): (u64, DriverReadResult)) -> Self {
        let outcome = match result.outcome {
            WireReadOutcome::Success => MemoryReadOutcome::Success,
            WireReadOutcome::Partial => MemoryReadOutcome::Partial,
            WireReadOutcome::NonResident => MemoryReadOutcome::NonResident,
            WireReadOutcome::Invalid => MemoryReadOutcome::Invalid,
            WireReadOutcome::MappingChanged => MemoryReadOutcome::MappingChanged,
            WireReadOutcome::PageTableReadFailed => MemoryReadOutcome::PageTableReadFailed,
            WireReadOutcome::ProcessUnavailable => MemoryReadOutcome::ProcessUnavailable,
        };
        Self {
            address,
            requested: result.requested as usize,
            outcome,
            bytes: result.bytes,
            evidence: Some(result.evidence),
            detail: None,
        }
    }
}

#[derive(clap::ValueEnum, Debug, Clone, Copy, Default, PartialEq, Eq)]
#[value(rename_all = "kebab-case")]
pub enum MemoryTransport {
    #[default]
    Process,
    Driver,
}

impl std::fmt::Display for MemoryTransport {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Process => "process",
            Self::Driver => "driver",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryTuning {
    pub read_workers: usize,
    pub compute_workers: usize,
    pub walk_batch_slots: usize,
}

impl Default for MemoryTuning {
    fn default() -> Self {
        let available = std::thread::available_parallelism()
            .map(usize::from)
            .unwrap_or(1);
        Self {
            read_workers: available.min(8),
            compute_workers: available,
            walk_batch_slots: DEFAULT_WALK_BATCH_SLOTS,
        }
    }
}

impl MemoryTuning {
    #[cfg(test)]
    pub fn new(
        read_workers: Option<usize>,
        compute_workers: Option<usize>,
        walk_batch_slots: Option<usize>,
    ) -> anyhow::Result<Self> {
        let defaults = Self::default();
        let tuning = Self {
            read_workers: read_workers.unwrap_or(defaults.read_workers),
            compute_workers: compute_workers.unwrap_or(defaults.compute_workers),
            walk_batch_slots: walk_batch_slots.unwrap_or(defaults.walk_batch_slots),
        };
        tuning.validate()?;
        Ok(tuning)
    }

    pub fn validate(self) -> anyhow::Result<()> {
        if !(1..=MAX_READ_WORKERS).contains(&self.read_workers) {
            anyhow::bail!("read workers must be in 1..={MAX_READ_WORKERS}");
        }
        if !(1..=MAX_COMPUTE_WORKERS).contains(&self.compute_workers) {
            anyhow::bail!("compute workers must be in 1..={MAX_COMPUTE_WORKERS}");
        }
        if !(1..=MAX_WALK_BATCH_SLOTS).contains(&self.walk_batch_slots) {
            anyhow::bail!("walk batch slots must be in 1..={MAX_WALK_BATCH_SLOTS}");
        }
        Ok(())
    }
}

pub fn configure_compute_workers(workers: usize) -> anyhow::Result<()> {
    if !(1..=MAX_COMPUTE_WORKERS).contains(&workers) {
        anyhow::bail!("compute workers must be in 1..={MAX_COMPUTE_WORKERS}");
    }

    if let Some(configured) = CONFIGURED_COMPUTE_WORKERS.get().copied() {
        return require_matching_compute_worker_count(configured, workers);
    }

    let configured = match rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .thread_name(|index| format!("dumper-compute-{index}"))
        .build_global()
    {
        Ok(()) => workers,
        Err(error) => {
            let active = rayon::current_num_threads();
            if active != workers {
                return Err(error).with_context(|| {
                    format!(
                        "configure bounded global compute worker pool with {workers} workers; the existing pool has {active} workers"
                    )
                });
            }
            active
        }
    };

    if CONFIGURED_COMPUTE_WORKERS.set(configured).is_err() {
        let configured = CONFIGURED_COMPUTE_WORKERS
            .get()
            .copied()
            .expect("compute worker count was set by a concurrent initializer");
        require_matching_compute_worker_count(configured, workers)?;
    }
    Ok(())
}

fn require_matching_compute_worker_count(
    configured: usize,
    requested: usize,
) -> anyhow::Result<()> {
    if configured != requested {
        anyhow::bail!(
            "global compute worker pool is already configured with {configured} workers; cannot reconfigure it with {requested} workers"
        );
    }
    Ok(())
}

fn batch_ranges(requests: &[(u64, usize)]) -> anyhow::Result<Vec<std::ops::Range<usize>>> {
    let mut ranges = Vec::new();
    let mut start = 0usize;
    while start < requests.len() {
        let mut end = start;
        let mut response_size = crate::driver::BATCH_RESULT_HEADER_SIZE;
        while end < requests.len() {
            let next_response = response_size
                .checked_add(crate::driver::READ_RESULT_HEADER_SIZE)
                .and_then(|total| total.checked_add(requests[end].1));
            let count = end - start + 1;
            let next_request = count
                .checked_mul(12)
                .and_then(|bytes| 16usize.checked_add(bytes));
            let safe = next_response
                .zip(next_request)
                .is_some_and(|(response, request)| {
                    response <= crate::driver::BATCH_SAFE_RESPONSE_BYTES
                        && request <= crate::driver::MAX_DATA_BUFFER
                        && count <= u16::MAX as usize
                });
            if !safe {
                if end == start {
                    // Preserve the unsafe request as a singleton. The caller
                    // will route it through the safely divided direct path.
                    end += 1;
                }
                break;
            }
            response_size = next_response.expect("safe response size");
            end += 1;
        }
        ranges.push(start..end);
        start = end;
    }
    Ok(ranges)
}

fn driver_batch_safe(requests: &[(u64, usize)]) -> bool {
    requests
        .iter()
        .try_fold(
            crate::driver::BATCH_RESULT_HEADER_SIZE,
            |total, (_, size)| {
                total
                    .checked_add(crate::driver::READ_RESULT_HEADER_SIZE)
                    .and_then(|total| total.checked_add(*size))
            },
        )
        .is_some_and(|total| total <= crate::driver::BATCH_SAFE_RESPONSE_BYTES)
}

/// Validate the Kernel Driver's scattered-read response before registry
/// traversal treats an all-zero pointer as an authoritative null slot.
///
/// The external driver protocol does not carry a per-request success bit. A
/// failed request can therefore be represented by the same zero-filled bytes
/// as a real null pointer. Re-read only zero-filled pointer-sized results via
/// the driver's direct-read command. This keeps validation bounded by the
/// current safe batch and preserves the driver's single-flight transport.
#[cfg(test)]
pub(crate) fn verify_driver_batch_results<F>(
    requests: &[(u64, usize)],
    batch: anyhow::Result<Vec<Vec<u8>>>,
    mut direct_read: F,
) -> Vec<anyhow::Result<Vec<u8>>>
where
    F: FnMut(u64, usize) -> anyhow::Result<Vec<u8>>,
{
    let batch = match batch {
        Ok(reads) if reads.len() == requests.len() => reads,
        Ok(reads) => {
            let batch_error = format!(
                "Kernel Driver batch returned {} results for {} requests",
                reads.len(),
                requests.len()
            );
            return requests
                .iter()
                .map(|&(address, size)| {
                    direct_read(address, size).with_context(|| {
                        format!(
                            "{batch_error}; direct fallback failed at 0x{address:016X}+0x{size:X}"
                        )
                    })
                })
                .collect();
        }
        Err(error) => {
            let batch_error = format!("{error:#}");
            return requests
                .iter()
                .map(|&(address, size)| {
                    direct_read(address, size).with_context(|| {
                        format!(
                            "Kernel Driver batch failed ({batch_error}); direct fallback failed at 0x{address:016X}+0x{size:X}"
                        )
                    })
                })
                .collect();
        }
    };

    requests
        .iter()
        .copied()
        .zip(batch)
        .map(|((address, size), bytes)| {
            if bytes.len() != size {
                return direct_read(address, size).with_context(|| {
                    format!(
                        "Kernel Driver batch returned 0x{:X} bytes for 0x{size:X}-byte read at 0x{address:016X}; direct fallback failed",
                        bytes.len()
                    )
                });
            }
            if size == std::mem::size_of::<u64>() && bytes.iter().all(|byte| *byte == 0) {
                return direct_read(address, size).with_context(|| {
                    format!(
                        "Kernel Driver batch returned an unverifiable zero-filled pointer at 0x{address:016X}; direct verification failed"
                    )
                });
            }
            Ok(bytes)
        })
        .collect()
}

pub trait MemoryReader: Sync {
    fn read_bytes(&self, address: u64, size: usize) -> anyhow::Result<Vec<u8>>;

    fn read_outcome(&self, address: u64, size: usize) -> MemoryReadResult {
        match self.read_bytes(address, size) {
            Ok(bytes) if bytes.len() == size => MemoryReadResult::success(address, size, bytes),
            Ok(bytes) => MemoryReadResult {
                address,
                requested: size,
                outcome: MemoryReadOutcome::Partial,
                bytes,
                evidence: None,
                detail: Some("memory reader returned a short successful buffer".into()),
            },
            Err(error) => MemoryReadResult::failure(
                address,
                size,
                MemoryReadOutcome::Failed,
                format!("{error:#}"),
            ),
        }
    }

    fn read_batch_outcomes(&self, requests: &[(u64, usize)]) -> Vec<MemoryReadResult> {
        requests
            .iter()
            .map(|&(address, size)| self.read_outcome(address, size))
            .collect()
    }

    fn read_batch_results(&self, requests: &[(u64, usize)]) -> Vec<anyhow::Result<Vec<u8>>> {
        requests
            .iter()
            .map(|&(address, size)| self.read_bytes(address, size))
            .collect()
    }

    fn read_batch(&self, requests: &[(u64, usize)]) -> anyhow::Result<Vec<Vec<u8>>> {
        self.read_batch_results(requests).into_iter().collect()
    }

    fn read_u32(&self, address: u64) -> anyhow::Result<u32> {
        let bytes = self.read_bytes(address, 4)?;
        Ok(u32::from_le_bytes(bytes[..4].try_into()?))
    }

    fn read_i32(&self, address: u64) -> anyhow::Result<i32> {
        let bytes = self.read_bytes(address, 4)?;
        Ok(i32::from_le_bytes(bytes[..4].try_into()?))
    }

    fn read_u64(&self, address: u64) -> anyhow::Result<u64> {
        let bytes = self.read_bytes(address, 8)?;
        Ok(u64::from_le_bytes(bytes[..8].try_into()?))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedRead {
    pub result: MemoryReadResult,
}

impl CapturedRead {
    pub fn as_bytes(&self) -> anyhow::Result<&[u8]> {
        if self.result.is_full_success() {
            Ok(&self.result.bytes)
        } else {
            Err(anyhow::anyhow!(self.result.diagnostic()))
        }
    }
}

/// Immutable bytes captured for a deduplicated set of live address ranges.
///
/// Traversal decoding consumes this map and therefore cannot issue an
/// additional live read for the same captured phase.
#[derive(Debug, Clone, Default)]
pub struct CapturedRanges {
    ranges: BTreeMap<(u64, usize), CapturedRead>,
}

impl CapturedRanges {
    pub fn capture(memory: &impl MemoryReader, requests: &[(u64, usize)]) -> Self {
        let unique = requests.iter().copied().collect::<BTreeSet<_>>();
        let planned = unique.into_iter().collect::<Vec<_>>();
        let mut reads = memory.read_batch_outcomes(&planned);
        for (request, result) in planned.iter().zip(&mut reads) {
            for _ in 0..REGISTRY_MAPPING_CHANGE_RETRIES {
                if result.outcome != MemoryReadOutcome::MappingChanged {
                    break;
                }
                *result = memory.read_outcome(request.0, request.1);
            }
        }
        let ranges = planned
            .into_iter()
            .zip(reads)
            .map(|(request, result)| (request, CapturedRead { result }))
            .collect();
        Self { ranges }
    }

    #[cfg(test)]
    pub fn unique_range_count(&self) -> usize {
        self.ranges.len()
    }

    pub fn get(&self, address: u64, size: usize) -> Option<&CapturedRead> {
        self.ranges.get(&(address, size))
    }

    pub fn bytes(&self, address: u64, size: usize) -> anyhow::Result<&[u8]> {
        self.get(address, size)
            .ok_or_else(|| {
                anyhow::anyhow!("range 0x{address:016X}+0x{size:X} was not captured in this epoch")
            })?
            .as_bytes()
    }
}

impl MemoryReader for CapturedRanges {
    fn read_bytes(&self, address: u64, size: usize) -> anyhow::Result<Vec<u8>> {
        if let Some(read) = self.get(address, size) {
            return read.as_bytes().map(<[u8]>::to_vec);
        }
        let request_end = address
            .checked_add(size as u64)
            .context("captured subrange address overflow")?;
        for (&(captured_address, _), read) in &self.ranges {
            let bytes = match read.as_bytes() {
                Ok(bytes) => bytes,
                Err(_) => continue,
            };
            let captured_end = captured_address.saturating_add(bytes.len() as u64);
            if captured_address <= address && request_end <= captured_end {
                let start = (address - captured_address) as usize;
                return Ok(bytes[start..start + size].to_vec());
            }
        }
        anyhow::bail!("range 0x{address:016X}+0x{size:X} was not captured before local checking")
    }

    fn read_outcome(&self, address: u64, size: usize) -> MemoryReadResult {
        if let Some(read) = self.get(address, size) {
            return read.result.clone();
        }
        match self.read_bytes(address, size) {
            Ok(bytes) => MemoryReadResult::success(address, size, bytes),
            Err(error) => MemoryReadResult::failure(
                address,
                size,
                MemoryReadOutcome::Failed,
                format!("{error:#}"),
            ),
        }
    }
}

pub struct LiveMemory<'a> {
    driver: &'a DriverClient,
    pid: u64,
    read_protocol: DriverReadProtocol,
}

impl<'a> LiveMemory<'a> {
    pub fn with_protocol(
        driver: &'a DriverClient,
        pid: u64,
        read_protocol: DriverReadProtocol,
    ) -> Self {
        Self {
            driver,
            pid,
            read_protocol,
        }
    }
}

impl MemoryReader for LiveMemory<'_> {
    fn read_bytes(&self, address: u64, size: usize) -> anyhow::Result<Vec<u8>> {
        self.read_outcome(address, size).into_full_bytes()
    }

    fn read_outcome(&self, address: u64, size: usize) -> MemoryReadResult {
        if self.read_protocol == DriverReadProtocol::Legacy {
            return match self
                .driver
                .read_memory_legacy(self.pid, address, size as u64)
            {
                Ok(bytes) => MemoryReadResult::success(address, size, bytes),
                Err(error @ crate::driver::DriverError::LegacyPartialRead { .. }) => {
                    MemoryReadResult::failure(
                        address,
                        size,
                        MemoryReadOutcome::Partial,
                        format!(
                            "Kernel Driver legacy read was partial at 0x{address:016X}+0x{size:X}: {error}"
                        ),
                    )
                }
                Err(error @ crate::driver::DriverError::LegacyReadFailed(_)) => {
                    MemoryReadResult::failure(
                        address,
                        size,
                        MemoryReadOutcome::Failed,
                        format!(
                            "Kernel Driver legacy read failed at 0x{address:016X}+0x{size:X}: {error}"
                        ),
                    )
                }
                Err(error) => MemoryReadResult::failure(
                    address,
                    size,
                    MemoryReadOutcome::TransportFailed,
                    format!(
                        "Kernel Driver transport failed at 0x{address:016X}+0x{size:X}: {error}"
                    ),
                ),
            };
        }
        match self
            .driver
            .read_memory_result(self.pid, address, size as u64)
        {
            Ok(result) => (address, result).into(),
            Err(error) => MemoryReadResult::failure(
                address,
                size,
                MemoryReadOutcome::TransportFailed,
                format!("Kernel Driver transport failed at 0x{address:016X}+0x{size:X}: {error}"),
            ),
        }
    }

    fn read_batch(&self, requests: &[(u64, usize)]) -> anyhow::Result<Vec<Vec<u8>>> {
        self.read_batch_results(requests).into_iter().collect()
    }

    fn read_batch_results(&self, requests: &[(u64, usize)]) -> Vec<anyhow::Result<Vec<u8>>> {
        self.read_batch_outcomes(requests)
            .into_iter()
            .map(MemoryReadResult::into_full_bytes)
            .collect()
    }

    fn read_batch_outcomes(&self, requests: &[(u64, usize)]) -> Vec<MemoryReadResult> {
        if self.read_protocol == DriverReadProtocol::Legacy {
            return requests
                .iter()
                .map(|&(address, size)| self.read_outcome(address, size))
                .collect();
        }
        // The TCP stream is protected by one mutex, so all driver operations
        // remain deliberately single-flight. Preserve partial accounting by
        // falling back to individual reads when a protocol batch fails.
        let mut output = Vec::with_capacity(requests.len());
        let ranges = match batch_ranges(requests) {
            Ok(ranges) => ranges,
            Err(error) => {
                let message = format!("{error:#}");
                return requests
                    .iter()
                    .map(|&(address, size)| {
                        MemoryReadResult::failure(
                            address,
                            size,
                            MemoryReadOutcome::Failed,
                            message.clone(),
                        )
                    })
                    .collect();
            }
        };
        for range in ranges {
            if !driver_batch_safe(&requests[range.clone()]) {
                output.extend(
                    requests[range]
                        .iter()
                        .map(|&(address, size)| self.read_outcome(address, size)),
                );
                continue;
            }
            let chunk = requests[range.clone()]
                .iter()
                .map(|&(address, size)| {
                    u32::try_from(size)
                        .map(|size| (address, size))
                        .context("batch read size exceeds u32")
                })
                .collect::<anyhow::Result<Vec<_>>>();
            let batch = chunk.and_then(|chunk| {
                self.driver
                    .read_memory_batch_results(self.pid, &chunk)
                    .context("driver batch read failed")
            });
            match batch {
                Ok(results) if results.len() == range.len() => output.extend(
                    requests[range.clone()]
                        .iter()
                        .zip(results)
                        .map(|(&(address, _), result)| (address, result).into()),
                ),
                Ok(_) | Err(_) => output.extend(
                    requests[range]
                        .iter()
                        .map(|&(address, size)| self.read_outcome(address, size)),
                ),
            }
        }
        output
    }
}

pub struct ProcessMemory {
    handle: windows::Win32::Foundation::HANDLE,
    read_pool: rayon::ThreadPool,
}

// A process HANDLE may be used concurrently by ReadProcessMemory. Ownership
// remains in this wrapper and Drop closes it exactly once.
unsafe impl Send for ProcessMemory {}
unsafe impl Sync for ProcessMemory {}

impl ProcessMemory {
    pub fn attach(pid: u32, read_workers: usize) -> anyhow::Result<Self> {
        use windows::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
        };

        let handle = unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
                false,
                pid,
            )
        }
        .with_context(|| format!("OpenProcess({pid}) with query/read rights"))?;
        let read_pool = rayon::ThreadPoolBuilder::new()
            .num_threads(read_workers)
            .thread_name(|index| format!("process-read-{index}"))
            .build()
            .context("build bounded process-memory read pool")?;
        Ok(Self { handle, read_pool })
    }

    fn main_image_base_from_peb(&self) -> anyhow::Result<u64> {
        use windows::Wdk::System::Threading::{
            NtQueryInformationProcess, ProcessBasicInformation as PROCESS_BASIC_INFORMATION_CLASS,
        };

        #[repr(C)]
        struct ProcessBasicInformation {
            exit_status: i32,
            peb_base_address: *mut std::ffi::c_void,
            affinity_mask: usize,
            base_priority: i32,
            unique_process_id: usize,
            inherited_from_unique_process_id: usize,
        }

        if std::mem::size_of::<usize>() != 8 {
            anyhow::bail!("PEB main-image fallback requires a 64-bit Dumper process");
        }
        let mut information: ProcessBasicInformation = unsafe { std::mem::zeroed() };
        let mut returned = 0u32;
        let information_size = u32::try_from(std::mem::size_of_val(&information))
            .context("PROCESS_BASIC_INFORMATION size exceeds u32")?;
        let status = unsafe {
            NtQueryInformationProcess(
                self.handle,
                PROCESS_BASIC_INFORMATION_CLASS,
                (&mut information as *mut ProcessBasicInformation).cast(),
                information_size,
                &mut returned,
            )
        };
        if status.0 < 0 {
            anyhow::bail!(
                "NtQueryInformationProcess(ProcessBasicInformation) failed with NTSTATUS 0x{:08X}",
                status.0 as u32
            );
        }
        if returned != 0 && returned < information_size {
            anyhow::bail!(
                "NtQueryInformationProcess returned 0x{returned:X} of 0x{information_size:X} bytes"
            );
        }
        let peb = information.peb_base_address as usize as u64;
        if peb == 0 {
            anyhow::bail!("target ProcessBasicInformation contains a null PEB");
        }

        // In the native 64-bit PEB prefix, ImageBaseAddress is the second
        // pointer after the four one-byte process flags (offset 0x10).
        let prefix = self
            .read_direct(peb, 0x18)
            .context("read target PEB prefix for ImageBaseAddress")?;
        let image_base = u64::from_le_bytes(
            prefix[0x10..0x18]
                .try_into()
                .expect("fixed PEB image-base slice"),
        );
        if image_base == 0 {
            anyhow::bail!("target PEB contains a null ImageBaseAddress");
        }
        Ok(image_base)
    }

    fn read_direct(&self, address: u64, size: usize) -> anyhow::Result<Vec<u8>> {
        use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;

        let mut bytes = vec![0u8; size];
        let mut read = 0usize;
        unsafe {
            ReadProcessMemory(
                self.handle,
                address as *const std::ffi::c_void,
                bytes.as_mut_ptr().cast(),
                size,
                Some(&mut read),
            )
        }
        .with_context(|| format!("ReadProcessMemory 0x{address:016X}+0x{size:X}"))?;
        if read != size {
            anyhow::bail!(
                "ReadProcessMemory returned 0x{read:X} of 0x{size:X} bytes at 0x{address:016X}"
            );
        }
        Ok(bytes)
    }
}

impl Drop for ProcessMemory {
    fn drop(&mut self) {
        let _ = unsafe { windows::Win32::Foundation::CloseHandle(self.handle) };
    }
}

impl MemoryReader for ProcessMemory {
    fn read_bytes(&self, address: u64, size: usize) -> anyhow::Result<Vec<u8>> {
        self.read_pool.install(|| self.read_direct(address, size))
    }

    fn read_batch_results(&self, requests: &[(u64, usize)]) -> Vec<anyhow::Result<Vec<u8>>> {
        self.read_pool.install(|| {
            requests
                .par_iter()
                .map(|&(address, size)| self.read_direct(address, size))
                .collect()
        })
    }
}

pub enum SelectedMemory {
    Process(ProcessMemory),
    Driver {
        client: DriverClient,
        pid: u64,
        read_protocol: DriverReadProtocol,
    },
}

impl MemoryReader for SelectedMemory {
    fn read_bytes(&self, address: u64, size: usize) -> anyhow::Result<Vec<u8>> {
        match self {
            Self::Process(memory) => memory.read_bytes(address, size),
            Self::Driver {
                client,
                pid,
                read_protocol,
            } => LiveMemory::with_protocol(client, *pid, *read_protocol).read_bytes(address, size),
        }
    }

    fn read_batch_results(&self, requests: &[(u64, usize)]) -> Vec<anyhow::Result<Vec<u8>>> {
        match self {
            Self::Process(memory) => memory.read_batch_results(requests),
            Self::Driver {
                client,
                pid,
                read_protocol,
            } => {
                LiveMemory::with_protocol(client, *pid, *read_protocol).read_batch_results(requests)
            }
        }
    }

    fn read_outcome(&self, address: u64, size: usize) -> MemoryReadResult {
        match self {
            Self::Process(memory) => memory.read_outcome(address, size),
            Self::Driver {
                client,
                pid,
                read_protocol,
            } => {
                LiveMemory::with_protocol(client, *pid, *read_protocol).read_outcome(address, size)
            }
        }
    }

    fn read_batch_outcomes(&self, requests: &[(u64, usize)]) -> Vec<MemoryReadResult> {
        match self {
            Self::Process(memory) => memory.read_batch_outcomes(requests),
            Self::Driver {
                client,
                pid,
                read_protocol,
            } => LiveMemory::with_protocol(client, *pid, *read_protocol)
                .read_batch_outcomes(requests),
        }
    }
}

pub struct AttachedProcess {
    pub memory: SelectedMemory,
    pub module_base: u64,
    pub tuning: MemoryTuning,
    pub pid: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ProcessCandidate {
    pid: u32,
    working_set_size: u64,
}

impl AttachedProcess {
    pub fn attach(
        transport: MemoryTransport,
        process: &str,
        driver_address: &str,
        tuning: MemoryTuning,
    ) -> anyhow::Result<Self> {
        tuning.validate()?;
        let selected = select_process(process)?;
        Self::attach_pid_with_working_set(
            transport,
            selected.pid,
            process,
            driver_address,
            tuning,
            Some(selected.working_set_size),
        )
    }

    /// Attach to an already selected PID. This is the semantic-production
    /// route's no-fallback boundary: callers pin the PID obtained from the
    /// Unreal window for the one validated semantic attachment without process
    /// enumeration or resident-memory ranking.
    pub fn attach_pid(
        transport: MemoryTransport,
        pid: u32,
        process: &str,
        driver_address: &str,
        tuning: MemoryTuning,
    ) -> anyhow::Result<Self> {
        Self::attach_pid_with_working_set(transport, pid, process, driver_address, tuning, None)
    }

    fn attach_pid_with_working_set(
        transport: MemoryTransport,
        pid: u32,
        process: &str,
        driver_address: &str,
        tuning: MemoryTuning,
        working_set_size: Option<u64>,
    ) -> anyhow::Result<Self> {
        tuning.validate()?;
        if pid == 0 {
            anyhow::bail!("target PID cannot be zero");
        }
        let selected_pid = u64::from(pid);
        let (memory, pid, module_base) = match transport {
            MemoryTransport::Process => {
                let memory = ProcessMemory::attach(pid, tuning.read_workers)?;
                let toolhelp_result = find_module_base(pid, process);
                if let Err(error) = &toolhelp_result {
                    tracing::warn!(
                        pid,
                        module = process,
                        error = %format!("{error:#}"),
                        "Toolhelp module enumeration failed; trying the read-only target PEB"
                    );
                }
                let module_base =
                    resolve_module_base(toolhelp_result, || memory.main_image_base_from_peb())?;
                (SelectedMemory::Process(memory), selected_pid, module_base)
            }
            MemoryTransport::Driver => {
                let client = DriverClient::connect(driver_address)
                    .context("connect explicit kernel-driver memory transport")?;
                let read_protocol = client
                    .negotiate_read_protocol()
                    .context("negotiate Kernel Driver read protocol")?;
                tracing::info!(
                    read_protocol = ?read_protocol,
                    "Kernel Driver read protocol negotiated"
                );
                let module_base = client
                    .get_module_base(selected_pid, process.to_owned())
                    .context("resolve target module through kernel driver")?;
                (
                    SelectedMemory::Driver {
                        client,
                        pid: selected_pid,
                        read_protocol,
                    },
                    selected_pid,
                    module_base,
                )
            }
        };
        tracing::info!(
            transport = %transport,
            pid,
            working_set_size = working_set_size.map(|value| value.to_string()).unwrap_or_else(|| "not-ranked".into()),
            module_base = format!("0x{module_base:016X}"),
            read_workers = if transport == MemoryTransport::Driver {
                DRIVER_MAX_IN_FLIGHT_READS
            } else {
                tuning.read_workers
            },
            compute_workers = tuning.compute_workers,
            walk_batch_slots = tuning.walk_batch_slots,
            "Target process attached"
        );
        Ok(Self {
            memory,
            module_base,
            tuning,
            pid: pid as u32,
        })
    }
}

/// Select the production semantic target through the game window class only.
/// No process-name enumeration or resident-memory ranking is used here.
pub fn unreal_window_pid() -> anyhow::Result<u32> {
    unreal_window_pid_with(&SystemUnrealWindowLookup)
}

/// Stable identity for one Windows process lifetime. PID equality alone cannot
/// distinguish a still-running SDK capture target from PID reuse after exit.
pub fn process_creation_identity(pid: u32) -> anyhow::Result<u64> {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    if pid == 0 {
        anyhow::bail!("process creation identity requires a nonzero PID");
    }
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        .with_context(|| format!("OpenProcess({pid}) for process creation identity"))?;
    let result = (|| {
        let mut created = FILETIME::default();
        let mut exited = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        unsafe { GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user) }
            .with_context(|| format!("GetProcessTimes({pid})"))?;
        let identity = (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);
        if identity == 0 {
            anyhow::bail!("process {pid} reported an empty creation identity");
        }
        Ok(identity)
    })();
    let _ = unsafe { windows::Win32::Foundation::CloseHandle(handle) };
    result
}

trait UnrealWindowLookup {
    fn lookup(&self) -> anyhow::Result<Option<(u32, u32)>>;
}

struct SystemUnrealWindowLookup;

impl UnrealWindowLookup for SystemUnrealWindowLookup {
    fn lookup(&self) -> anyhow::Result<Option<(u32, u32)>> {
        use std::os::windows::ffi::OsStrExt;
        use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId};
        use windows::core::PCWSTR;

        let class = std::ffi::OsStr::new("UnrealWindow")
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>();
        let window = match unsafe { FindWindowW(PCWSTR(class.as_ptr()), PCWSTR::null()) } {
            Ok(window) => window,
            Err(_) => return Ok(None),
        };
        let mut pid = 0u32;
        let thread = unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
        Ok(Some((thread, pid)))
    }
}

fn unreal_window_pid_with(lookup: &impl UnrealWindowLookup) -> anyhow::Result<u32> {
    let Some((thread, pid)) = lookup
        .lookup()
        .context("query the UnrealWindow class and owning process")?
    else {
        anyhow::bail!("UnrealWindow is absent; no process-name fallback is allowed")
    };
    if thread == 0 || pid == 0 {
        anyhow::bail!("UnrealWindow did not yield a valid process ID");
    }
    Ok(pid)
}

fn enumerate_process_ids(process_name: &str) -> anyhow::Result<Vec<u32>> {
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };

    let snapshot =
        unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }.context("snapshot processes")?;
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let result = (|| {
        unsafe { Process32FirstW(snapshot, &mut entry) }.context("read first process")?;
        let mut matches = Vec::new();
        loop {
            if wide_string(&entry.szExeFile).eq_ignore_ascii_case(process_name) {
                matches.push(entry.th32ProcessID);
            }
            if unsafe { Process32NextW(snapshot, &mut entry) }.is_err() {
                break;
            }
        }
        Ok(matches)
    })();
    let _ = unsafe { windows::Win32::Foundation::CloseHandle(snapshot) };
    result
}

fn query_working_set_size(pid: u32) -> anyhow::Result<u64> {
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        .with_context(|| format!("OpenProcess({pid}) for resident-memory query"))?;
    let result = (|| {
        let mut counters = PROCESS_MEMORY_COUNTERS {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        unsafe { GetProcessMemoryInfo(handle, &mut counters, counters.cb) }
            .with_context(|| format!("GetProcessMemoryInfo({pid})"))?;
        Ok(counters.WorkingSetSize as u64)
    })();
    let _ = unsafe { windows::Win32::Foundation::CloseHandle(handle) };
    result
}

fn rank_process_candidates<I>(process_name: &str, candidates: I) -> anyhow::Result<ProcessCandidate>
where
    I: IntoIterator<Item = (u32, anyhow::Result<u64>)>,
{
    let mut selected = None::<ProcessCandidate>;
    let mut failures = Vec::new();
    for (pid, result) in candidates {
        match result {
            Ok(working_set_size) => {
                let candidate = ProcessCandidate {
                    pid,
                    working_set_size,
                };
                if selected.is_none_or(|current| {
                    candidate.working_set_size > current.working_set_size
                        || (candidate.working_set_size == current.working_set_size
                            && candidate.pid < current.pid)
                }) {
                    selected = Some(candidate);
                }
            }
            Err(error) => failures.push(format!("PID {pid}: {error:#}")),
        }
    }
    let Some(selected) = selected else {
        anyhow::bail!(
            "no rankable '{process_name}' process remained after resident-memory queries; failures: {}",
            if failures.is_empty() {
                "none".into()
            } else {
                failures.join(" | ")
            }
        );
    };
    for failure in failures {
        tracing::warn!(
            process = process_name,
            failure,
            "Skipping unqueryable process candidate"
        );
    }
    Ok(selected)
}

fn select_process(process_name: &str) -> anyhow::Result<ProcessCandidate> {
    let pids = enumerate_process_ids(process_name)?;
    if pids.is_empty() {
        anyhow::bail!("process '{process_name}' was not found");
    }
    rank_process_candidates(
        process_name,
        pids.into_iter()
            .map(|pid| (pid, query_working_set_size(pid))),
    )
}

fn find_module_base(pid: u32, module_name: &str) -> anyhow::Result<u64> {
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW, TH32CS_SNAPMODULE,
        TH32CS_SNAPMODULE32,
    };

    let snapshot =
        unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid) }
            .with_context(|| format!("snapshot modules for process {pid}"))?;
    let mut entry = MODULEENTRY32W {
        dwSize: std::mem::size_of::<MODULEENTRY32W>() as u32,
        ..Default::default()
    };
    let result = (|| {
        unsafe { Module32FirstW(snapshot, &mut entry) }.context("read first module")?;
        loop {
            if wide_string(&entry.szModule).eq_ignore_ascii_case(module_name) {
                return Ok(entry.modBaseAddr as usize as u64);
            }
            if unsafe { Module32NextW(snapshot, &mut entry) }.is_err() {
                break;
            }
        }
        anyhow::bail!("module '{module_name}' was not found in process {pid}")
    })();
    let _ = unsafe { windows::Win32::Foundation::CloseHandle(snapshot) };
    result
}

fn resolve_module_base(
    toolhelp_result: anyhow::Result<u64>,
    peb_lookup: impl FnOnce() -> anyhow::Result<u64>,
) -> anyhow::Result<u64> {
    match toolhelp_result {
        Ok(module_base) => Ok(module_base),
        Err(toolhelp_error) => peb_lookup().map_err(|peb_error| {
            anyhow::anyhow!(
                "Toolhelp module lookup failed ({toolhelp_error:#}); target PEB main-image fallback failed ({peb_error:#})"
            )
        }),
    }
}

fn wide_string(value: &[u16]) -> String {
    let end = value
        .iter()
        .position(|character| *character == 0)
        .unwrap_or(value.len());
    String::from_utf16_lossy(&value[..end])
}

#[cfg(test)]
#[derive(Clone)]
pub struct FakeMemory {
    bytes: std::collections::BTreeMap<u64, u8>,
}

#[cfg(test)]
impl FakeMemory {
    pub fn new() -> Self {
        Self {
            bytes: std::collections::BTreeMap::new(),
        }
    }

    pub fn write(&mut self, address: u64, data: &[u8]) {
        for (offset, byte) in data.iter().enumerate() {
            self.bytes.insert(address + offset as u64, *byte);
        }
    }

    pub fn write_u64(&mut self, address: u64, value: u64) {
        self.write(address, &value.to_le_bytes());
    }

    pub fn write_u32(&mut self, address: u64, value: u32) {
        self.write(address, &value.to_le_bytes());
    }
}

#[cfg(test)]
impl MemoryReader for FakeMemory {
    fn read_bytes(&self, address: u64, size: usize) -> anyhow::Result<Vec<u8>> {
        (0..size)
            .map(|offset| {
                self.bytes
                    .get(&(address + offset as u64))
                    .copied()
                    .ok_or_else(|| {
                        anyhow::anyhow!(
                            "fake memory missing byte at 0x{:016X}",
                            address + offset as u64
                        )
                    })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;

    #[test]
    fn compute_worker_pool_configuration_survives_a_complete_recapture() {
        let workers = MemoryTuning::default().compute_workers;
        configure_compute_workers(workers).expect("initial SDK capture configures compute workers");
        configure_compute_workers(workers)
            .expect("a complete SDK recapture must reuse the configured compute workers");

        let different_workers = if workers == 1 { 2 } else { 1 };
        let error = configure_compute_workers(different_workers)
            .expect_err("a recapture must not silently change the process-global worker count");
        assert!(
            error
                .to_string()
                .contains("global compute worker pool is already configured"),
            "{error:#}"
        );
    }

    struct FakeWindowLookup(Option<(u32, u32)>);

    impl UnrealWindowLookup for FakeWindowLookup {
        fn lookup(&self) -> anyhow::Result<Option<(u32, u32)>> {
            Ok(self.0)
        }
    }

    #[test]
    fn module_base_falls_back_to_the_main_image_peb_when_toolhelp_is_denied() {
        let selected = resolve_module_base(Err(anyhow::anyhow!("Toolhelp access denied")), || {
            Ok(0x0000_7FF7_29D3_0000)
        })
        .expect("the readable target PEB must recover the main image base");

        assert_eq!(selected, 0x0000_7FF7_29D3_0000);
    }

    #[test]
    fn module_base_keeps_a_successful_toolhelp_result_without_peb_fallback() {
        let selected = resolve_module_base(Ok(0x1400_0000), || {
            panic!("PEB fallback must not run after Toolhelp succeeds")
        })
        .expect("Toolhelp module base");

        assert_eq!(selected, 0x1400_0000);
    }

    #[test]
    fn module_base_reports_both_toolhelp_and_peb_failures() {
        let error = resolve_module_base(Err(anyhow::anyhow!("Toolhelp access denied")), || {
            Err(anyhow::anyhow!("PEB read denied"))
        })
        .expect_err("both failed discovery mechanisms must stop attachment");
        let detail = format!("{error:#}");

        assert!(detail.contains("Toolhelp access denied"));
        assert!(detail.contains("PEB read denied"));
    }

    #[test]
    fn unreal_window_selection_fails_closed_and_returns_only_a_nonzero_pid() {
        let absent = unreal_window_pid_with(&FakeWindowLookup(None)).unwrap_err();
        assert!(format!("{absent:#}").contains("no process-name fallback"));
        assert!(unreal_window_pid_with(&FakeWindowLookup(Some((0, 42)))).is_err());
        assert!(unreal_window_pid_with(&FakeWindowLookup(Some((7, 0)))).is_err());
        assert_eq!(
            unreal_window_pid_with(&FakeWindowLookup(Some((7, 42)))).unwrap(),
            42
        );

        let source = include_str!("memory.rs");
        let route = source
            .split("pub fn unreal_window_pid()")
            .nth(1)
            .and_then(|tail| tail.split("fn enumerate_process_ids(").next())
            .unwrap();
        assert!(!route.contains("select_process("));
        assert!(!route.contains("working_set_size"));
    }

    #[test]
    fn scattered_read_batches_stay_within_proven_safe_response_budget() {
        let requests = (0..1_000)
            .map(|index| (0x1000_0000 + index * 0x100, 0x38usize))
            .collect::<Vec<_>>();

        let ranges = batch_ranges(&requests).expect("plan batch ranges");

        assert!(
            ranges.len() > 1,
            "unsafe planner emitted one oversized batch"
        );
        assert_eq!(ranges.first().unwrap().start, 0);
        assert_eq!(ranges.last().unwrap().end, requests.len());
        for range in ranges {
            let response_bytes = requests[range].iter().map(|(_, size)| *size).sum::<usize>();
            assert!(response_bytes <= crate::driver::BATCH_SAFE_RESPONSE_BYTES);
        }
    }

    #[test]
    fn unsafe_scattered_ranges_become_ordered_direct_singletons() {
        let requests = [
            (0x1000, crate::driver::MAX_DATA_BUFFER + 1),
            (0x2000, 8usize),
        ];
        let ranges = batch_ranges(&requests).expect("plan unsafe fallback ranges");

        assert_eq!(ranges, vec![0..1, 1..2]);
        assert!(!driver_batch_safe(&requests[ranges[0].clone()]));
        assert!(driver_batch_safe(&requests[ranges[1].clone()]));
    }

    #[test]
    fn memory_adapter_preserves_every_driver_classification_and_evidence() {
        let cases = [
            (WireReadOutcome::Success, MemoryReadOutcome::Success, 4usize),
            (WireReadOutcome::Partial, MemoryReadOutcome::Partial, 2),
            (
                WireReadOutcome::NonResident,
                MemoryReadOutcome::NonResident,
                0,
            ),
            (WireReadOutcome::Invalid, MemoryReadOutcome::Invalid, 0),
            (
                WireReadOutcome::MappingChanged,
                MemoryReadOutcome::MappingChanged,
                0,
            ),
            (
                WireReadOutcome::PageTableReadFailed,
                MemoryReadOutcome::PageTableReadFailed,
                0,
            ),
            (
                WireReadOutcome::ProcessUnavailable,
                MemoryReadOutcome::ProcessUnavailable,
                0,
            ),
        ];
        for (wire, expected, transferred) in cases {
            let result = DriverReadResult {
                outcome: wire,
                requested: 4,
                transferred: transferred as u32,
                bytes: vec![0xA5; transferred],
                evidence: DriverPagingEvidence {
                    mapping: crate::driver::DriverMappingKind::DemandZero,
                    failing_level: crate::driver::DriverPagingLevel::Pt,
                    retry_count: 1,
                    raw_valid_mask: 0x0F,
                    nt_status: -1,
                    physical_copy_transferred: transferred as u32,
                    failing_address: 0xDEAD_BEEF,
                    directory_table_base: 0x1000,
                    physical_address: 0x2000,
                    pml4e: 1,
                    pdpte: 2,
                    pde: 3,
                    pte: 4,
                    prototype_pte_address: 5,
                    prototype_pte: 6,
                },
            };
            let adapted: MemoryReadResult = (0xCAFE, result).into();
            assert_eq!(adapted.outcome, expected);
            assert_eq!(adapted.requested, 4);
            assert_eq!(adapted.bytes.len(), transferred);
            let evidence = adapted.evidence.expect("retain paging evidence");
            assert_eq!(evidence.failing_address, 0xDEAD_BEEF);
            assert_eq!(evidence.physical_copy_transferred, transferred as u32);
        }
    }

    #[test]
    fn live_memory_uses_the_negotiated_legacy_direct_read_protocol() {
        let xor = |bytes: &[u8]| {
            bytes
                .iter()
                .enumerate()
                .map(|(index, byte)| byte ^ b"MySecretKey12345"[index % 16])
                .collect::<Vec<_>>()
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let driver_address = listener.local_addr().unwrap().to_string();
        let server = thread::spawn(move || {
            let (mut command_connection, _) = listener.accept().unwrap();
            let mut request = [0u8; 26];
            command_connection.read_exact(&mut request).unwrap();

            let bytes = [0xDE, 0xAD, 0xBE, 0xEF];
            let mut response = vec![0xBB, 0x00, 4, 0, 0, 0];
            response.extend_from_slice(&bytes);
            command_connection.write_all(&xor(&response)).unwrap();
        });
        let client = DriverClient::connect(&driver_address).unwrap();
        let memory =
            LiveMemory::with_protocol(&client, 7, crate::driver::DriverReadProtocol::Legacy);

        assert_eq!(
            memory.read_bytes(0x1000, 4).unwrap(),
            vec![0xDE, 0xAD, 0xBE, 0xEF]
        );
        server.join().unwrap();
    }

    #[test]
    fn legacy_live_memory_batches_as_individual_direct_reads() {
        let xor = |bytes: &[u8]| {
            bytes
                .iter()
                .enumerate()
                .map(|(index, byte)| byte ^ b"MySecretKey12345"[index % 16])
                .collect::<Vec<_>>()
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let driver_address = listener.local_addr().unwrap().to_string();
        let server = thread::spawn(move || {
            let (mut persistent_connection, _) = listener.accept().unwrap();
            for value in [0xAA, 0xBB] {
                let mut encrypted_request = [0u8; 26];
                persistent_connection
                    .read_exact(&mut encrypted_request)
                    .unwrap();
                let request = xor(&encrypted_request);
                assert_eq!(request[1], 0x07);
                let mut response = vec![0xBB, 0x00, 4, 0, 0, 0];
                response.extend_from_slice(&[value; 4]);
                persistent_connection.write_all(&xor(&response)).unwrap();
            }
        });
        let client = DriverClient::connect(&driver_address).unwrap();
        let memory =
            LiveMemory::with_protocol(&client, 7, crate::driver::DriverReadProtocol::Legacy);

        let outcomes = memory.read_batch_outcomes(&[(0x1000, 4), (0x2000, 4)]);

        assert!(outcomes.iter().all(MemoryReadResult::is_full_success));
        assert_eq!(outcomes[0].bytes, vec![0xAA; 4]);
        assert_eq!(outcomes[1].bytes, vec![0xBB; 4]);
        server.join().unwrap();
    }

    #[test]
    fn driver_attachment_uses_the_protocol_advertised_by_the_server() {
        fn xor(bytes: &[u8]) -> Vec<u8> {
            bytes
                .iter()
                .enumerate()
                .map(|(index, byte)| byte ^ b"MySecretKey12345"[index % 16])
                .collect()
        }

        fn read_packet(stream: &mut std::net::TcpStream) -> Vec<u8> {
            let mut encrypted_header = [0u8; 6];
            stream.read_exact(&mut encrypted_header).unwrap();
            let header = xor(&encrypted_header);
            let size = u32::from_le_bytes(header[2..6].try_into().unwrap()) as usize;
            let mut encrypted_data = vec![0u8; size];
            stream.read_exact(&mut encrypted_data).unwrap();
            let mut encrypted_packet = encrypted_header.to_vec();
            encrypted_packet.extend_from_slice(&encrypted_data);
            xor(&encrypted_packet)
        }

        fn write_response(stream: &mut std::net::TcpStream, payload: &[u8]) {
            let mut response = vec![0xBB, 0x00];
            response.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            response.extend_from_slice(payload);
            stream.write_all(&xor(&response)).unwrap();
        }

        const MODULE_BASE: u64 = 0x7FF7_D83A_0000;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let driver_address = listener.local_addr().unwrap().to_string();
        let server = thread::spawn(move || {
            let (mut persistent_connection, _) = listener.accept().unwrap();
            let info = read_packet(&mut persistent_connection);
            assert_eq!(info[1], 0x02);
            write_response(&mut persistent_connection, b"1");

            let module = read_packet(&mut persistent_connection);
            assert_eq!(module[1], 0x06);
            write_response(&mut persistent_connection, &MODULE_BASE.to_le_bytes());

            let read = read_packet(&mut persistent_connection);
            assert_eq!(read[1], 0x07);
            write_response(&mut persistent_connection, &[1, 2, 3, 4]);
        });

        let attached = AttachedProcess::attach_pid(
            MemoryTransport::Driver,
            7,
            "TslGame.exe",
            &driver_address,
            MemoryTuning::default(),
        )
        .unwrap();

        assert_eq!(attached.module_base, MODULE_BASE);
        assert_eq!(
            attached.memory.read_bytes(0x1000, 4).unwrap(),
            vec![1, 2, 3, 4]
        );
        server.join().unwrap();
    }

    struct CountingMemory {
        reads: AtomicUsize,
    }

    impl MemoryReader for CountingMemory {
        fn read_bytes(&self, address: u64, size: usize) -> anyhow::Result<Vec<u8>> {
            self.reads.fetch_add(1, Ordering::Relaxed);
            Ok((0..size)
                .map(|offset| address.wrapping_add(offset as u64) as u8)
                .collect())
        }
    }

    #[test]
    fn capture_ranges_deduplicates_equal_live_reads() {
        let memory = CountingMemory {
            reads: AtomicUsize::new(0),
        };
        let capture = CapturedRanges::capture(
            &memory,
            &[(0x1000, 8), (0x2000, 4), (0x1000, 8), (0x2000, 4)],
        );

        assert_eq!(capture.unique_range_count(), 2);
        assert_eq!(memory.reads.load(Ordering::Relaxed), 2);
        assert_eq!(capture.bytes(0x1000, 8).unwrap().len(), 8);
    }

    #[test]
    fn tuning_rejects_unbounded_worker_and_window_values() {
        assert!(MemoryTuning::new(Some(0), None, None).is_err());
        assert!(MemoryTuning::new(Some(MAX_READ_WORKERS + 1), None, None).is_err());
        assert!(MemoryTuning::new(None, Some(0), None).is_err());
        assert!(MemoryTuning::new(None, None, Some(MAX_WALK_BATCH_SLOTS + 1)).is_err());
        assert_eq!(
            MemoryTuning::new(Some(2), Some(3), Some(512)).unwrap(),
            MemoryTuning {
                read_workers: 2,
                compute_workers: 3,
                walk_batch_slots: 512,
            }
        );
    }

    #[test]
    fn driver_fallback_contract_is_single_flight_and_bounded() {
        assert_eq!(DRIVER_MAX_IN_FLIGHT_READS, 1);
        assert_eq!(crate::driver::BATCH_SAFE_RESPONSE_BYTES, 3_800);
        let max_safe_payload = crate::driver::BATCH_SAFE_RESPONSE_BYTES
            - crate::driver::BATCH_RESULT_HEADER_SIZE
            - crate::driver::READ_RESULT_HEADER_SIZE;
        assert!(driver_batch_safe(&[(0x1000, max_safe_payload)]));
        assert!(!driver_batch_safe(&[(0x1000, max_safe_payload + 1)]));
    }

    #[test]
    fn zero_filled_driver_batch_pointer_requires_successful_direct_verification() {
        let requests = [(0x5000_1230, 8usize)];
        let results = verify_driver_batch_results(&requests, Ok(vec![vec![0; 8]]), |address, _| {
            anyhow::bail!("simulated Kernel Driver transport error while reading 0x{address:016X}")
        });

        let error = format!("{:#}", results.into_iter().next().unwrap().unwrap_err());
        assert!(error.contains("0x0000000050001230"));
        assert!(error.contains("unverifiable zero-filled pointer"));
        assert!(error.contains("simulated Kernel Driver transport error"));
    }

    #[test]
    fn readable_zero_driver_pointer_remains_a_verified_empty_slot() {
        let requests = [(0x5000_1230, 8usize)];
        let mut direct_reads = 0usize;
        let results = verify_driver_batch_results(&requests, Ok(vec![vec![0; 8]]), |_, size| {
            direct_reads += 1;
            Ok(vec![0; size])
        });

        assert_eq!(direct_reads, 1);
        assert_eq!(results.into_iter().next().unwrap().unwrap(), vec![0; 8]);
    }

    #[test]
    fn process_selection_covers_zero_one_multiple_unqueryable_and_ties() {
        assert!(rank_process_candidates("TslGame.exe", Vec::new()).is_err());
        assert_eq!(
            rank_process_candidates("TslGame.exe", [(41, Ok(12_000))]).unwrap(),
            ProcessCandidate {
                pid: 41,
                working_set_size: 12_000,
            }
        );
        assert_eq!(
            rank_process_candidates(
                "TslGame.exe",
                [(41, Ok(84 * 1024 * 1024)), (73, Ok(7_812 * 1024 * 1024))],
            )
            .unwrap()
            .pid,
            73
        );
        assert_eq!(
            rank_process_candidates(
                "TslGame.exe",
                [
                    (41, Err(anyhow::anyhow!("access denied"))),
                    (73, Ok(256 * 1024 * 1024)),
                ],
            )
            .unwrap()
            .pid,
            73
        );
        assert!(
            rank_process_candidates("TslGame.exe", [(41, Err(anyhow::anyhow!("access denied")))],)
                .unwrap_err()
                .to_string()
                .contains("no rankable")
        );
        assert_eq!(
            rank_process_candidates("TslGame.exe", [(73, Ok(1_000)), (41, Ok(1_000))])
                .unwrap()
                .pid,
            41
        );
    }
}
