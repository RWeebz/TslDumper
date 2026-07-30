//! Deep Runtime Catalog Refresh module.
//!
//! The TUI crosses this seam with only a verified detached SDK baseline and an
//! opaque session capability. Process attachment, the retained RuntimeHandoff,
//! MemoryReader implementations, and individual detector operations stay
//! behind the production adapter.

use crate::runtime_selection::{RuntimeDiscoveryTargetId, RuntimeTargetOutcomeRecord};
use crate::sdk_snapshot::{
    BuildIdentity, CaptureId, DiscoveryStatus, RuntimeDiscoveryRecord, RuntimeOffsetId,
    RuntimeRefreshId, SdkAuthorityModel, SdkSnapshot,
};
use anyhow::Context;
use std::collections::BTreeMap;
#[cfg(test)]
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RuntimeRefreshStage {
    Reattaching,
    ValidatingModule,
    ValidatingSdkProvenance,
    ValidatingObjectSnapshot,
    ValidatingCatalog,
    Detaching,
    Detached,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RuntimeRefreshItem {
    Stage(RuntimeRefreshStage),
    Discovery(RuntimeOffsetId),
    Target(RuntimeDiscoveryTargetId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeRefreshStatus {
    Pending,
    Running,
    Unique,
    Missing,
    Ambiguous,
    Unsupported,
    ReadFailed,
    Blocked,
    Cancelling,
    Cancelled,
    Failed,
    Detached,
}

impl From<DiscoveryStatus> for RuntimeRefreshStatus {
    fn from(status: DiscoveryStatus) -> Self {
        match status {
            DiscoveryStatus::Unique => Self::Unique,
            DiscoveryStatus::Missing => Self::Missing,
            DiscoveryStatus::Ambiguous => Self::Ambiguous,
            DiscoveryStatus::Unsupported => Self::Unsupported,
            DiscoveryStatus::ReadFailed => Self::ReadFailed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeRefreshProgress {
    pub completed: u32,
    pub total: u32,
}

impl RuntimeRefreshProgress {
    pub fn new(completed: u32, total: u32) -> anyhow::Result<Self> {
        if total == 0 || completed > total {
            anyhow::bail!(
                "runtime refresh progress must be bounded by a nonzero total ({completed}/{total})"
            );
        }
        Ok(Self { completed, total })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProvisionalRuntimeOutcome {
    Discovery(RuntimeDiscoveryRecord),
    Target(RuntimeTargetOutcomeRecord),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeRefreshEvent {
    pub refresh_id: RuntimeRefreshId,
    pub sequence: u64,
    pub item: RuntimeRefreshItem,
    pub status: RuntimeRefreshStatus,
    pub progress: Option<RuntimeRefreshProgress>,
    pub provisional_outcome: Option<ProvisionalRuntimeOutcome>,
    pub diagnostic: String,
    pub elapsed: Duration,
}

#[derive(Debug, Clone)]
pub struct RuntimeRefreshAdapterEvent {
    pub item: RuntimeRefreshItem,
    pub status: RuntimeRefreshStatus,
    pub progress: Option<RuntimeRefreshProgress>,
    pub provisional_outcome: Option<ProvisionalRuntimeOutcome>,
    pub diagnostic: String,
}

impl RuntimeRefreshAdapterEvent {
    pub fn stage(
        stage: RuntimeRefreshStage,
        status: RuntimeRefreshStatus,
        diagnostic: impl Into<String>,
    ) -> Self {
        Self {
            item: RuntimeRefreshItem::Stage(stage),
            status,
            progress: None,
            provisional_outcome: None,
            diagnostic: diagnostic.into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RuntimeRefreshCancellation {
    requested: Arc<AtomicBool>,
}

impl Default for RuntimeRefreshCancellation {
    fn default() -> Self {
        Self {
            requested: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl RuntimeRefreshCancellation {
    pub fn request(&self) {
        self.requested.store(true, Ordering::Release);
    }

    pub fn is_requested(&self) -> bool {
        self.requested.load(Ordering::Acquire)
    }
}

#[derive(Debug, Clone)]
pub struct RuntimeCatalogRefreshRequest {
    pub baseline: SdkSnapshot,
    pub refresh_id: RuntimeRefreshId,
}

#[derive(Debug, Clone)]
pub enum RuntimeRefreshTerminal {
    Completed {
        candidate: Box<SdkSnapshot>,
        debug_candidates: Vec<crate::sdk_snapshot::DiscoveryDebugCandidate>,
    },
    Cancelled {
        diagnostic: String,
    },
    Failed {
        diagnostic: String,
        recapture_required: bool,
    },
}

#[derive(Debug, Clone)]
pub struct RuntimeCatalogRefreshOutcome {
    pub refresh_id: RuntimeRefreshId,
    pub terminal: RuntimeRefreshTerminal,
    pub detached: bool,
    pub elapsed: Duration,
}

#[derive(Debug, Clone)]
pub struct RuntimeRefreshAdapterOutcome {
    pub terminal: RuntimeRefreshTerminal,
    pub detached: bool,
}

pub trait RuntimeCatalogRefreshAdapter: Send {
    fn refresh(
        &mut self,
        request: RuntimeCatalogRefreshRequest,
        emit: &mut dyn FnMut(RuntimeRefreshAdapterEvent),
        cancellation: &RuntimeRefreshCancellation,
    ) -> RuntimeRefreshAdapterOutcome;
}

struct RuntimeRefreshCapabilityState {
    root_build: BuildIdentity,
    root_capture_id: CaptureId,
    debug_discovery: bool,
    adapter: Mutex<Box<dyn RuntimeCatalogRefreshAdapter>>,
    active: AtomicBool,
}

/// Session-scoped and intentionally nonserializable authority to reattach.
///
/// Its fields are private so callers cannot recover a PID, RuntimeHandoff,
/// MemoryReader, process handle, or Live Address from the capability.
#[derive(Clone)]
pub struct RuntimeRefreshCapability {
    state: Arc<RuntimeRefreshCapabilityState>,
}

impl RuntimeRefreshCapability {
    #[cfg(test)]
    pub(crate) fn new(
        baseline: &SdkSnapshot,
        adapter: impl RuntimeCatalogRefreshAdapter + 'static,
    ) -> anyhow::Result<Self> {
        Self::new_with_debug(baseline, adapter, false)
    }

    pub(crate) fn new_with_debug(
        baseline: &SdkSnapshot,
        adapter: impl RuntimeCatalogRefreshAdapter + 'static,
        debug_discovery: bool,
    ) -> anyhow::Result<Self> {
        baseline.verify()?;
        if !matches!(
            baseline.authority_model,
            SdkAuthorityModel::CurrentInvocationSemantic
        ) {
            anyhow::bail!(
                "runtime refresh capability requires Current-Invocation Semantic Authority"
            );
        }
        Ok(Self {
            state: Arc::new(RuntimeRefreshCapabilityState {
                root_build: baseline.provenance.build.clone(),
                root_capture_id: baseline.provenance.capture_id.clone(),
                debug_discovery,
                adapter: Mutex::new(Box::new(adapter)),
                active: AtomicBool::new(false),
            }),
        })
    }

    #[cfg(test)]
    pub fn is_active(&self) -> bool {
        self.state.active.load(Ordering::Acquire)
    }

    pub fn debug_discovery_enabled(&self) -> bool {
        self.state.debug_discovery
    }
}

pub struct RuntimeCatalogRefresh;

impl RuntimeCatalogRefresh {
    #[cfg(test)]
    pub fn run(
        baseline: SdkSnapshot,
        capability: &RuntimeRefreshCapability,
        cancellation: &RuntimeRefreshCancellation,
        mut emit: impl FnMut(RuntimeRefreshEvent),
    ) -> anyhow::Result<RuntimeCatalogRefreshOutcome> {
        validate_refresh_start(&baseline, capability)?;
        let guard = reserve_refresh(capability)?;
        let refresh_id = RuntimeRefreshId::for_current_attempt();
        let outcome = run_reserved(baseline, capability, refresh_id, cancellation, &mut emit);
        drop(guard);
        outcome
    }

    pub fn start(
        baseline: SdkSnapshot,
        capability: RuntimeRefreshCapability,
    ) -> anyhow::Result<RuntimeCatalogRefreshRun> {
        validate_refresh_start(&baseline, &capability)?;
        let guard = reserve_refresh(&capability)?;
        let refresh_id = RuntimeRefreshId::for_current_attempt();
        let cancellation = RuntimeRefreshCancellation::default();
        let worker_cancellation = cancellation.clone();
        let worker_refresh_id = refresh_id.clone();
        let active = capability.state.clone();
        let (sender, receiver) = mpsc::channel();
        std::thread::Builder::new()
            .name("runtime-catalog-refresh".into())
            .spawn(move || {
                let outcome = run_reserved(
                    baseline,
                    &capability,
                    worker_refresh_id.clone(),
                    &worker_cancellation,
                    &mut |event| {
                        let _ = sender.send(RuntimeCatalogRefreshMessage::Event(Box::new(event)));
                    },
                )
                .unwrap_or_else(|error| RuntimeCatalogRefreshOutcome {
                    refresh_id: worker_refresh_id,
                    terminal: RuntimeRefreshTerminal::Failed {
                        diagnostic: format!("{error:#}"),
                        recapture_required: false,
                    },
                    detached: false,
                    elapsed: Duration::ZERO,
                });
                drop(guard);
                let _ = sender.send(RuntimeCatalogRefreshMessage::Finished(outcome));
            })
            .map_err(|error| {
                active.active.store(false, Ordering::Release);
                anyhow::anyhow!(error).context("start Runtime Catalog Refresh worker")
            })?;
        Ok(RuntimeCatalogRefreshRun {
            refresh_id,
            cancellation,
            receiver,
        })
    }
}

struct ActiveRefreshGuard {
    state: Arc<RuntimeRefreshCapabilityState>,
}

impl Drop for ActiveRefreshGuard {
    fn drop(&mut self) {
        self.state.active.store(false, Ordering::Release);
    }
}

fn reserve_refresh(capability: &RuntimeRefreshCapability) -> anyhow::Result<ActiveRefreshGuard> {
    capability
        .state
        .active
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .map_err(|_| anyhow::anyhow!("a Runtime Catalog Refresh is already active"))?;
    Ok(ActiveRefreshGuard {
        state: capability.state.clone(),
    })
}

fn validate_refresh_start(
    baseline: &SdkSnapshot,
    capability: &RuntimeRefreshCapability,
) -> anyhow::Result<()> {
    baseline
        .verify()
        .context("verify the detached SDK baseline before runtime refresh")?;
    if !matches!(
        baseline.authority_model,
        SdkAuthorityModel::CurrentInvocationSemantic
    ) {
        anyhow::bail!(
            "Runtime Catalog Refresh is unavailable outside Current-Invocation Semantic Authority"
        );
    }
    if baseline.provenance.build != capability.state.root_build
        || baseline.provenance.capture_id != capability.state.root_capture_id
    {
        anyhow::bail!(
            "runtime refresh capability does not match the SDK baseline build and root capture identity; perform a complete SDK recapture"
        );
    }
    Ok(())
}

fn run_reserved(
    baseline: SdkSnapshot,
    capability: &RuntimeRefreshCapability,
    refresh_id: RuntimeRefreshId,
    cancellation: &RuntimeRefreshCancellation,
    emit: &mut dyn FnMut(RuntimeRefreshEvent),
) -> anyhow::Result<RuntimeCatalogRefreshOutcome> {
    let started = Instant::now();
    let mut sequence = 0_u64;
    let mut event_error = None;
    let root_build = baseline.provenance.build.clone();
    let root_capture_id = baseline.provenance.capture_id.clone();
    let mut observed = BTreeMap::<
        RuntimeRefreshItem,
        (RuntimeRefreshStatus, Option<RuntimeRefreshProgress>),
    >::new();
    let mut stamp = |event: RuntimeRefreshAdapterEvent| {
        if event_error.is_some() {
            return;
        }
        if let Err(error) =
            validate_adapter_event(&event, &refresh_id, &root_build, &root_capture_id)
        {
            event_error = Some(error);
            return;
        }
        observed.insert(event.item, (event.status, event.progress));
        sequence = sequence.saturating_add(1);
        emit(RuntimeRefreshEvent {
            refresh_id: refresh_id.clone(),
            sequence,
            item: event.item,
            status: event.status,
            progress: event.progress,
            provisional_outcome: event.provisional_outcome,
            diagnostic: event.diagnostic,
            elapsed: started.elapsed(),
        });
    };
    let request = RuntimeCatalogRefreshRequest {
        baseline,
        refresh_id: refresh_id.clone(),
    };
    let mut adapter = capability
        .state
        .adapter
        .lock()
        .map_err(|_| anyhow::anyhow!("runtime refresh capability adapter lock was poisoned"))?;
    let adapter_outcome = adapter.refresh(request, &mut stamp, cancellation);
    drop(adapter);

    let mut terminal = if let Some(error) = event_error {
        RuntimeRefreshTerminal::Failed {
            diagnostic: format!("runtime refresh adapter emitted an invalid event: {error:#}"),
            recapture_required: false,
        }
    } else if cancellation.is_requested() {
        RuntimeRefreshTerminal::Cancelled {
            diagnostic:
                "runtime refresh cancellation was acknowledged; provisional evidence was discarded"
                    .into(),
        }
    } else {
        adapter_outcome.terminal
    };
    if !capability.state.debug_discovery
        && let RuntimeRefreshTerminal::Completed {
            debug_candidates, ..
        } = &mut terminal
    {
        debug_candidates.clear();
    }
    let mut detached = adapter_outcome.detached;
    if let RuntimeRefreshTerminal::Completed { candidate, .. } = &terminal {
        let validation = validate_completed_candidate(
            candidate,
            &refresh_id,
            &capability.state.root_build,
            &capability.state.root_capture_id,
            detached,
        );
        if let Err(error) = validation {
            terminal = RuntimeRefreshTerminal::Failed {
                diagnostic: format!(
                    "runtime refresh candidate failed complete detached validation: {error:#}"
                ),
                recapture_required: !detached,
            };
        }
    }
    if !detached && matches!(terminal, RuntimeRefreshTerminal::Cancelled { .. }) {
        terminal = RuntimeRefreshTerminal::Failed {
            diagnostic:
                "runtime refresh cancellation completed without confirming process detachment"
                    .into(),
            recapture_required: true,
        };
    }
    if matches!(terminal, RuntimeRefreshTerminal::Completed { .. }) && !detached {
        terminal = RuntimeRefreshTerminal::Failed {
            diagnostic: "runtime refresh completed without confirming process detachment".into(),
            recapture_required: true,
        };
        detached = false;
    }
    let cancelled = matches!(terminal, RuntimeRefreshTerminal::Cancelled { .. });
    if !observed.contains_key(&RuntimeRefreshItem::Stage(RuntimeRefreshStage::Detaching)) {
        sequence = sequence.saturating_add(1);
        emit(RuntimeRefreshEvent {
            refresh_id: refresh_id.clone(),
            sequence,
            item: RuntimeRefreshItem::Stage(RuntimeRefreshStage::Detaching),
            status: if cancelled {
                RuntimeRefreshStatus::Cancelling
            } else {
                RuntimeRefreshStatus::Running
            },
            progress: None,
            provisional_outcome: None,
            diagnostic: if cancelled {
                "cancellation acknowledged; discarding the provisional overlay and detaching".into()
            } else {
                "runtime work ended; confirming that the process/module attachment is closed".into()
            },
            elapsed: started.elapsed(),
        });
    }
    if cancelled {
        for (item, (status, progress)) in observed {
            if !matches!(
                item,
                RuntimeRefreshItem::Discovery(_) | RuntimeRefreshItem::Target(_)
            ) || !matches!(
                status,
                RuntimeRefreshStatus::Pending | RuntimeRefreshStatus::Running
            ) {
                continue;
            }
            sequence = sequence.saturating_add(1);
            emit(RuntimeRefreshEvent {
                refresh_id: refresh_id.clone(),
                sequence,
                item,
                status: RuntimeRefreshStatus::Cancelled,
                progress,
                provisional_outcome: None,
                diagnostic: "not scheduled after cooperative cancellation was acknowledged".into(),
                elapsed: started.elapsed(),
            });
        }
    }

    sequence = sequence.saturating_add(1);
    emit(RuntimeRefreshEvent {
        refresh_id: refresh_id.clone(),
        sequence,
        item: RuntimeRefreshItem::Stage(RuntimeRefreshStage::Detached),
        status: if detached {
            RuntimeRefreshStatus::Detached
        } else {
            RuntimeRefreshStatus::Failed
        },
        progress: None,
        provisional_outcome: None,
        diagnostic: if detached {
            "TslGame is detached; live memory access has ended".into()
        } else {
            "TslGame detachment was not confirmed".into()
        },
        elapsed: started.elapsed(),
    });

    Ok(RuntimeCatalogRefreshOutcome {
        refresh_id,
        terminal,
        detached,
        elapsed: started.elapsed(),
    })
}

fn validate_adapter_event(
    event: &RuntimeRefreshAdapterEvent,
    refresh_id: &RuntimeRefreshId,
    root_build: &BuildIdentity,
    root_capture_id: &CaptureId,
) -> anyhow::Result<()> {
    if event.diagnostic.trim().is_empty() {
        anyhow::bail!("semantic progress event has an empty diagnostic summary");
    }
    if let Some(progress) = event.progress {
        RuntimeRefreshProgress::new(progress.completed, progress.total)?;
    }
    if event.status == RuntimeRefreshStatus::Detached {
        anyhow::bail!("the deep refresh module, not its adapter, owns the detached terminal event");
    }
    let Some(outcome) = &event.provisional_outcome else {
        return Ok(());
    };
    let (build, capture_id, outcome_refresh_id, expected_item, expected_status) = match outcome {
        ProvisionalRuntimeOutcome::Discovery(record) => (
            &record.build,
            &record.capture_id,
            &record.runtime_refresh_id,
            RuntimeRefreshItem::Discovery(record.id),
            RuntimeRefreshStatus::from(record.outcome.status()),
        ),
        ProvisionalRuntimeOutcome::Target(record) => (
            &record.build,
            &record.capture_id,
            &record.runtime_refresh_id,
            RuntimeRefreshItem::Target(record.target),
            RuntimeRefreshStatus::from(record.outcome.status()),
        ),
    };
    if build != root_build || capture_id != root_capture_id {
        anyhow::bail!("provisional runtime outcome has stale build/capture identity");
    }
    if outcome_refresh_id.as_ref() != Some(refresh_id) {
        anyhow::bail!("provisional runtime outcome has a stale or mismatched refresh identity");
    }
    if event.item != expected_item {
        anyhow::bail!("provisional runtime outcome does not match its semantic event item");
    }
    if event.status != expected_status
        && !(event.status == RuntimeRefreshStatus::Blocked
            && expected_status == RuntimeRefreshStatus::Unsupported)
    {
        anyhow::bail!("provisional runtime outcome status does not match its typed outcome");
    }
    Ok(())
}

fn validate_completed_candidate(
    candidate: &SdkSnapshot,
    refresh_id: &RuntimeRefreshId,
    root_build: &BuildIdentity,
    root_capture_id: &CaptureId,
    detached: bool,
) -> anyhow::Result<()> {
    if !detached {
        anyhow::bail!("successful runtime catalog acceptance requires confirmed detachment");
    }
    if &candidate.provenance.build != root_build
        || &candidate.provenance.capture_id != root_capture_id
    {
        anyhow::bail!("completed runtime candidate changed the root SDK build/capture identity");
    }
    if candidate.runtime_refresh_id.as_ref() != Some(refresh_id) {
        anyhow::bail!("completed runtime candidate has a stale or mismatched refresh identity");
    }
    candidate
        .verify_eager_runtime_accounting()
        .context("verify complete all-target Runtime Catalog accounting")
}

#[derive(Debug)]
pub enum RuntimeCatalogRefreshMessage {
    Event(Box<RuntimeRefreshEvent>),
    Finished(RuntimeCatalogRefreshOutcome),
}

pub struct RuntimeCatalogRefreshRun {
    refresh_id: RuntimeRefreshId,
    cancellation: RuntimeRefreshCancellation,
    receiver: mpsc::Receiver<RuntimeCatalogRefreshMessage>,
}

impl RuntimeCatalogRefreshRun {
    pub fn refresh_id(&self) -> &RuntimeRefreshId {
        &self.refresh_id
    }

    pub fn request_cancellation(&self) {
        self.cancellation.request();
    }

    pub fn try_recv(&self) -> Result<RuntimeCatalogRefreshMessage, mpsc::TryRecvError> {
        self.receiver.try_recv()
    }

    #[cfg(test)]
    pub fn recv_timeout(
        &self,
        timeout: Duration,
    ) -> Result<RuntimeCatalogRefreshMessage, mpsc::RecvTimeoutError> {
        self.receiver.recv_timeout(timeout)
    }
}

pub struct LiveRuntimeCatalogRefreshAdapter<F> {
    refresh: F,
}

impl<F> LiveRuntimeCatalogRefreshAdapter<F> {
    pub fn new(refresh: F) -> Self {
        Self { refresh }
    }
}

impl<F> RuntimeCatalogRefreshAdapter for LiveRuntimeCatalogRefreshAdapter<F>
where
    F: FnMut(
            RuntimeCatalogRefreshRequest,
            &mut dyn FnMut(RuntimeRefreshAdapterEvent),
            &RuntimeRefreshCancellation,
        ) -> RuntimeRefreshAdapterOutcome
        + Send,
{
    fn refresh(
        &mut self,
        request: RuntimeCatalogRefreshRequest,
        emit: &mut dyn FnMut(RuntimeRefreshAdapterEvent),
        cancellation: &RuntimeRefreshCancellation,
    ) -> RuntimeRefreshAdapterOutcome {
        (self.refresh)(request, emit, cancellation)
    }
}

#[cfg(test)]
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum ScriptedRefreshStep {
    Event(RuntimeRefreshAdapterEvent),
    WaitForCancellation {
        item: RuntimeRefreshItem,
        diagnostic: String,
    },
}

#[cfg(test)]
#[derive(Debug, Clone)]
pub struct ScriptedRefreshAttempt {
    pub steps: Vec<ScriptedRefreshStep>,
    pub terminal: RuntimeRefreshTerminal,
    pub detached: bool,
}

#[cfg(test)]
#[derive(Debug, Default)]
pub struct ScriptedRuntimeCatalogRefreshAdapter {
    attempts: VecDeque<ScriptedRefreshAttempt>,
}

#[cfg(test)]
impl ScriptedRuntimeCatalogRefreshAdapter {
    pub fn new(attempts: impl IntoIterator<Item = ScriptedRefreshAttempt>) -> Self {
        Self {
            attempts: attempts.into_iter().collect(),
        }
    }
}

#[cfg(test)]
impl RuntimeCatalogRefreshAdapter for ScriptedRuntimeCatalogRefreshAdapter {
    fn refresh(
        &mut self,
        request: RuntimeCatalogRefreshRequest,
        emit: &mut dyn FnMut(RuntimeRefreshAdapterEvent),
        cancellation: &RuntimeRefreshCancellation,
    ) -> RuntimeRefreshAdapterOutcome {
        let Some(attempt) = self.attempts.pop_front() else {
            return RuntimeRefreshAdapterOutcome {
                terminal: RuntimeRefreshTerminal::Failed {
                    diagnostic: "scripted runtime refresh has no remaining attempt".into(),
                    recapture_required: false,
                },
                detached: true,
            };
        };
        for step in attempt.steps {
            if cancellation.is_requested() {
                return RuntimeRefreshAdapterOutcome {
                    terminal: RuntimeRefreshTerminal::Cancelled {
                        diagnostic: "scripted runtime refresh cancelled at a safe checkpoint"
                            .into(),
                    },
                    detached: true,
                };
            }
            match step {
                ScriptedRefreshStep::Event(mut event) => {
                    if let Some(outcome) = event.provisional_outcome.as_mut() {
                        match outcome {
                            ProvisionalRuntimeOutcome::Discovery(record) => {
                                if record.runtime_refresh_id.is_none() {
                                    record.runtime_refresh_id = Some(request.refresh_id.clone());
                                }
                            }
                            ProvisionalRuntimeOutcome::Target(record) => {
                                if record.runtime_refresh_id.is_none() {
                                    record.runtime_refresh_id = Some(request.refresh_id.clone());
                                }
                            }
                        }
                    }
                    emit(event);
                }
                ScriptedRefreshStep::WaitForCancellation { item, diagnostic } => {
                    emit(RuntimeRefreshAdapterEvent {
                        item,
                        status: RuntimeRefreshStatus::Running,
                        progress: None,
                        provisional_outcome: None,
                        diagnostic,
                    });
                    while !cancellation.is_requested() {
                        std::thread::yield_now();
                    }
                    return RuntimeRefreshAdapterOutcome {
                        terminal: RuntimeRefreshTerminal::Cancelled {
                            diagnostic:
                                "scripted runtime refresh cancelled at a bounded checkpoint".into(),
                        },
                        detached: true,
                    };
                }
            }
        }
        let terminal = match attempt.terminal {
            RuntimeRefreshTerminal::Completed {
                mut candidate,
                debug_candidates,
            } => {
                if candidate.runtime_refresh_id.is_none() {
                    candidate.bind_runtime_refresh_epoch(request.refresh_id);
                }
                RuntimeRefreshTerminal::Completed {
                    candidate,
                    debug_candidates,
                }
            }
            terminal => terminal,
        };
        RuntimeRefreshAdapterOutcome {
            terminal,
            detached: attempt.detached,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime_selection::RuntimeDiscoveryRequest;
    use crate::sdk_snapshot::{
        CandidateAccounting, CaptureId, DiscoveryDebugCandidate, DiscoveryOutcome,
        DiscoveryReference, RuntimeDiscoveryRecord, SdkProvenance,
    };

    fn baseline() -> SdkSnapshot {
        SdkSnapshot {
            provenance: SdkProvenance {
                build: BuildIdentity {
                    game_version: "refresh-fixture".into(),
                    module: crate::engine::ModuleIdentity {
                        timestamp: 1,
                        image_size: 0x10_000,
                    },
                },
                capture_id: CaptureId::new("capture-refresh-fixture").unwrap(),
            },
            ..SdkSnapshot::default()
        }
    }

    fn completed_candidate() -> SdkSnapshot {
        let mut candidate = baseline();
        candidate.runtime_request = RuntimeDiscoveryRequest::all_supported();
        candidate.runtime_target_outcomes = crate::live_capture::build_target_outcomes(&candidate);
        candidate
    }

    fn missing_gworld_record(baseline: &SdkSnapshot) -> RuntimeDiscoveryRecord {
        RuntimeDiscoveryRecord {
            id: RuntimeOffsetId::GWorld,
            outcome: DiscoveryOutcome::Missing {
                diagnostic: "no catalog-authorized GWorld candidate survived".into(),
            },
            build: baseline.provenance.build.clone(),
            capture_id: baseline.provenance.capture_id.clone(),
            runtime_refresh_id: None,
            accounting: CandidateAccounting {
                examined: 1,
                viable: 0,
                accepted: 0,
            },
            anchors: Vec::new(),
            validations: Vec::new(),
            dependencies: Vec::new(),
            path: None,
        }
    }

    #[test]
    fn refresh_events_are_stamped_monotonically_and_success_is_detached() {
        let baseline = baseline();
        let scripted = ScriptedRuntimeCatalogRefreshAdapter::new([ScriptedRefreshAttempt {
            steps: vec![
                ScriptedRefreshStep::Event(RuntimeRefreshAdapterEvent::stage(
                    RuntimeRefreshStage::Reattaching,
                    RuntimeRefreshStatus::Running,
                    "reattaching to the captured PID",
                )),
                ScriptedRefreshStep::Event(RuntimeRefreshAdapterEvent::stage(
                    RuntimeRefreshStage::ValidatingSdkProvenance,
                    RuntimeRefreshStatus::Running,
                    "validating the SDK baseline",
                )),
            ],
            terminal: RuntimeRefreshTerminal::Completed {
                candidate: Box::new(completed_candidate()),
                debug_candidates: Vec::new(),
            },
            detached: true,
        }]);
        let capability = RuntimeRefreshCapability::new(&baseline, scripted).unwrap();
        let cancellation = RuntimeRefreshCancellation::default();
        let mut events = Vec::new();

        let outcome = RuntimeCatalogRefresh::run(baseline, &capability, &cancellation, |event| {
            events.push(event)
        })
        .unwrap();

        assert!(outcome.detached);
        assert_eq!(
            events
                .iter()
                .map(|event| event.sequence)
                .collect::<Vec<_>>(),
            vec![1, 2, 3, 4]
        );
        assert!(events.iter().any(|event| {
            event.item == RuntimeRefreshItem::Stage(RuntimeRefreshStage::Detaching)
                && event.status == RuntimeRefreshStatus::Running
        }));
        assert!(
            events
                .iter()
                .all(|event| event.refresh_id == outcome.refresh_id)
        );
        assert_eq!(
            events.last().map(|event| (event.item, event.status)),
            Some((
                RuntimeRefreshItem::Stage(RuntimeRefreshStage::Detached),
                RuntimeRefreshStatus::Detached
            ))
        );
        let RuntimeRefreshTerminal::Completed { candidate, .. } = outcome.terminal else {
            panic!("expected completed refresh")
        };
        assert_eq!(
            candidate.runtime_refresh_id.as_ref(),
            Some(&outcome.refresh_id)
        );
    }

    #[test]
    fn cancellation_discards_a_completed_provisional_candidate() {
        let baseline = baseline();
        let scripted = ScriptedRuntimeCatalogRefreshAdapter::new([ScriptedRefreshAttempt {
            steps: Vec::new(),
            terminal: RuntimeRefreshTerminal::Completed {
                candidate: Box::new(completed_candidate()),
                debug_candidates: Vec::new(),
            },
            detached: true,
        }]);
        let capability = RuntimeRefreshCapability::new(&baseline, scripted).unwrap();
        let cancellation = RuntimeRefreshCancellation::default();
        cancellation.request();

        let outcome =
            RuntimeCatalogRefresh::run(baseline, &capability, &cancellation, |_| {}).unwrap();

        assert!(matches!(
            outcome.terminal,
            RuntimeRefreshTerminal::Cancelled { .. }
        ));
        assert!(outcome.detached);
    }

    #[test]
    fn debug_candidates_cross_the_seam_only_for_an_explicit_debug_capability() {
        for debug_discovery in [false, true] {
            let baseline = baseline();
            let debug_candidate = DiscoveryDebugCandidate {
                discovery: DiscoveryReference::Runtime(RuntimeOffsetId::GWorld),
                candidate_index: 0,
                storage_rva: Some(0x1234),
                steps: Vec::new(),
                accepted: true,
                rejection_predicates: Vec::new(),
            };
            let scripted = ScriptedRuntimeCatalogRefreshAdapter::new([ScriptedRefreshAttempt {
                steps: Vec::new(),
                terminal: RuntimeRefreshTerminal::Completed {
                    candidate: Box::new(completed_candidate()),
                    debug_candidates: vec![debug_candidate],
                },
                detached: true,
            }]);
            let capability =
                RuntimeRefreshCapability::new_with_debug(&baseline, scripted, debug_discovery)
                    .unwrap();
            assert_eq!(capability.debug_discovery_enabled(), debug_discovery);
            let outcome = RuntimeCatalogRefresh::run(
                baseline,
                &capability,
                &RuntimeRefreshCancellation::default(),
                |_| {},
            )
            .unwrap();
            let RuntimeRefreshTerminal::Completed {
                debug_candidates, ..
            } = outcome.terminal
            else {
                panic!("debug filtering must preserve a completed terminal outcome")
            };
            assert_eq!(debug_candidates.len(), usize::from(debug_discovery));
        }
    }

    #[test]
    fn a_provisional_outcome_from_another_refresh_epoch_is_rejected() {
        let baseline = baseline();
        let mut record = missing_gworld_record(&baseline);
        record.runtime_refresh_id = Some(RuntimeRefreshId::new("stale-refresh-event").unwrap());
        let scripted = ScriptedRuntimeCatalogRefreshAdapter::new([ScriptedRefreshAttempt {
            steps: vec![ScriptedRefreshStep::Event(RuntimeRefreshAdapterEvent {
                item: RuntimeRefreshItem::Discovery(RuntimeOffsetId::GWorld),
                status: RuntimeRefreshStatus::Missing,
                progress: Some(RuntimeRefreshProgress::new(1, 1).unwrap()),
                provisional_outcome: Some(ProvisionalRuntimeOutcome::Discovery(record)),
                diagnostic: "typed GWorld omission".into(),
            })],
            terminal: RuntimeRefreshTerminal::Completed {
                candidate: Box::new(completed_candidate()),
                debug_candidates: Vec::new(),
            },
            detached: true,
        }]);
        let capability = RuntimeRefreshCapability::new(&baseline, scripted).unwrap();
        let outcome = RuntimeCatalogRefresh::run(
            baseline,
            &capability,
            &RuntimeRefreshCancellation::default(),
            |_| {},
        )
        .unwrap();
        let RuntimeRefreshTerminal::Failed { diagnostic, .. } = outcome.terminal else {
            panic!("cross-epoch provisional evidence must fail the refresh")
        };
        assert!(
            diagnostic.contains("mismatched refresh identity"),
            "{diagnostic}"
        );
        assert!(outcome.detached);
    }

    #[test]
    fn asynchronous_cancellation_marks_pending_work_cancelled_and_reserves_one_attempt() {
        let baseline = baseline();
        let pending_discovery = RuntimeRefreshAdapterEvent {
            item: RuntimeRefreshItem::Discovery(RuntimeOffsetId::GWorld),
            status: RuntimeRefreshStatus::Pending,
            progress: Some(RuntimeRefreshProgress::new(0, 2).unwrap()),
            provisional_outcome: None,
            diagnostic: "GWorld is pending".into(),
        };
        let pending_target = RuntimeRefreshAdapterEvent {
            item: RuntimeRefreshItem::Target(RuntimeDiscoveryTargetId::ActorList),
            status: RuntimeRefreshStatus::Pending,
            progress: Some(RuntimeRefreshProgress::new(0, 2).unwrap()),
            provisional_outcome: None,
            diagnostic: "Actor List is pending".into(),
        };
        let scripted = ScriptedRuntimeCatalogRefreshAdapter::new([ScriptedRefreshAttempt {
            steps: vec![
                ScriptedRefreshStep::Event(pending_discovery),
                ScriptedRefreshStep::Event(pending_target),
                ScriptedRefreshStep::WaitForCancellation {
                    item: RuntimeRefreshItem::Discovery(RuntimeOffsetId::GWorld),
                    diagnostic: "bounded GWorld work".into(),
                },
            ],
            terminal: RuntimeRefreshTerminal::Failed {
                diagnostic: "unreachable scripted terminal".into(),
                recapture_required: false,
            },
            detached: true,
        }]);
        let capability = RuntimeRefreshCapability::new(&baseline, scripted).unwrap();
        let run = RuntimeCatalogRefresh::start(baseline.clone(), capability.clone()).unwrap();
        assert!(capability.is_active());
        let concurrent = RuntimeCatalogRefresh::start(baseline, capability.clone());
        assert!(matches!(
            concurrent,
            Err(error) if error.to_string().contains("already active")
        ));
        let mut events = Vec::new();
        while !events.iter().any(|event: &RuntimeRefreshEvent| {
            event.item == RuntimeRefreshItem::Target(RuntimeDiscoveryTargetId::ActorList)
                && event.status == RuntimeRefreshStatus::Pending
        }) {
            match run.recv_timeout(Duration::from_secs(1)).unwrap() {
                RuntimeCatalogRefreshMessage::Event(event) => events.push(*event),
                RuntimeCatalogRefreshMessage::Finished(_) => {
                    panic!("scripted refresh finished before its cancellation checkpoint")
                }
            }
        }
        run.request_cancellation();
        let outcome = loop {
            match run.recv_timeout(Duration::from_secs(1)).unwrap() {
                RuntimeCatalogRefreshMessage::Event(event) => events.push(*event),
                RuntimeCatalogRefreshMessage::Finished(outcome) => break outcome,
            }
        };
        assert!(outcome.detached);
        assert!(matches!(
            outcome.terminal,
            RuntimeRefreshTerminal::Cancelled { .. }
        ));
        assert!(events.iter().any(|event| {
            event.item == RuntimeRefreshItem::Stage(RuntimeRefreshStage::Detaching)
                && event.status == RuntimeRefreshStatus::Cancelling
        }));
        assert!(events.iter().any(|event| {
            event.item == RuntimeRefreshItem::Target(RuntimeDiscoveryTargetId::ActorList)
                && event.status == RuntimeRefreshStatus::Cancelled
        }));
        assert_eq!(
            events.last().map(|event| (event.item, event.status)),
            Some((
                RuntimeRefreshItem::Stage(RuntimeRefreshStage::Detached),
                RuntimeRefreshStatus::Detached,
            ))
        );
        for _ in 0..10_000 {
            if !capability.is_active() {
                return;
            }
            std::thread::yield_now();
        }
        panic!("refresh capability remained active after terminal delivery");
    }

    #[test]
    fn cancellation_detaches_at_attachment_gworld_target_sampling_and_final_validation_checkpoints()
    {
        for checkpoint in [
            RuntimeRefreshItem::Stage(RuntimeRefreshStage::Reattaching),
            RuntimeRefreshItem::Stage(RuntimeRefreshStage::ValidatingObjectSnapshot),
            RuntimeRefreshItem::Discovery(RuntimeOffsetId::GWorld),
            RuntimeRefreshItem::Target(RuntimeDiscoveryTargetId::ActorList),
            RuntimeRefreshItem::Discovery(RuntimeOffsetId::ComponentToWorld),
            RuntimeRefreshItem::Stage(RuntimeRefreshStage::ValidatingCatalog),
        ] {
            let baseline = baseline();
            let scripted = ScriptedRuntimeCatalogRefreshAdapter::new([ScriptedRefreshAttempt {
                steps: vec![ScriptedRefreshStep::WaitForCancellation {
                    item: checkpoint,
                    diagnostic: format!("waiting at {checkpoint:?}"),
                }],
                terminal: RuntimeRefreshTerminal::Failed {
                    diagnostic: "unreachable scripted terminal".into(),
                    recapture_required: false,
                },
                detached: true,
            }]);
            let capability = RuntimeRefreshCapability::new(&baseline, scripted).unwrap();
            let run = RuntimeCatalogRefresh::start(baseline, capability).unwrap();
            let first = run.recv_timeout(Duration::from_secs(1)).unwrap();
            assert!(matches!(
                first,
                RuntimeCatalogRefreshMessage::Event(event)
                    if event.item == checkpoint
                        && event.status == RuntimeRefreshStatus::Running
            ));
            run.request_cancellation();
            let mut events = Vec::new();
            let outcome = loop {
                match run.recv_timeout(Duration::from_secs(1)).unwrap() {
                    RuntimeCatalogRefreshMessage::Event(event) => events.push(*event),
                    RuntimeCatalogRefreshMessage::Finished(outcome) => break outcome,
                }
            };
            assert!(outcome.detached, "checkpoint {checkpoint:?}");
            assert!(
                matches!(outcome.terminal, RuntimeRefreshTerminal::Cancelled { .. }),
                "checkpoint {checkpoint:?}"
            );
            assert!(events.iter().any(|event| {
                event.item == RuntimeRefreshItem::Stage(RuntimeRefreshStage::Detached)
                    && event.status == RuntimeRefreshStatus::Detached
            }));
        }
    }

    #[test]
    fn a_detached_cancellation_can_retry_with_a_new_refresh_identity() {
        let baseline = baseline();
        let scripted = ScriptedRuntimeCatalogRefreshAdapter::new([
            ScriptedRefreshAttempt {
                steps: vec![ScriptedRefreshStep::WaitForCancellation {
                    item: RuntimeRefreshItem::Discovery(RuntimeOffsetId::GWorld),
                    diagnostic: "bounded first-attempt GWorld work".into(),
                }],
                terminal: RuntimeRefreshTerminal::Failed {
                    diagnostic: "unreachable scripted terminal".into(),
                    recapture_required: false,
                },
                detached: true,
            },
            ScriptedRefreshAttempt {
                steps: Vec::new(),
                terminal: RuntimeRefreshTerminal::Completed {
                    candidate: Box::new(completed_candidate()),
                    debug_candidates: Vec::new(),
                },
                detached: true,
            },
        ]);
        let capability = RuntimeRefreshCapability::new(&baseline, scripted).unwrap();
        let first = RuntimeCatalogRefresh::start(baseline.clone(), capability.clone()).unwrap();
        let first_id = first.refresh_id().clone();
        assert!(matches!(
            first.recv_timeout(Duration::from_secs(1)).unwrap(),
            RuntimeCatalogRefreshMessage::Event(event)
                if event.status == RuntimeRefreshStatus::Running
        ));
        first.request_cancellation();
        loop {
            if matches!(
                first.recv_timeout(Duration::from_secs(1)).unwrap(),
                RuntimeCatalogRefreshMessage::Finished(_)
            ) {
                break;
            }
        }
        for _ in 0..10_000 {
            if !capability.is_active() {
                break;
            }
            std::thread::yield_now();
        }
        assert!(!capability.is_active());

        let second = RuntimeCatalogRefresh::run(
            baseline,
            &capability,
            &RuntimeRefreshCancellation::default(),
            |_| {},
        )
        .unwrap();
        assert_ne!(first_id, second.refresh_id);
        assert!(second.detached);
        assert!(matches!(
            second.terminal,
            RuntimeRefreshTerminal::Completed { .. }
        ));
    }
}
