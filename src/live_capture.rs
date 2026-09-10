//! The two deep production capture operations.
//!
//! Adapters attach to a process, capture its PE sections, parse/validate the
//! catalog, and write detached artifacts. [`LiveCapture`] owns ordered
//! bootstrap, exactly one complete registry walk each, and declarations.
//! [`LiveRuntimeCapture`] consumes the verified durable SDK checkpoint and a
//! private same-session handoff. Headless runs use it eagerly on the initial
//! attachment; interactive runs invoke it behind the opaque Runtime Catalog
//! Refresh capability after a validated PID-pinned reattachment. Neither form
//! repeats the registry walks or exposes live memory to publication callers.

use crate::capture_profile::CaptureRequest;
use crate::memory::{MemoryReader, MemoryTuning};
use crate::runtime_selection::{
    RuntimeDiscoveryTargetId, RuntimeTargetBlocker, RuntimeTargetOutcomeRecord,
};
use crate::sdk_runtime::{
    TraversalSummary, complete_gnames_stage, complete_gobjects_stage,
    complete_reflection_layout_stage,
};
use crate::sdk_snapshot::{
    BootstrapDiscoveryId, CandidateAccounting, CaptureResult, DiscoveryDebugCandidate,
    DiscoveryDebugPointerStep, DiscoveryDependency, DiscoveryOutcome, DiscoveryReference,
    RuntimeDiscoveryRecord, RuntimeDiscoveryValue, RuntimeOffsetId, RuntimePathAlternative,
    RuntimePathEdge, RuntimePathLocation, RuntimePathRecipe, RuntimePathRole, RuntimePointerRecipe,
    RuntimeTargetRecipe, RuntimeTransitionKind, SemanticAnchor, ValidationEvidence,
    ValidationPredicate,
};
use anyhow::Context;

#[derive(Debug)]
pub struct LiveCaptureResult {
    pub capture: CaptureResult,
    pub loot_item_evidence: crate::loot_item_evidence::LootItemEvidenceArtifact,
    pub summary: TraversalSummary,
    pub runtime_handoff: RuntimeHandoff,
}

/// Current-session state retained across the durable SDK checkpoint inside one
/// semantic attachment. It is never serialized into the authoritative SDK
/// index: absolute object addresses never cross into detached selection.
pub struct RuntimeHandoff {
    provenance: crate::sdk_snapshot::SdkProvenance,
    decrypt_recipe: crate::bootstrap_discovery::DiscoveredDecrypt,
    decrypt: crate::decrypt::XeDecrypt,
    objects: crate::objects::ObjectSnapshot,
    layout: crate::engine::Ue4Layout,
    request: CaptureRequest,
    debug_candidates: Vec<DiscoveryDebugCandidate>,
}

impl std::fmt::Debug for RuntimeHandoff {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RuntimeHandoff")
            .field("provenance", &self.provenance)
            .field("decrypt_recipe", &self.decrypt_recipe)
            .field("retained_object_count", &self.objects.objects.len())
            .field("layout", &self.layout)
            .field("request", &self.request)
            .field("debug_candidate_count", &self.debug_candidates.len())
            .finish_non_exhaustive()
    }
}

/// Carries typed runtime outcomes across an unsuccessful profile gate so the
/// CLI can preserve their candidate accounting in the failure bundle without
/// publishing them as an authoritative SDK index.
#[derive(Debug)]
pub struct RuntimeCaptureFailure {
    snapshot: crate::sdk_snapshot::SdkSnapshot,
    source: anyhow::Error,
}

#[derive(Debug)]
pub struct RuntimePublicationCapture {
    pub snapshot: crate::sdk_snapshot::SdkSnapshot,
    pub debug_candidates: Vec<crate::sdk_snapshot::DiscoveryDebugCandidate>,
}

impl RuntimeCaptureFailure {
    pub(crate) fn new(snapshot: crate::sdk_snapshot::SdkSnapshot, source: anyhow::Error) -> Self {
        Self { snapshot, source }
    }

    pub fn snapshot(&self) -> &crate::sdk_snapshot::SdkSnapshot {
        &self.snapshot
    }
}

impl std::fmt::Display for RuntimeCaptureFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{:#}", self.source)
    }
}

impl std::error::Error for RuntimeCaptureFailure {}

/// A non-stage-oriented capture request.  The type intentionally does not
/// expose bootstrap or registry typestates to the CLI; those values are owned
/// and consumed only inside [`LiveCapture::capture`].
pub struct LiveCapture<'a, M>
where
    M: MemoryReader,
{
    memory: &'a M,
    module_base: u64,
    module: &'a crate::bootstrap::CapturedModule,
    catalog: &'a crate::pattern_catalog::ValidatedPatternCatalog,
    request: CaptureRequest,
    game_version: String,
    tuning: MemoryTuning,
    safety: crate::capture_profile::CaptureSafetyPolicy,
}

impl<'a, M> LiveCapture<'a, M>
where
    M: MemoryReader,
{
    pub fn new(
        memory: &'a M,
        module_base: u64,
        module: &'a crate::bootstrap::CapturedModule,
        catalog: &'a crate::pattern_catalog::ValidatedPatternCatalog,
        request: CaptureRequest,
        game_version: String,
        tuning: MemoryTuning,
    ) -> Self {
        Self {
            memory,
            module_base,
            module,
            catalog,
            request,
            game_version,
            tuning,
            safety: crate::capture_profile::CaptureSafetyPolicy::current(),
        }
    }

    pub fn capture(self) -> anyhow::Result<LiveCaptureResult> {
        self.tuning.validate()?;
        self.request.runtime_sampling.validate()?;
        // This check and the decoded catalog operate only on detached module
        // bytes.  A malformed/incomplete catalog therefore causes zero live
        // discovery reads and no possible artifact promotion.
        self.catalog.require_capture_coverage()?;
        let decoded_catalog = self
            .catalog
            .decode_all(self.module)
            .context("decode every validated Pattern Catalog alternative before live capture")?;

        let mut pre_gnames =
            crate::bootstrap_discovery::discover_pre_gnames_bootstrap_from_catalog(
                self.memory,
                self.module_base,
                self.module,
                &decoded_catalog,
                self.game_version.clone(),
            )?;
        let decrypt = pre_gnames.take_runtime_decrypt()?;
        let completed_gnames = complete_gnames_stage(
            self.memory,
            &decrypt,
            self.module_base,
            pre_gnames,
            self.tuning,
            self.safety,
        )?;
        let keyed_arguments = crate::bootstrap_discovery::keyed_xe_arguments_for_discovery(
            self.memory,
            self.module_base,
            self.module,
            &completed_gnames.decrypt_recipe,
        )?;
        let tuple = crate::bootstrap_discovery::discover_uobject_tuple_after_gnames_from_catalog(
            self.memory,
            self.module_base,
            self.module,
            &decrypt,
            &keyed_arguments,
            &completed_gnames.names,
            &decoded_catalog,
        )?;
        let completed_gobjects = complete_gobjects_stage(
            self.memory,
            &decrypt,
            self.module_base,
            completed_gnames,
            tuple,
            self.tuning,
            self.safety,
        )?;
        let completed = complete_reflection_layout_stage(
            self.memory,
            self.module_base,
            self.module,
            &decoded_catalog,
            completed_gobjects,
        )?;
        self.capture_retained(completed, decrypt)
    }

    fn capture_retained(
        &self,
        completed: crate::sdk_runtime::CompletedReflectionStage,
        decrypt: crate::decrypt::XeDecrypt,
    ) -> anyhow::Result<LiveCaptureResult> {
        tracing::debug!(
            decrypt_storage_rva = format!("0x{:08X}", completed.decrypt_recipe.routine_storage_rva),
            gnames_storage_rva = format!("0x{:08X}", completed.gnames_recipe.storage_rva),
            gobjects_storage_rva = format!("0x{:08X}", completed.gobjects_recipe.array_storage_rva),
            "Advancing retained registry snapshots through declaration and runtime capture"
        );
        let mut capture = crate::sdk_dump::SdkGenerator::new(
            self.memory,
            &decrypt,
            &completed.names,
            &completed.objects,
            &completed.layout,
        )
        .with_property_offset_program(completed.property_offset_program.as_ref())
        .capture(completed.provenance.clone())
        .context("capture exact reflection declarations from retained snapshots")?;
        capture.snapshot.bootstrap_discoveries = completed.bootstrap_records;
        let mut summary = completed.summary;
        summary.reflection_omissions = capture.diagnostics.len();
        capture
            .snapshot
            .verify()
            .context("verify bootstrap and declarations at the durable pre-runtime checkpoint")?;
        let debug_candidates = bootstrap_debug_candidates(
            self.memory,
            self.module_base,
            &decrypt,
            &completed.decrypt_recipe,
            &completed.gnames_recipe,
            &completed.gobjects_recipe,
            &completed.names,
        );
        // 2609.1.1.65 tolerates an empty loot bundle: DataTable projection is
        // not yet available in the semantic capture (property layout moved to
        // FField). Emit an empty artifact rather than fail-closing the run.
        let loot_item_evidence = crate::loot_item_evidence::capture_for_publication(
            self.memory,
            &completed.names,
            &completed.objects,
            &completed.layout,
            &capture.snapshot,
        )
        .unwrap_or_else(|error| {
            tracing::warn!(
                error = format!("{error:#}"),
                "loot-item evidence capture skipped in semantic path; falling back to empty bundle"
            );
            crate::loot_item_evidence::LootItemEvidenceArtifact {
                schema_version: crate::loot_item_evidence::LOOT_ITEM_EVIDENCE_SCHEMA_VERSION,
                artifact: "loot_item_evidence".into(),
                build: capture.snapshot.provenance.build.clone(),
                native_layout: crate::loot_item_evidence::LootNativeLayoutEvidence {
                    data_table_row_struct_offset: 0,
                    data_table_row_map_offset: 0,
                    tmap_size: 0,
                    sparse_array_data_offset: 0,
                    sparse_array_inline_allocation_offset: 0,
                    sparse_array_secondary_allocation_offset: 0,
                    sparse_array_allocation_bits_offset: 0,
                    sparse_array_allocation_capacity_offset: 0,
                    sparse_array_first_free_index_offset: 0,
                    sparse_array_num_free_indices_offset: 0,
                    row_map_entry_stride: 0,
                    row_map_entry_name_offset: 0,
                    row_map_entry_value_offset: 0,
                    item_name_offset: 0,
                    item_detailed_name_offset: 0,
                    item_id_offset: 0,
                    item_class_offset: 0,
                    equipment_level_offset: 0,
                },
                rows: Vec::new(),
            }
        });
        let runtime_handoff = RuntimeHandoff {
            provenance: completed.provenance,
            decrypt_recipe: completed.decrypt_recipe,
            decrypt,
            objects: completed.objects,
            layout: completed.layout,
            request: self.request.clone(),
            debug_candidates,
        };
        Ok(LiveCaptureResult {
            capture,
            loot_item_evidence,
            summary,
            runtime_handoff,
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn bootstrap_debug_candidates(
    memory: &impl MemoryReader,
    module_base: u64,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    decrypt_recipe: &crate::bootstrap_discovery::DiscoveredDecrypt,
    gnames_recipe: &crate::bootstrap_discovery::DiscoveredGNames,
    gobjects_recipe: &crate::bootstrap_discovery::DiscoveredGObjects,
    names: &crate::names::GNames,
) -> Vec<DiscoveryDebugCandidate> {
    let mut candidates = Vec::new();
    let routine_aliases = if decrypt_recipe.routine_storage_aliases.is_empty() {
        vec![decrypt_recipe.routine_storage_rva]
    } else {
        decrypt_recipe.routine_storage_aliases.clone()
    };
    for (index, storage_rva) in routine_aliases.into_iter().enumerate() {
        let read = memory.read_u64(module_base + u64::from(storage_rva));
        let (steps, accepted, rejection_predicates) = match read {
            Ok(raw) => (
                vec![DiscoveryDebugPointerStep {
                    label: "XeDecrypt callable routine storage".into(),
                    member_offset: None,
                    raw_values: vec![raw],
                    raw_decoded_values: vec![raw],
                    xe_decoded_values: vec![decrypt.decrypt_ptr(raw)],
                    selected_recipe: Some(RuntimePointerRecipe::Raw),
                    selected_values: vec![raw],
                }],
                storage_rva == decrypt_recipe.routine_storage_rva,
                if storage_rva == decrypt_recipe.routine_storage_rva {
                    Vec::new()
                } else {
                    vec![
                        "equivalent storage alias normalized into the selected callable routine family"
                            .into(),
                    ]
                },
            ),
            Err(error) => (
                Vec::new(),
                false,
                vec![format!(
                    "debug-only reread of XeDecrypt storage failed: {error:#}"
                )],
            ),
        };
        candidates.push(DiscoveryDebugCandidate {
            discovery: DiscoveryReference::Bootstrap(BootstrapDiscoveryId::Decrypt),
            candidate_index: index.try_into().unwrap_or(u32::MAX),
            storage_rva: Some(storage_rva),
            steps,
            accepted,
            rejection_predicates,
        });
    }

    let initialization = names.initialization_evidence();
    let mut gnames_steps = initialization
        .root_transformations
        .iter()
        .map(|step| DiscoveryDebugPointerStep {
            label: step.label.clone(),
            member_offset: None,
            raw_values: vec![step.input],
            raw_decoded_values: vec![step.input],
            xe_decoded_values: vec![step.decoded],
            selected_recipe: Some(RuntimePointerRecipe::CurrentInvocationXe),
            selected_values: vec![step.dereferenced.unwrap_or(step.decoded)],
        })
        .collect::<Vec<_>>();
    gnames_steps.push(DiscoveryDebugPointerStep {
        label: "GNames root::chunks".into(),
        member_offset: u32::try_from(initialization.chunks_field_offset).ok(),
        raw_values: vec![initialization.encrypted_chunks_pointer],
        raw_decoded_values: vec![initialization.encrypted_chunks_pointer],
        xe_decoded_values: vec![initialization.chunks_pointer],
        selected_recipe: Some(RuntimePointerRecipe::CurrentInvocationXe),
        selected_values: vec![initialization.chunks_pointer],
    });
    candidates.push(DiscoveryDebugCandidate {
        discovery: DiscoveryReference::Bootstrap(BootstrapDiscoveryId::GNames),
        candidate_index: 0,
        storage_rva: Some(gnames_recipe.storage_rva),
        steps: gnames_steps,
        accepted: true,
        rejection_predicates: Vec::new(),
    });

    let count_rva = i64::from(gobjects_recipe.array_storage_rva)
        .checked_add(i64::from(gobjects_recipe.count_delta))
        .and_then(|value| u32::try_from(value).ok());
    let raw_array =
        memory.read_u64(module_base.saturating_add(u64::from(gobjects_recipe.array_storage_rva)));
    let raw_count = count_rva.and_then(|rva| {
        memory
            .read_u32(module_base.saturating_add(u64::from(rva)))
            .ok()
    });
    let (steps, accepted, rejection_predicates) = match (raw_array, raw_count) {
        (Ok(raw_array), Some(raw_count)) => {
            let decoded_array = gobjects_recipe.array_pointer.decode(decrypt, raw_array);
            let selected_recipe = match gobjects_recipe.array_pointer {
                crate::engine::PointerDecoding::Raw => RuntimePointerRecipe::Raw,
                crate::engine::PointerDecoding::Xe { .. } => {
                    RuntimePointerRecipe::CurrentInvocationXe
                }
            };
            let xe_decoded_values = matches!(
                gobjects_recipe.array_pointer,
                crate::engine::PointerDecoding::Xe { .. }
            )
            .then_some(decoded_array)
            .into_iter()
            .collect();
            (
                vec![
                    DiscoveryDebugPointerStep {
                        label: "GObjects registry array storage".into(),
                        member_offset: None,
                        raw_values: vec![raw_array],
                        raw_decoded_values: vec![raw_array],
                        xe_decoded_values,
                        selected_recipe: Some(selected_recipe),
                        selected_values: vec![decoded_array],
                    },
                    DiscoveryDebugPointerStep {
                        label: "GObjects registry count storage".into(),
                        member_offset: None,
                        raw_values: vec![u64::from(raw_count)],
                        raw_decoded_values: vec![u64::from(raw_count)],
                        xe_decoded_values: Vec::new(),
                        selected_recipe: Some(RuntimePointerRecipe::Raw),
                        selected_values: vec![u64::from(raw_count)],
                    },
                ],
                true,
                Vec::new(),
            )
        }
        (array, count) => (
            Vec::new(),
            false,
            vec![format!(
                "debug-only reread of GObjects storage failed (array={}, count={})",
                array.as_ref().map(|_| "readable").unwrap_or("unreadable"),
                count.map_or("unreadable", |_| "readable")
            )],
        ),
    };
    candidates.push(DiscoveryDebugCandidate {
        discovery: DiscoveryReference::Bootstrap(BootstrapDiscoveryId::GObjects),
        candidate_index: 0,
        storage_rva: Some(gobjects_recipe.array_storage_rva),
        steps,
        accepted,
        rejection_predicates,
    });
    candidates
}

/// The runtime discovery phase. Its interface accepts only a verified durable SDK
/// checkpoint and the private same-session handoff produced by [`LiveCapture`].
/// The implementation owns every runtime detector and never reopens either
/// registry walk or reinitializes XeDecrypt.
pub struct LiveRuntimeCapture<'a, M>
where
    M: MemoryReader,
{
    memory: &'a M,
    module_base: u64,
    module: &'a crate::bootstrap::CapturedModule,
    catalog: &'a crate::pattern_catalog::ValidatedPatternCatalog,
    snapshot: crate::sdk_snapshot::SdkSnapshot,
    handoff: &'a RuntimeHandoff,
    refresh_id: crate::sdk_snapshot::RuntimeRefreshId,
}

impl<'a, M> LiveRuntimeCapture<'a, M>
where
    M: MemoryReader,
{
    pub fn new(
        memory: &'a M,
        module_base: u64,
        module: &'a crate::bootstrap::CapturedModule,
        catalog: &'a crate::pattern_catalog::ValidatedPatternCatalog,
        snapshot: crate::sdk_snapshot::SdkSnapshot,
        handoff: &'a RuntimeHandoff,
    ) -> Self {
        Self::new_with_refresh_id(
            memory,
            module_base,
            module,
            catalog,
            snapshot,
            handoff,
            crate::sdk_snapshot::RuntimeRefreshId::for_current_attempt(),
        )
    }

    pub fn new_with_refresh_id(
        memory: &'a M,
        module_base: u64,
        module: &'a crate::bootstrap::CapturedModule,
        catalog: &'a crate::pattern_catalog::ValidatedPatternCatalog,
        snapshot: crate::sdk_snapshot::SdkSnapshot,
        handoff: &'a RuntimeHandoff,
        refresh_id: crate::sdk_snapshot::RuntimeRefreshId,
    ) -> Self {
        Self {
            memory,
            module_base,
            module,
            catalog,
            snapshot,
            handoff,
            refresh_id,
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn capture(self) -> anyhow::Result<crate::sdk_snapshot::SdkSnapshot> {
        self.capture_with_core_failure_policy(false)
            .map(|capture| capture.snapshot)
    }

    /// Production fixed-catalog runs must retain a Discovery Report even when
    /// GWorld is unresolved. In that mode the runtime phase returns a verified
    /// snapshot with typed blocked enrichment records; catalog generation then
    /// writes diagnostics and refuses the authoritative pair.
    pub fn capture_for_publication(self) -> anyhow::Result<RuntimePublicationCapture> {
        self.capture_with_core_failure_policy(true)
    }

    pub fn capture_for_refresh(
        self,
        emit: &mut dyn FnMut(crate::runtime_catalog_refresh::RuntimeRefreshAdapterEvent),
        cancellation: &crate::runtime_catalog_refresh::RuntimeRefreshCancellation,
    ) -> anyhow::Result<RuntimePublicationCapture> {
        let request = self.handoff.request.clone();
        let progress = RuntimeCaptureProgress::new(&request, emit, cancellation);
        self.capture_with_core_failure_policy_observed(true, Some(progress))
    }

    fn capture_with_core_failure_policy(
        self,
        retain_incomplete_core: bool,
    ) -> anyhow::Result<RuntimePublicationCapture> {
        self.capture_with_core_failure_policy_observed(retain_incomplete_core, None)
    }

    fn capture_with_core_failure_policy_observed(
        mut self,
        retain_incomplete_core: bool,
        mut progress: Option<RuntimeCaptureProgress<'_>>,
    ) -> anyhow::Result<RuntimePublicationCapture> {
        let mut debug_candidates = self.handoff.debug_candidates.clone();
        self.handoff.request.runtime_sampling.validate()?;
        self.snapshot
            .verify()
            .context("verify reloaded SDK JSON before current-session runtime discovery")?;
        self.handoff.request.runtime_discovery.validate()?;
        self.snapshot.runtime_request = self.handoff.request.runtime_discovery.clone();
        self.snapshot.runtime_discoveries.clear();
        self.snapshot.runtime_target_outcomes.clear();
        self.snapshot.runtime_refresh_id = Some(self.refresh_id.clone());
        if let Some(progress) = progress.as_mut() {
            progress.inventory();
            progress.running_stage(
                crate::runtime_catalog_refresh::RuntimeRefreshStage::ValidatingSdkProvenance,
                "validating root capture identity and SDK provenance",
            )?;
        }
        if self.snapshot.provenance != self.handoff.provenance {
            anyhow::bail!("runtime capture received an SDK index from a different root capture");
        }
        if self.module.identity != self.snapshot.provenance.build.module {
            anyhow::bail!(
                "runtime capture module identity {} does not match SDK build {}",
                self.module.identity,
                self.snapshot.provenance.build.module
            );
        }
        self.catalog.require_capture_coverage()?;
        if let Some(progress) = progress.as_mut() {
            progress.running_stage(
                crate::runtime_catalog_refresh::RuntimeRefreshStage::ValidatingCatalog,
                "validating Pattern Catalog compatibility for runtime discovery",
            )?;
        }
        let decoded_catalog = self
            .catalog
            .decode_all(self.module)
            .context("decode the validated Pattern Catalog for current-session runtime capture")?;
        let decrypt = &self.handoff.decrypt;

        if !self.handoff.request.should_run(RuntimeOffsetId::GWorld) {
            anyhow::bail!(
                "the selected output profile does not request GWorld, but the runtime phase requires it"
            );
        }
        if let Some(progress) = progress.as_mut() {
            progress.running_stage(
                crate::runtime_catalog_refresh::RuntimeRefreshStage::ValidatingObjectSnapshot,
                "revalidating retained Object Snapshot identities before GWorld discovery",
            )?;
            revalidate_retained_world_cohort(
                self.memory,
                &self.handoff.decrypt,
                &self.handoff.objects,
                &self.handoff.layout,
            )
            .context(
                "retained Object Snapshot failed bounded live identity revalidation; perform a complete SDK recapture",
            )?;
            progress.checkpoint()?;
            progress.running_discovery(
                RuntimeOffsetId::GWorld,
                "discovering GWorld from decoded catalog stores and retained exact UWorld identities",
            )?;
        }
        let discovered_gworld = match crate::gworld::discover_from_catalog(
            self.memory,
            self.module_base,
            &self.handoff.objects,
            decrypt,
            &self.module.writable_sections,
            &decoded_catalog,
        ) {
            Ok(discovery) => {
                debug_candidates.extend(discovery.debug_candidates.iter().cloned());
                discovery
            }
            Err(failure) => {
                debug_candidates.extend(failure.debug_candidates().iter().cloned());
                let diagnostic = failure.diagnostic().to_owned();
                let record =
                    gworld_failure_record(&self.snapshot.provenance, &decoded_catalog, &failure);
                push_runtime_record(&mut self.snapshot, &mut progress, record)?;
                if retain_incomplete_core {
                    for id in requested_runtime_ids(&self.handoff.request) {
                        let record = crate::capture_profile::unsupported_optional_record(
                            id,
                            self.snapshot.provenance.build.clone(),
                            self.snapshot.provenance.capture_id.clone(),
                            format!("blocked by unresolved GWorld discovery: {diagnostic}"),
                        );
                        push_runtime_record(&mut self.snapshot, &mut progress, record)?;
                    }
                    self.snapshot.runtime_target_outcomes =
                        blocked_target_outcomes(&self.snapshot, &diagnostic);
                    let deferred = self
                        .handoff
                        .request
                        .deferred_omissions(&self.snapshot.provenance);
                    for record in deferred {
                        push_runtime_record(&mut self.snapshot, &mut progress, record)?;
                    }
                    bind_runtime_dependencies(&mut self.snapshot);
                    if let Some(progress) = progress.as_mut() {
                        for outcome in &self.snapshot.runtime_target_outcomes {
                            progress.completed_target(outcome)?;
                        }
                    }
                    self.snapshot.verify().context(
                        "verify retained incomplete-core runtime outcomes before reporting",
                    )?;
                    return Ok(RuntimePublicationCapture {
                        snapshot: self.snapshot,
                        debug_candidates,
                    });
                }
                let error = anyhow::Error::new(failure).context(
                    "discover GWorld from catalog stores and the SDK-capture World identities",
                );
                return Err(RuntimeCaptureFailure::new(self.snapshot, error).into());
            }
        };
        let record = gworld_record(
            &self.snapshot.provenance,
            &decoded_catalog,
            &discovered_gworld,
        );
        push_runtime_record(&mut self.snapshot, &mut progress, record)?;

        if self
            .handoff
            .request
            .should_run(RuntimeOffsetId::ActorsArray)
            && let Some(progress) = progress.as_mut()
        {
            progress.running_discovery(
                RuntimeOffsetId::ActorsArray,
                "discovering the dependency-closed Actor List runtime path",
            )?;
        }
        let actor_array = self
            .handoff
            .request
            .should_run(RuntimeOffsetId::ActorsArray)
            .then(|| {
                crate::runtime_offsets::discover_actor_array_from_world(
                    self.memory,
                    decrypt,
                    &self.handoff.objects,
                    &self.snapshot,
                    discovered_gworld.world_address.get(),
                )
            });
        if let Some(discovery) = &actor_array {
            debug_candidates.extend(discovery.debug_candidates.iter().cloned());
            push_runtime_record(&mut self.snapshot, &mut progress, discovery.record.clone())?;
        }
        if self
            .handoff
            .request
            .should_run(RuntimeOffsetId::ActorsForGc)
        {
            if let Some(progress) = progress.as_mut() {
                progress.running_discovery(
                    RuntimeOffsetId::ActorsForGc,
                    "discovering the native-tail ActorsForGC array",
                )?;
            }
            if let Some(primary) = &actor_array {
                let discovery =
                    crate::runtime_offsets::discover_actor_gc_array_from_world_with_wait(
                        self.memory,
                        decrypt,
                        &self.handoff.objects,
                        &self.snapshot,
                        discovered_gworld.world_address.get(),
                        primary,
                        self.handoff.request.runtime_sampling,
                        |duration| match progress.as_mut() {
                            Some(progress) => progress.cooperative_wait(duration),
                            None => {
                                std::thread::sleep(duration);
                                Ok(())
                            }
                        },
                    )?;
                debug_candidates.extend(discovery.debug_candidates.iter().cloned());
                push_runtime_record(&mut self.snapshot, &mut progress, discovery.record)?;
            } else {
                let record = crate::capture_profile::unsupported_optional_record(
                    RuntimeOffsetId::ActorsForGc,
                    self.snapshot.provenance.build.clone(),
                    self.snapshot.provenance.capture_id.clone(),
                    "blocked by unresolved Actor List target prerequisite",
                );
                push_runtime_record(&mut self.snapshot, &mut progress, record)?;
            }
        }

        if self
            .handoff
            .request
            .should_run(RuntimeOffsetId::PlayerController)
            && let Some(progress) = progress.as_mut()
        {
            for id in [
                RuntimeOffsetId::GameInstance,
                RuntimeOffsetId::LocalPlayers,
                RuntimeOffsetId::PlayerController,
            ] {
                progress.running_discovery(
                    id,
                    "discovering the UWorld ownership path to PlayerController",
                )?;
            }
        }
        let ownership = self
            .handoff
            .request
            .should_run(RuntimeOffsetId::PlayerController)
            .then(|| {
                crate::runtime_offsets::discover_world_ownership_from_world(
                    self.memory,
                    decrypt,
                    &self.handoff.objects,
                    &self.snapshot,
                    discovered_gworld.world_address.get(),
                )
            });
        if let Some(discovery) = &ownership {
            debug_candidates.extend(discovery.debug_candidates.iter().cloned());
            for record in [
                discovery.game_instance.clone(),
                discovery.local_players.clone(),
                discovery.player_controller.clone(),
            ] {
                push_runtime_record(&mut self.snapshot, &mut progress, record)?;
            }
        }

        let sample_limit = self.handoff.request.runtime_sampling.component_sample_limit;
        let ownership_ready = ownership.as_ref().is_some_and(|discovery| {
            [
                &discovery.game_instance,
                &discovery.local_players,
                &discovery.player_controller,
            ]
            .into_iter()
            .all(|record| record.outcome.value().is_some())
        });
        let player_controllers = if ownership_ready {
            let retained = crate::runtime_offsets::captured_instance_addresses(
                &self.snapshot,
                &self.handoff.objects,
                "Engine",
                "PlayerController",
            )
            .unwrap_or_default();
            let mut seen = std::collections::BTreeSet::new();
            ownership
                .iter()
                .flat_map(|discovery| discovery.player_controller_addresses.iter().copied())
                .chain(retained)
                .filter(|address| seen.insert(*address))
                .take(sample_limit)
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        if self
            .handoff
            .request
            .should_run(RuntimeOffsetId::AcknowledgedPawn)
        {
            if let Some(progress) = progress.as_mut() {
                for id in [
                    RuntimeOffsetId::AcknowledgedPawn,
                    RuntimeOffsetId::ControllerPawn,
                ] {
                    progress.running_discovery(
                        id,
                        "resolving one exact reflected Local Pawn member alternative",
                    )?;
                }
            }
            for spec in [
                crate::runtime_offsets::SelectedPointerMemberSpec {
                    id: RuntimeOffsetId::AcknowledgedPawn,
                    declaration_owner: "PlayerController",
                    property: "AcknowledgedPawn",
                    source_class: "PlayerController",
                    target_class: "Pawn",
                    source_role: RuntimePathRole::PlayerController,
                    destination_role: RuntimePathRole::AcknowledgedPawn,
                    minimum_non_null_samples: 1,
                    require_terminal_outer_reaches_source: false,
                },
                crate::runtime_offsets::SelectedPointerMemberSpec {
                    id: RuntimeOffsetId::ControllerPawn,
                    declaration_owner: "Controller",
                    property: "Pawn",
                    source_class: "PlayerController",
                    target_class: "Pawn",
                    source_role: RuntimePathRole::PlayerController,
                    destination_role: RuntimePathRole::ControllerPawn,
                    minimum_non_null_samples: 1,
                    require_terminal_outer_reaches_source: false,
                },
            ] {
                let discovery =
                    crate::runtime_offsets::discover_reflected_pointer_member(&self.snapshot, spec);
                push_runtime_record(&mut self.snapshot, &mut progress, discovery.record)?;
            }
        }
        if self
            .handoff
            .request
            .should_run(RuntimeOffsetId::PlayerCameraManager)
        {
            if let Some(progress) = progress.as_mut() {
                progress.running_discovery(
                    RuntimeOffsetId::PlayerCameraManager,
                    "discovering PlayerCameraManager from the accepted controller cohort",
                )?;
            }
            if ownership_ready {
                let discovery = crate::runtime_offsets::discover_selected_pointer_member(
                    self.memory,
                    decrypt,
                    &self.handoff.objects,
                    &self.snapshot,
                    &player_controllers,
                    crate::runtime_offsets::SelectedPointerMemberSpec {
                        id: RuntimeOffsetId::PlayerCameraManager,
                        declaration_owner: "PlayerController",
                        property: "PlayerCameraManager",
                        source_class: "PlayerController",
                        target_class: "PlayerCameraManager",
                        source_role: RuntimePathRole::PlayerController,
                        destination_role: RuntimePathRole::PlayerCameraManager,
                        minimum_non_null_samples: 1,
                        require_terminal_outer_reaches_source: false,
                    },
                );
                debug_candidates.extend(discovery.debug_candidates);
                push_runtime_record(&mut self.snapshot, &mut progress, discovery.record)?;
            } else {
                let record = crate::capture_profile::unsupported_optional_record(
                    RuntimeOffsetId::PlayerCameraManager,
                    self.snapshot.provenance.build.clone(),
                    self.snapshot.provenance.capture_id.clone(),
                    "blocked by unresolved Player Controller target prerequisite",
                );
                push_runtime_record(&mut self.snapshot, &mut progress, record)?;
            }
        }
        if self
            .handoff
            .request
            .should_run(RuntimeOffsetId::RootComponent)
        {
            if let Some(progress) = progress.as_mut() {
                progress.running_discovery(
                    RuntimeOffsetId::RootComponent,
                    "discovering RootComponent across the retained Actor cohort",
                )?;
            }
            let actor_list_ready = actor_array
                .as_ref()
                .is_some_and(|discovery| discovery.record.outcome.value().is_some());
            let actors = actor_array
                .as_ref()
                .map(|discovery| {
                    discovery
                        .actor_addresses
                        .iter()
                        .copied()
                        .take(sample_limit)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if actor_list_ready {
                let discovery = crate::runtime_offsets::discover_selected_pointer_member(
                    self.memory,
                    decrypt,
                    &self.handoff.objects,
                    &self.snapshot,
                    &actors,
                    crate::runtime_offsets::SelectedPointerMemberSpec {
                        id: RuntimeOffsetId::RootComponent,
                        declaration_owner: "Actor",
                        property: "RootComponent",
                        source_class: "Actor",
                        target_class: "SceneComponent",
                        source_role: RuntimePathRole::Actor,
                        destination_role: RuntimePathRole::RootComponent,
                        minimum_non_null_samples: 2,
                        require_terminal_outer_reaches_source: true,
                    },
                );
                debug_candidates.extend(discovery.debug_candidates);
                push_runtime_record(&mut self.snapshot, &mut progress, discovery.record)?;
            } else {
                let record = crate::capture_profile::unsupported_optional_record(
                    RuntimeOffsetId::RootComponent,
                    self.snapshot.provenance.build.clone(),
                    self.snapshot.provenance.capture_id.clone(),
                    "blocked by unresolved Actor List target prerequisite",
                );
                push_runtime_record(&mut self.snapshot, &mut progress, record)?;
            }
        }
        if self
            .handoff
            .request
            .should_run(RuntimeOffsetId::ComponentToWorld)
            || self
                .handoff
                .request
                .should_run(RuntimeOffsetId::RootComponentTranslation)
        {
            if let Some(progress) = progress.as_mut() {
                for id in [
                    RuntimeOffsetId::ComponentToWorld,
                    RuntimeOffsetId::RootComponentTranslation,
                ] {
                    progress.running_discovery(
                        id,
                        "discovering and temporally validating component transform storage",
                    )?;
                }
            }
            if let Some(primary) = actor_array
                .as_ref()
                .filter(|discovery| discovery.record.outcome.value().is_some())
            {
                let discovery =
                    crate::runtime_offsets::discover_component_transform_from_retained_actors(
                        self.memory,
                        decrypt,
                        &self.handoff.objects,
                        &self.snapshot,
                        &primary.actor_addresses,
                        self.handoff.request.runtime_sampling,
                    );
                for record in discovery.into_records() {
                    push_runtime_record(&mut self.snapshot, &mut progress, record)?;
                }
            } else {
                for id in [
                    RuntimeOffsetId::ComponentToWorld,
                    RuntimeOffsetId::RootComponentTranslation,
                ] {
                    let record = crate::capture_profile::unsupported_optional_record(
                        id,
                        self.snapshot.provenance.build.clone(),
                        self.snapshot.provenance.capture_id.clone(),
                        "blocked by unresolved Actor List target prerequisite",
                    );
                    push_runtime_record(&mut self.snapshot, &mut progress, record)?;
                }
            }
        }

        if self
            .handoff
            .request
            .should_run(RuntimeOffsetId::ProjectileExplodeState)
        {
            if let Some(progress) = progress.as_mut() {
                progress.running_discovery(
                    RuntimeOffsetId::ProjectileExplodeState,
                    "code-anchoring the unreflected ATslProjectile ExplodeState native offset",
                )?;
            }
            let record = crate::runtime_offsets::discover_projectile_explode_state(
                self.module,
                &self.snapshot,
            );
            push_runtime_record(&mut self.snapshot, &mut progress, record)?;
        }

        if self
            .handoff
            .request
            .should_run(RuntimeOffsetId::ItemDefinition)
        {
            if let Some(progress) = progress.as_mut() {
                progress.running_discovery(
                    RuntimeOffsetId::ItemDefinition,
                    "code-anchoring the unreflected UItem ItemDefinition native pointer offset",
                )?;
            }
            let record =
                crate::runtime_offsets::discover_item_definition(self.module, &self.snapshot);
            push_runtime_record(&mut self.snapshot, &mut progress, record)?;
        }

        let deferred = self
            .handoff
            .request
            .deferred_omissions(&self.snapshot.provenance);
        for record in deferred {
            push_runtime_record(&mut self.snapshot, &mut progress, record)?;
        }
        if let Some(progress) = progress.as_mut() {
            progress.running_stage(
                crate::runtime_catalog_refresh::RuntimeRefreshStage::ValidatingCatalog,
                "cross-validating complete target accounting, recipes, provenance, and refresh identity",
            )?;
        }
        bind_runtime_dependencies(&mut self.snapshot);
        self.snapshot.runtime_target_outcomes = build_target_outcomes(&self.snapshot);
        if let Some(progress) = progress.as_mut() {
            for outcome in &self.snapshot.runtime_target_outcomes {
                progress.completed_target(outcome)?;
            }
        }
        if let Err(error) = self
            .handoff
            .request
            .requirements()
            .require_accepted(&self.snapshot)
            .context("runtime capture did not complete the selected output profile")
        {
            return Err(RuntimeCaptureFailure::new(self.snapshot, error).into());
        }
        Ok(RuntimePublicationCapture {
            snapshot: self.snapshot,
            debug_candidates,
        })
    }
}

const MAX_RETAINED_WORLD_REVALIDATIONS: usize = 64;

fn revalidate_retained_world_cohort(
    memory: &impl MemoryReader,
    decrypt: &impl crate::decrypt::PointerDecrypt,
    objects: &crate::objects::ObjectSnapshot,
    layout: &crate::engine::Ue4Layout,
) -> anyhow::Result<()> {
    let world_class = objects
        .objects
        .iter()
        .find(|object| objects.full_name(object) == "/Script/Engine.World")
        .context("retained Object Snapshot has no exact /Script/Engine.World class")?;
    let worlds = objects
        .objects
        .iter()
        .filter(|object| object.class_ptr == world_class.addr)
        .collect::<Vec<_>>();
    if worlds.is_empty() {
        anyhow::bail!("retained Object Snapshot has no exact World instance");
    }
    if worlds.len() > MAX_RETAINED_WORLD_REVALIDATIONS {
        anyhow::bail!(
            "retained Object Snapshot has {} World instances, exceeding the bounded refresh revalidation limit {}",
            worlds.len(),
            MAX_RETAINED_WORLD_REVALIDATIONS
        );
    }
    objects.revalidate_object_identity(memory, decrypt, world_class, layout)?;
    for world in worlds {
        objects.revalidate_object_identity(memory, decrypt, world, layout)?;
    }
    Ok(())
}

struct RuntimeCaptureProgress<'a> {
    emit: &'a mut dyn FnMut(crate::runtime_catalog_refresh::RuntimeRefreshAdapterEvent),
    cancellation: &'a crate::runtime_catalog_refresh::RuntimeRefreshCancellation,
    discovery_ids: Vec<RuntimeOffsetId>,
    target_ids: Vec<RuntimeDiscoveryTargetId>,
    completed: u32,
    total: u32,
}

impl<'a> RuntimeCaptureProgress<'a> {
    fn new(
        request: &CaptureRequest,
        emit: &'a mut dyn FnMut(crate::runtime_catalog_refresh::RuntimeRefreshAdapterEvent),
        cancellation: &'a crate::runtime_catalog_refresh::RuntimeRefreshCancellation,
    ) -> Self {
        let mut discovery_ids = vec![RuntimeOffsetId::GWorld];
        discovery_ids.extend(requested_runtime_ids(request));
        discovery_ids.sort_unstable();
        discovery_ids.dedup();
        let target_ids = request
            .runtime_discovery
            .selected_targets
            .iter()
            .copied()
            .collect::<Vec<_>>();
        let total = u32::try_from(discovery_ids.len() + target_ids.len()).unwrap_or(u32::MAX);
        Self {
            emit,
            cancellation,
            discovery_ids,
            target_ids,
            completed: 0,
            total: total.max(1),
        }
    }

    fn inventory(&mut self) {
        let progress = self.progress();
        for id in self.discovery_ids.iter().copied() {
            (self.emit)(crate::runtime_catalog_refresh::RuntimeRefreshAdapterEvent {
                item: crate::runtime_catalog_refresh::RuntimeRefreshItem::Discovery(id),
                status: crate::runtime_catalog_refresh::RuntimeRefreshStatus::Pending,
                progress: Some(progress),
                provisional_outcome: None,
                diagnostic: format!("{} is pending", runtime_discovery_label(id)),
            });
        }
        for target in self.target_ids.iter().copied() {
            (self.emit)(crate::runtime_catalog_refresh::RuntimeRefreshAdapterEvent {
                item: crate::runtime_catalog_refresh::RuntimeRefreshItem::Target(target),
                status: crate::runtime_catalog_refresh::RuntimeRefreshStatus::Pending,
                progress: Some(progress),
                provisional_outcome: None,
                diagnostic: format!("{} is pending", target.label()),
            });
        }
    }

    fn running_stage(
        &mut self,
        stage: crate::runtime_catalog_refresh::RuntimeRefreshStage,
        diagnostic: impl Into<String>,
    ) -> anyhow::Result<()> {
        self.checkpoint()?;
        let progress = self.progress();
        (self.emit)(crate::runtime_catalog_refresh::RuntimeRefreshAdapterEvent {
            item: crate::runtime_catalog_refresh::RuntimeRefreshItem::Stage(stage),
            status: crate::runtime_catalog_refresh::RuntimeRefreshStatus::Running,
            progress: Some(progress),
            provisional_outcome: None,
            diagnostic: diagnostic.into(),
        });
        Ok(())
    }

    fn running_discovery(
        &mut self,
        id: RuntimeOffsetId,
        diagnostic: impl Into<String>,
    ) -> anyhow::Result<()> {
        self.checkpoint()?;
        let progress = self.progress();
        (self.emit)(crate::runtime_catalog_refresh::RuntimeRefreshAdapterEvent {
            item: crate::runtime_catalog_refresh::RuntimeRefreshItem::Discovery(id),
            status: crate::runtime_catalog_refresh::RuntimeRefreshStatus::Running,
            progress: Some(progress),
            provisional_outcome: None,
            diagnostic: diagnostic.into(),
        });
        Ok(())
    }

    fn completed_discovery(&mut self, record: &RuntimeDiscoveryRecord) -> anyhow::Result<()> {
        self.checkpoint()?;
        self.completed = self.completed.saturating_add(1).min(self.total);
        let status =
            crate::runtime_catalog_refresh::RuntimeRefreshStatus::from(record.outcome.status());
        let status = if status == crate::runtime_catalog_refresh::RuntimeRefreshStatus::Unsupported
            && runtime_outcome_diagnostic(&record.outcome)
                .is_some_and(|diagnostic| diagnostic.starts_with("blocked by"))
        {
            crate::runtime_catalog_refresh::RuntimeRefreshStatus::Blocked
        } else {
            status
        };
        let progress = self.progress();
        (self.emit)(crate::runtime_catalog_refresh::RuntimeRefreshAdapterEvent {
            item: crate::runtime_catalog_refresh::RuntimeRefreshItem::Discovery(record.id),
            status,
            progress: Some(progress),
            provisional_outcome: Some(
                crate::runtime_catalog_refresh::ProvisionalRuntimeOutcome::Discovery(
                    record.clone(),
                ),
            ),
            diagnostic: runtime_outcome_diagnostic(&record.outcome)
                .map(str::to_owned)
                .unwrap_or_else(|| {
                    format!(
                        "{} selected one validated candidate",
                        runtime_discovery_label(record.id)
                    )
                }),
        });
        Ok(())
    }

    fn completed_target(&mut self, record: &RuntimeTargetOutcomeRecord) -> anyhow::Result<()> {
        self.checkpoint()?;
        self.completed = self.completed.saturating_add(1).min(self.total);
        let status =
            crate::runtime_catalog_refresh::RuntimeRefreshStatus::from(record.outcome.status());
        let status = if !record.blocked_by.is_empty()
            && status == crate::runtime_catalog_refresh::RuntimeRefreshStatus::Unsupported
        {
            crate::runtime_catalog_refresh::RuntimeRefreshStatus::Blocked
        } else {
            status
        };
        let diagnostic = match &record.outcome {
            DiscoveryOutcome::Unique { .. } => {
                format!(
                    "{} produced one complete typed recipe",
                    record.target.label()
                )
            }
            DiscoveryOutcome::Missing { diagnostic }
            | DiscoveryOutcome::Ambiguous { diagnostic }
            | DiscoveryOutcome::Unsupported { diagnostic }
            | DiscoveryOutcome::ReadFailed { diagnostic } => diagnostic.clone(),
        };
        let progress = self.progress();
        (self.emit)(crate::runtime_catalog_refresh::RuntimeRefreshAdapterEvent {
            item: crate::runtime_catalog_refresh::RuntimeRefreshItem::Target(record.target),
            status,
            progress: Some(progress),
            provisional_outcome: Some(
                crate::runtime_catalog_refresh::ProvisionalRuntimeOutcome::Target(record.clone()),
            ),
            diagnostic,
        });
        Ok(())
    }

    fn checkpoint(&mut self) -> anyhow::Result<()> {
        if !self.cancellation.is_requested() {
            return Ok(());
        }
        let progress = self.progress();
        (self.emit)(crate::runtime_catalog_refresh::RuntimeRefreshAdapterEvent {
            item: crate::runtime_catalog_refresh::RuntimeRefreshItem::Stage(
                crate::runtime_catalog_refresh::RuntimeRefreshStage::Detaching,
            ),
            status: crate::runtime_catalog_refresh::RuntimeRefreshStatus::Cancelling,
            progress: Some(progress),
            provisional_outcome: None,
            diagnostic: "cancellation acknowledged at a safe runtime discovery checkpoint".into(),
        });
        anyhow::bail!("Runtime Catalog Refresh cancelled at a safe checkpoint")
    }

    fn cooperative_wait(&mut self, duration: std::time::Duration) -> anyhow::Result<()> {
        const CHECKPOINT_INTERVAL: std::time::Duration = std::time::Duration::from_millis(25);
        let started = std::time::Instant::now();
        loop {
            self.checkpoint()?;
            let elapsed = started.elapsed();
            if elapsed >= duration {
                return Ok(());
            }
            std::thread::sleep((duration - elapsed).min(CHECKPOINT_INTERVAL));
        }
    }

    fn progress(&self) -> crate::runtime_catalog_refresh::RuntimeRefreshProgress {
        crate::runtime_catalog_refresh::RuntimeRefreshProgress {
            completed: self.completed,
            total: self.total,
        }
    }
}

fn runtime_outcome_diagnostic(
    outcome: &crate::sdk_snapshot::RuntimeDiscoveryOutcome,
) -> Option<&str> {
    match outcome {
        DiscoveryOutcome::Unique { .. } => None,
        DiscoveryOutcome::Missing { diagnostic }
        | DiscoveryOutcome::Ambiguous { diagnostic }
        | DiscoveryOutcome::Unsupported { diagnostic }
        | DiscoveryOutcome::ReadFailed { diagnostic } => Some(diagnostic),
    }
}

fn runtime_discovery_label(id: RuntimeOffsetId) -> &'static str {
    match id {
        RuntimeOffsetId::GWorld => "GWorld",
        RuntimeOffsetId::ActorsArray => "Actor List",
        RuntimeOffsetId::ActorsForGc => "ActorsForGC",
        RuntimeOffsetId::GameInstance => "GameInstance",
        RuntimeOffsetId::LocalPlayers => "LocalPlayers",
        RuntimeOffsetId::PlayerController => "PlayerController",
        RuntimeOffsetId::AcknowledgedPawn => "AcknowledgedPawn",
        RuntimeOffsetId::ControllerPawn => "Controller::Pawn",
        RuntimeOffsetId::PlayerCameraManager => "PlayerCameraManager",
        RuntimeOffsetId::RootComponent => "RootComponent",
        RuntimeOffsetId::ComponentToWorld => "ComponentToWorld",
        RuntimeOffsetId::RootComponentTranslation => "RootComponent translation",
        RuntimeOffsetId::ComponentVelocity => "ComponentVelocity",
        RuntimeOffsetId::BoneArray => "BoneArray",
        RuntimeOffsetId::TrajectoryGravityZ => "TrajectoryGravityZ",
        RuntimeOffsetId::WeaponPrivateField => "Weapon private field",
        RuntimeOffsetId::ActiveScopeSide => "Active scope side",
        RuntimeOffsetId::TimeSeconds => "World time seconds",
        RuntimeOffsetId::ProjectileExplodeState => "Projectile explode state",
        RuntimeOffsetId::MortarRotation => "Mortar rotation",
        RuntimeOffsetId::MortarEntity => "Mortar entity",
        RuntimeOffsetId::ItemDefinition => "Item definition pointer",
    }
}

fn push_runtime_record(
    snapshot: &mut crate::sdk_snapshot::SdkSnapshot,
    progress: &mut Option<RuntimeCaptureProgress<'_>>,
    mut record: RuntimeDiscoveryRecord,
) -> anyhow::Result<()> {
    record.runtime_refresh_id = snapshot.runtime_refresh_id.clone();
    if let Some(progress) = progress.as_mut() {
        progress.completed_discovery(&record)?;
    }
    snapshot.runtime_discoveries.push(record);
    Ok(())
}

fn requested_runtime_ids(request: &CaptureRequest) -> Vec<RuntimeOffsetId> {
    [
        RuntimeOffsetId::ActorsArray,
        RuntimeOffsetId::ActorsForGc,
        RuntimeOffsetId::GameInstance,
        RuntimeOffsetId::LocalPlayers,
        RuntimeOffsetId::PlayerController,
        RuntimeOffsetId::AcknowledgedPawn,
        RuntimeOffsetId::ControllerPawn,
        RuntimeOffsetId::PlayerCameraManager,
        RuntimeOffsetId::RootComponent,
        RuntimeOffsetId::ComponentToWorld,
        RuntimeOffsetId::RootComponentTranslation,
        RuntimeOffsetId::ComponentVelocity,
        RuntimeOffsetId::BoneArray,
        RuntimeOffsetId::TrajectoryGravityZ,
    ]
    .into_iter()
    .filter(|id| request.should_run(*id))
    .collect()
}

fn blocked_target_outcomes(
    snapshot: &crate::sdk_snapshot::SdkSnapshot,
    diagnostic: &str,
) -> Vec<RuntimeTargetOutcomeRecord> {
    snapshot
        .runtime_request
        .selected_targets
        .iter()
        .copied()
        .map(|target| RuntimeTargetOutcomeRecord {
            target,
            outcome: DiscoveryOutcome::Unsupported {
                diagnostic: format!(
                    "{} was blocked by unresolved GWorld discovery: {diagnostic}",
                    target.label()
                ),
            },
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
            runtime_refresh_id: snapshot.runtime_refresh_id.clone(),
            accounting: CandidateAccounting {
                examined: 0,
                viable: 0,
                accepted: 0,
            },
            anchors: Vec::new(),
            validations: Vec::new(),
            dependencies: target.direct_dependencies().to_vec(),
            blocked_by: vec![RuntimeTargetBlocker::Discovery(RuntimeOffsetId::GWorld)],
        })
        .collect()
}

pub(crate) fn build_target_outcomes(
    snapshot: &crate::sdk_snapshot::SdkSnapshot,
) -> Vec<RuntimeTargetOutcomeRecord> {
    snapshot
        .runtime_request
        .selected_targets
        .iter()
        .copied()
        .map(|target| build_target_outcome(snapshot, target))
        .collect()
}

fn build_target_outcome(
    snapshot: &crate::sdk_snapshot::SdkSnapshot,
    target: RuntimeDiscoveryTargetId,
) -> RuntimeTargetOutcomeRecord {
    let record = |id| {
        snapshot
            .runtime_discoveries
            .iter()
            .find(|record| record.id == id)
    };
    let ids = target.required_discoveries();
    let records = ids.iter().filter_map(|id| record(*id)).collect::<Vec<_>>();
    let blocked_by = target
        .direct_dependencies()
        .iter()
        .copied()
        .filter(|dependency| match dependency {
            RuntimeDiscoveryTargetId::ActorList => record(RuntimeOffsetId::ActorsArray)
                .is_none_or(|record| record.outcome.value().is_none()),
            RuntimeDiscoveryTargetId::PlayerController => [
                RuntimeOffsetId::GameInstance,
                RuntimeOffsetId::LocalPlayers,
                RuntimeOffsetId::PlayerController,
            ]
            .into_iter()
            .any(|id| record(id).is_none_or(|record| record.outcome.value().is_none())),
            _ => false,
        })
        .map(RuntimeTargetBlocker::Target)
        .collect::<Vec<_>>();
    if !blocked_by.is_empty() {
        return RuntimeTargetOutcomeRecord {
            target,
            outcome: DiscoveryOutcome::Unsupported {
                diagnostic: format!(
                    "{} was dependency-blocked by {}",
                    target.label(),
                    blocked_by
                        .iter()
                        .map(|blocker| match blocker {
                            RuntimeTargetBlocker::Target(target) => target.label(),
                            RuntimeTargetBlocker::Discovery(_) => "runtime discovery",
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            },
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
            runtime_refresh_id: snapshot.runtime_refresh_id.clone(),
            accounting: CandidateAccounting {
                examined: 0,
                viable: 0,
                accepted: 0,
            },
            anchors: Vec::new(),
            validations: Vec::new(),
            dependencies: target.direct_dependencies().to_vec(),
            blocked_by,
        };
    }
    let missing_record = records
        .iter()
        .copied()
        .find(|record| record.outcome.value().is_none());
    let recipe = if records.len() == ids.len() && missing_record.is_none() {
        let path = |id| {
            record(id)
                .and_then(|record| record.path.clone())
                .expect("unique selected runtime discovery has a verified path")
        };
        Some(match target {
            RuntimeDiscoveryTargetId::ActorList => RuntimeTargetRecipe::ActorList {
                path: path(RuntimeOffsetId::ActorsArray),
            },
            RuntimeDiscoveryTargetId::ActorGcList => RuntimeTargetRecipe::ActorGcList {
                actor_list: path(RuntimeOffsetId::ActorsArray),
                path: path(RuntimeOffsetId::ActorsForGc),
            },
            RuntimeDiscoveryTargetId::PlayerController => RuntimeTargetRecipe::PlayerController {
                game_instance: path(RuntimeOffsetId::GameInstance),
                local_players: path(RuntimeOffsetId::LocalPlayers),
                player_controller: path(RuntimeOffsetId::PlayerController),
            },
            RuntimeDiscoveryTargetId::LocalPawn => RuntimeTargetRecipe::LocalPawn {
                game_instance: path(RuntimeOffsetId::GameInstance),
                local_players: path(RuntimeOffsetId::LocalPlayers),
                player_controller: path(RuntimeOffsetId::PlayerController),
                alternatives: vec![
                    RuntimePathAlternative {
                        discovery: RuntimeOffsetId::AcknowledgedPawn,
                        consumption_order: 0,
                        path: path(RuntimeOffsetId::AcknowledgedPawn),
                    },
                    RuntimePathAlternative {
                        discovery: RuntimeOffsetId::ControllerPawn,
                        consumption_order: 1,
                        path: path(RuntimeOffsetId::ControllerPawn),
                    },
                ],
            },
            RuntimeDiscoveryTargetId::CameraManager => RuntimeTargetRecipe::CameraManager {
                game_instance: path(RuntimeOffsetId::GameInstance),
                local_players: path(RuntimeOffsetId::LocalPlayers),
                player_controller: path(RuntimeOffsetId::PlayerController),
                path: path(RuntimeOffsetId::PlayerCameraManager),
            },
            RuntimeDiscoveryTargetId::RootComponent => RuntimeTargetRecipe::RootComponent {
                actor_list: path(RuntimeOffsetId::ActorsArray),
                path: path(RuntimeOffsetId::RootComponent),
            },
            RuntimeDiscoveryTargetId::ComponentTransform => {
                RuntimeTargetRecipe::ComponentTransform {
                    actor_list: path(RuntimeOffsetId::ActorsArray),
                    component_to_world: path(RuntimeOffsetId::ComponentToWorld),
                    root_component_translation: path(RuntimeOffsetId::RootComponentTranslation),
                }
            }
            RuntimeDiscoveryTargetId::ProjectileExplodeState => {
                RuntimeTargetRecipe::ProjectileExplodeState {
                    path: path(RuntimeOffsetId::ProjectileExplodeState),
                }
            }
            RuntimeDiscoveryTargetId::ItemDefinition => RuntimeTargetRecipe::ItemDefinition {
                path: path(RuntimeOffsetId::ItemDefinition),
            },
        })
    } else {
        None
    };
    let (outcome, accounting, anchors, validations) = match recipe {
        Some(recipe) => (
            DiscoveryOutcome::Unique { value: recipe },
            CandidateAccounting {
                examined: records
                    .iter()
                    .map(|record| record.accounting.examined)
                    .sum::<u32>()
                    .max(1),
                viable: 1,
                accepted: 1,
            },
            records
                .iter()
                .flat_map(|record| record.anchors.iter().cloned())
                .collect(),
            records
                .iter()
                .flat_map(|record| record.validations.iter().cloned())
                .collect(),
        ),
        None => {
            let failing = missing_record;
            let diagnostic = failing.map_or_else(
                || {
                    format!(
                        "{} did not produce every required runtime discovery record",
                        target.label()
                    )
                },
                |record| match &record.outcome {
                    DiscoveryOutcome::Missing { diagnostic }
                    | DiscoveryOutcome::Ambiguous { diagnostic }
                    | DiscoveryOutcome::Unsupported { diagnostic }
                    | DiscoveryOutcome::ReadFailed { diagnostic } => diagnostic.clone(),
                    DiscoveryOutcome::Unique { .. } => {
                        "selected target recipe was internally incomplete".into()
                    }
                },
            );
            let outcome = match failing.map(|record| record.outcome.status()) {
                Some(crate::sdk_snapshot::DiscoveryStatus::Ambiguous) => {
                    DiscoveryOutcome::Ambiguous { diagnostic }
                }
                Some(crate::sdk_snapshot::DiscoveryStatus::Unsupported) => {
                    DiscoveryOutcome::Unsupported { diagnostic }
                }
                Some(crate::sdk_snapshot::DiscoveryStatus::ReadFailed) => {
                    DiscoveryOutcome::ReadFailed { diagnostic }
                }
                _ => DiscoveryOutcome::Missing { diagnostic },
            };
            let accounting = failing.map_or(
                CandidateAccounting {
                    examined: 0,
                    viable: 0,
                    accepted: 0,
                },
                |record| record.accounting,
            );
            (outcome, accounting, Vec::new(), Vec::new())
        }
    };
    RuntimeTargetOutcomeRecord {
        target,
        outcome,
        build: snapshot.provenance.build.clone(),
        capture_id: snapshot.provenance.capture_id.clone(),
        runtime_refresh_id: snapshot.runtime_refresh_id.clone(),
        accounting,
        anchors,
        validations,
        dependencies: target.direct_dependencies().to_vec(),
        blocked_by: Vec::new(),
    }
}

fn gworld_record(
    provenance: &crate::sdk_snapshot::SdkProvenance,
    catalog: &crate::pattern_catalog::DecodedPatternCatalog,
    discovery: &crate::gworld::GWorldDiscovery,
) -> RuntimeDiscoveryRecord {
    use crate::pattern_catalog::PatternTargetKind;

    let mut anchors = catalog
        .entries_for(PatternTargetKind::GWorld)
        .map(|entry| SemanticAnchor::PatternCandidate {
            pattern_id: entry.id.clone(),
            raw_match_count: entry.decoded.raw_site_count,
            decoded_target_count: entry.decoded.decoded_candidate_count,
        })
        .collect::<Vec<_>>();
    anchors.extend([
        SemanticAnchor::ExactClassName {
            full_name: "/Script/Engine.World".into(),
        },
        SemanticAnchor::RuntimeValueInvariant {
            description: format!(
                "catalog-decoded direct store resolved to one of {} retained exact World instances",
                discovery.world_object_count
            ),
        },
    ]);
    RuntimeDiscoveryRecord {
        id: RuntimeOffsetId::GWorld,
        outcome: DiscoveryOutcome::Unique {
            value: RuntimeDiscoveryValue::StorageRva {
                rva: discovery.storage_rva.get(),
            },
        },
        build: provenance.build.clone(),
        capture_id: provenance.capture_id.clone(),
        runtime_refresh_id: None,
        accounting: CandidateAccounting {
            examined: discovery.candidates_examined,
            viable: 1,
            accepted: 1,
        },
        anchors,
        validations: vec![ValidationEvidence {
            predicate: ValidationPredicate::ExactClassMembership,
            sample_count: 1,
            passed_count: 1,
            detail: "selected module storage decodes to an exact retained World identity".into(),
        }],
        dependencies: vec![
            dependency(
                provenance,
                DiscoveryReference::Bootstrap(BootstrapDiscoveryId::Decrypt),
            ),
            dependency(
                provenance,
                DiscoveryReference::Bootstrap(BootstrapDiscoveryId::ReflectionLayout),
            ),
        ],
        path: Some(RuntimePathRecipe {
            edges: vec![RuntimePathEdge {
                source: RuntimePathRole::Module,
                destination: RuntimePathRole::World,
                location: RuntimePathLocation::StorageRva(discovery.storage_rva.get()),
                pointer_recipe: discovery.pointer_recipe,
                transition: RuntimeTransitionKind::ModuleStorage,
            }],
            array: None,
        }),
    }
}

fn gworld_failure_record(
    provenance: &crate::sdk_snapshot::SdkProvenance,
    catalog: &crate::pattern_catalog::DecodedPatternCatalog,
    failure: &crate::gworld::GWorldSelectionFailure,
) -> RuntimeDiscoveryRecord {
    use crate::pattern_catalog::PatternTargetKind;

    let accounting = *failure.accounting();
    let diagnostic = failure.diagnostic().to_owned();
    RuntimeDiscoveryRecord {
        id: RuntimeOffsetId::GWorld,
        outcome: if accounting.viable == 0 {
            DiscoveryOutcome::Missing { diagnostic }
        } else {
            DiscoveryOutcome::Ambiguous { diagnostic }
        },
        build: provenance.build.clone(),
        capture_id: provenance.capture_id.clone(),
        runtime_refresh_id: None,
        accounting,
        anchors: catalog
            .entries_for(PatternTargetKind::GWorld)
            .map(|entry| SemanticAnchor::PatternCandidate {
                pattern_id: entry.id.clone(),
                raw_match_count: entry.decoded.raw_site_count,
                decoded_target_count: entry.decoded.decoded_candidate_count,
            })
            .collect(),
        validations: Vec::new(),
        dependencies: vec![
            dependency(
                provenance,
                DiscoveryReference::Bootstrap(BootstrapDiscoveryId::Decrypt),
            ),
            dependency(
                provenance,
                DiscoveryReference::Bootstrap(BootstrapDiscoveryId::ReflectionLayout),
            ),
        ],
        path: None,
    }
}

fn dependency(
    provenance: &crate::sdk_snapshot::SdkProvenance,
    discovery: DiscoveryReference,
) -> DiscoveryDependency {
    DiscoveryDependency {
        discovery,
        build: provenance.build.clone(),
        capture_id: provenance.capture_id.clone(),
    }
}

fn bind_runtime_dependencies(snapshot: &mut crate::sdk_snapshot::SdkSnapshot) {
    let provenance = snapshot.provenance.clone();
    for record in &mut snapshot.runtime_discoveries {
        let required = match record.id {
            RuntimeOffsetId::GWorld => Vec::new(),
            RuntimeOffsetId::ActorsArray => vec![
                DiscoveryReference::Runtime(RuntimeOffsetId::GWorld),
                DiscoveryReference::Bootstrap(BootstrapDiscoveryId::ReflectionLayout),
            ],
            RuntimeOffsetId::ActorsForGc => vec![
                DiscoveryReference::Runtime(RuntimeOffsetId::GWorld),
                DiscoveryReference::Runtime(RuntimeOffsetId::ActorsArray),
                DiscoveryReference::Bootstrap(BootstrapDiscoveryId::ReflectionLayout),
            ],
            RuntimeOffsetId::GameInstance => vec![
                DiscoveryReference::Runtime(RuntimeOffsetId::GWorld),
                DiscoveryReference::Bootstrap(BootstrapDiscoveryId::ReflectionLayout),
            ],
            RuntimeOffsetId::LocalPlayers => {
                vec![DiscoveryReference::Runtime(RuntimeOffsetId::GameInstance)]
            }
            RuntimeOffsetId::PlayerController => {
                vec![DiscoveryReference::Runtime(RuntimeOffsetId::LocalPlayers)]
            }
            RuntimeOffsetId::AcknowledgedPawn | RuntimeOffsetId::ControllerPawn => Vec::new(),
            RuntimeOffsetId::PlayerCameraManager => {
                vec![DiscoveryReference::Runtime(
                    RuntimeOffsetId::PlayerController,
                )]
            }
            RuntimeOffsetId::RootComponent => {
                vec![DiscoveryReference::Runtime(RuntimeOffsetId::ActorsArray)]
            }
            RuntimeOffsetId::ComponentToWorld
            | RuntimeOffsetId::RootComponentTranslation
            | RuntimeOffsetId::ComponentVelocity => Vec::new(),
            RuntimeOffsetId::BoneArray
            | RuntimeOffsetId::TrajectoryGravityZ
            | RuntimeOffsetId::WeaponPrivateField
            | RuntimeOffsetId::ActiveScopeSide
            | RuntimeOffsetId::TimeSeconds
            | RuntimeOffsetId::ProjectileExplodeState
            | RuntimeOffsetId::MortarRotation
            | RuntimeOffsetId::MortarEntity
            | RuntimeOffsetId::ItemDefinition => Vec::new(),
        };
        for reference in required {
            if record
                .dependencies
                .iter()
                .any(|dependency| dependency.discovery == reference)
            {
                continue;
            }
            record.dependencies.push(dependency(&provenance, reference));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bootstrap::{CapturedModule, ExecutableSection, WritableSection};
    use crate::engine::ModuleIdentity;
    use crate::memory::FakeMemory;
    use crate::pattern_catalog::{
        PatternCatalog, PatternDecoderKind, PatternEntry, PatternTargetKind,
    };
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    struct NoReadMemory {
        reads: AtomicUsize,
    }

    impl MemoryReader for NoReadMemory {
        fn read_bytes(&self, _address: u64, _size: usize) -> anyhow::Result<Vec<u8>> {
            self.reads.fetch_add(1, Ordering::Relaxed);
            anyhow::bail!("the malformed catalog seam must not issue a live read")
        }
    }

    #[test]
    fn reflected_pawn_members_do_not_bind_a_live_player_controller_dependency() {
        let mut snapshot = crate::sdk_snapshot::SdkSnapshot::default();
        for id in [
            RuntimeOffsetId::AcknowledgedPawn,
            RuntimeOffsetId::ControllerPawn,
            RuntimeOffsetId::PlayerCameraManager,
        ] {
            snapshot
                .runtime_discoveries
                .push(crate::capture_profile::unsupported_optional_record(
                    id,
                    snapshot.provenance.build.clone(),
                    snapshot.provenance.capture_id.clone(),
                    "fixture omission",
                ));
        }

        bind_runtime_dependencies(&mut snapshot);

        for id in [
            RuntimeOffsetId::AcknowledgedPawn,
            RuntimeOffsetId::ControllerPawn,
        ] {
            let record = snapshot
                .runtime_discoveries
                .iter()
                .find(|record| record.id == id)
                .unwrap();
            assert!(record.dependencies.iter().all(|dependency| !matches!(
                dependency.discovery,
                DiscoveryReference::Runtime(RuntimeOffsetId::PlayerController)
            )));
        }
        let camera = snapshot
            .runtime_discoveries
            .iter()
            .find(|record| record.id == RuntimeOffsetId::PlayerCameraManager)
            .unwrap();
        assert!(camera.dependencies.iter().any(|dependency| matches!(
            dependency.discovery,
            DiscoveryReference::Runtime(RuntimeOffsetId::PlayerController)
        )));
    }

    #[test]
    fn incomplete_catalog_fails_before_any_live_read_or_capture_result() {
        let catalog = PatternCatalog {
            schema_version: crate::pattern_catalog::PATTERN_CATALOG_SCHEMA_VERSION,
            patterns: vec![PatternEntry {
                id: "only-xe".into(),
                target: PatternTargetKind::XeDecrypt,
                aob: "90".into(),
                decoder: PatternDecoderKind::XeDecryptStorageV1,
                max_matches: 1,
            }],
        }
        .validate()
        .unwrap();
        let memory = NoReadMemory {
            reads: AtomicUsize::new(0),
        };
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x1000,
            },
            sections: Vec::new(),
            writable_sections: Vec::new(),
        };
        let error = LiveCapture::new(
            &memory,
            0x1000_0000,
            &module,
            &catalog,
            CaptureRequest::first_milestone(),
            "fixture".into(),
            MemoryTuning::new(Some(1), Some(1), Some(1)).unwrap(),
        )
        .capture()
        .expect_err("incomplete catalog must fail before capture");
        assert!(format!("{error:#}").contains("incomplete before capture"));
        assert_eq!(memory.reads.load(Ordering::Relaxed), 0);
    }

    const REPLAY_MODULE_BASE: u64 = 0x0000_0001_4000_0000;
    const REPLAY_IMAGE_SIZE: u32 = 0x3000;
    const DEFAULT_XE_MASK: u64 = 0xA5A5_A5A5_A5A5_A5A4;
    const PRIMARY_XE_MASK: u64 = 0x5A5A_5A5A_5A5A_5A5B;
    const SECONDARY_XE_MASK: u64 = 0x3C3C_3C3C_3C3C_3C3C;
    const XE_STORAGE_RVA: u32 = 0x200;
    const XE_KEYED_STORAGE_RVA: u32 = 0x208;
    const XE_SECONDARY_STORAGE_RVA: u32 = 0x210;
    const XE_ALIAS_STORAGE_RVA: u32 = 0x218;
    const GNAMES_STORAGE_RVA: u32 = 0x300;
    const GOBJECTS_COUNT_RVA: u32 = 0x400;
    const GOBJECTS_STORAGE_RVA: u32 = 0x408;
    const GOBJECTS_DECOY_STORAGE_RVA: u32 = 0x410;
    const GWORLD_STORAGE_RVA: u32 = 0x500;
    const GOBJECTS_ARRAY: u64 = 0x0000_6000_0000_0001;
    const GOBJECTS_DECOY_ARRAY: u64 = 0x0000_6000_1000_0001;
    const UOBJECT_INTERNAL_INDEX: usize = 0;
    const UOBJECT_CLASS: usize = 8;
    const UOBJECT_NAME_INDEX: usize = 0x18;
    const UOBJECT_NAME_NUMBER: usize = 0x1C;
    const UOBJECT_OUTER: usize = 0x28;
    const UFIELD_NEXT: usize = 0x30;
    const USTRUCT_CHILDREN: usize = 0x38;
    const USTRUCT_CHILD_PROPERTIES: usize = 0x40;
    const USTRUCT_PROPERTIES_SIZE: usize = 0x48;
    const USTRUCT_MIN_ALIGNMENT: usize = 0x4C;
    const USTRUCT_SUPER: usize = 0x50;
    const UPROPERTY_ARRAY_DIM: usize = 0x58;
    const UPROPERTY_ELEMENT_SIZE: usize = 0x5C;
    const UPROPERTY_FLAGS: usize = 0x60;
    const UPROPERTY_OFFSET: usize = 0x68;
    const UPROPERTY_TYPE_DATA: usize = 0x70;
    const UPROPERTY_TYPE_DATA_2: usize = 0x78;
    const OBJECT_BYTES: usize = 0x200;
    const COMPONENT_SIZE: usize = 0xC0;
    const COMPONENT_TRANSFORM_OFFSET: usize = 0x40;
    const COMPONENT_TRANSLATION_OFFSET: usize = COMPONENT_TRANSFORM_OFFSET + 16;
    const COMPONENT_VELOCITY_OFFSET: usize = 0x70;
    const COMPONENT_RELATIVE_LOCATION_OFFSET: usize = 0x90;
    const NAME_INDEX_XOR_KEY: u32 = 0x1357_9BDF;
    const NAME_NUMBER_XOR_KEY: u32 = 0x2468_ACE1;

    struct CurrentSchemaReplay {
        module: CapturedModule,
        catalog: crate::pattern_catalog::ValidatedPatternCatalog,
        memory: TemporalReplayMemory,
    }

    /// The complete live seam needs two immutable epochs for velocity.  This
    /// reader returns a stable first component image and a later image whose
    /// translation advances at the stored velocity.  It is intentionally
    /// narrow: every other address remains the same fake attached memory.
    struct TemporalReplayMemory {
        base: FakeMemory,
        component_addresses: BTreeSet<u64>,
        component_reads: Mutex<BTreeMap<u64, u32>>,
        velocity_epoch_started: Mutex<Option<Instant>>,
        registry_reads: AtomicUsize,
        read_limit_by_start: BTreeMap<u64, u64>,
    }

    impl MemoryReader for TemporalReplayMemory {
        fn read_bytes(&self, address: u64, size: usize) -> anyhow::Result<Vec<u8>> {
            if let Some(limit) = self.read_limit_by_start.get(&address) {
                let end = address
                    .checked_add(u64::try_from(size)?)
                    .context("replay read range overflow")?;
                if end > *limit {
                    anyhow::bail!(
                        "replay read at 0x{address:016X}+0x{size:X} crosses the readable routine boundary 0x{limit:016X}"
                    );
                }
            }
            if (GOBJECTS_ARRAY..GOBJECTS_ARRAY + 0x10_000).contains(&address) {
                self.registry_reads.fetch_add(1, Ordering::Relaxed);
            }
            let mut bytes = self.base.read_bytes(address, size)?;
            if size != COMPONENT_SIZE || !self.component_addresses.contains(&address) {
                return Ok(bytes);
            }

            let read_count = {
                let mut reads = self.component_reads.lock().unwrap();
                let entry = reads.entry(address).or_default();
                *entry = entry.saturating_add(1);
                *entry
            };
            if read_count == 2 {
                *self.velocity_epoch_started.lock().unwrap() = Some(Instant::now());
            }
            if read_count >= 3 {
                let elapsed = self
                    .velocity_epoch_started
                    .lock()
                    .unwrap()
                    .map(|started| started.elapsed().as_secs_f32())
                    .unwrap_or(0.05);
                let translation = read_vec3(&bytes, COMPONENT_TRANSLATION_OFFSET);
                let velocity = read_vec3(&bytes, COMPONENT_VELOCITY_OFFSET);
                let advanced =
                    std::array::from_fn(|index| translation[index] + velocity[index] * elapsed);
                write_vec3_into(&mut bytes, COMPONENT_TRANSLATION_OFFSET, advanced);
                write_vec3_into(&mut bytes, COMPONENT_RELATIVE_LOCATION_OFFSET, advanced);
            }
            Ok(bytes)
        }
    }

    #[derive(Clone, Copy)]
    struct ReplayObject {
        id: &'static str,
        class: &'static str,
        name: &'static str,
        outer: Option<&'static str>,
        number: u32,
    }

    fn pointer_encode(value: u64) -> u64 {
        value.rotate_left(1)
    }

    fn name_index_encode(value: u32) -> u32 {
        value.rotate_left(1) ^ NAME_INDEX_XOR_KEY
    }

    fn name_number_encode(value: u32) -> u32 {
        value.rotate_left(2) ^ NAME_NUMBER_XOR_KEY
    }

    fn write_vec3(memory: &mut FakeMemory, address: u64, value: [f32; 3]) {
        memory.write(address, &value[0].to_le_bytes());
        memory.write(address + 4, &value[1].to_le_bytes());
        memory.write(address + 8, &value[2].to_le_bytes());
    }

    fn read_vec3(bytes: &[u8], offset: usize) -> [f32; 3] {
        std::array::from_fn(|index| {
            f32::from_le_bytes(
                bytes[offset + index * 4..offset + (index + 1) * 4]
                    .try_into()
                    .expect("bounded replay vector"),
            )
        })
    }

    fn write_vec3_into(bytes: &mut [u8], offset: usize, value: [f32; 3]) {
        for (index, component) in value.into_iter().enumerate() {
            bytes[offset + index * 4..offset + (index + 1) * 4]
                .copy_from_slice(&component.to_le_bytes());
        }
    }

    fn write_rip_instruction(prefix: [u8; 3], site_rva: u32, target_rva: u32) -> Vec<u8> {
        let displacement = i64::from(target_rva) - i64::from(site_rva + 7);
        let mut bytes = prefix.to_vec();
        bytes.extend_from_slice(&(displacement as i32).to_le_bytes());
        bytes
    }

    fn gnames_consumer(site_rva: u32, accessor_rva: u32) -> Vec<u8> {
        let displacement = i64::from(accessor_rva) - i64::from(site_rva + 5);
        let mut bytes = vec![0xE8];
        bytes.extend_from_slice(&(displacement as i32).to_le_bytes());
        bytes.extend([0x48, 0x8B, 0x08]);
        bytes.extend(write_rip_instruction(
            [0x48, 0x83, 0x3D],
            site_rva + bytes.len() as u32,
            XE_KEYED_STORAGE_RVA,
        ));
        bytes.extend([0x00, 0x75, 0x02, 0x48, 0x8B, 0xD1, 0xB9]);
        bytes.extend(0x41A7_002Du32.to_le_bytes());
        bytes.extend(write_rip_instruction(
            [0x48, 0x8B, 0x05],
            site_rva + bytes.len() as u32,
            XE_KEYED_STORAGE_RVA,
        ));
        bytes.extend([0xFF, 0xD0, 0x48, 0x8B, 0xF0]);
        bytes
    }

    fn append_gnames_keyed_call(bytes: &mut Vec<u8>, accessor_rva: u32, key: u32) {
        bytes.push(0xB9);
        bytes.extend(key.to_le_bytes());
        bytes.extend(write_rip_instruction(
            [0x48, 0x8B, 0x05],
            accessor_rva + bytes.len() as u32,
            XE_KEYED_STORAGE_RVA,
        ));
        bytes.extend([0xFF, 0xD0]);
    }

    fn gnames_accessor(accessor_rva: u32) -> Vec<u8> {
        let mut bytes = write_rip_instruction([0x48, 0x8B, 0x0D], accessor_rva, GNAMES_STORAGE_RVA);
        bytes.extend([0x48, 0x8B, 0xD1]);
        append_gnames_keyed_call(&mut bytes, accessor_rva, 0x41A7_002D);
        bytes.extend([0x48, 0x8B, 0x10]);
        append_gnames_keyed_call(&mut bytes, accessor_rva, 0x41A7_002D);
        bytes.extend([0x48, 0x8B, 0x10]);
        append_gnames_keyed_call(&mut bytes, accessor_rva, 0x41A7_002D);
        bytes.push(0xC3);
        bytes
    }

    fn word_mix(register: u8, rotate: u8, xor_key: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        // xor r32, key; ror; shl; and 0; shr; and 0; xor 0
        if register == 0 {
            bytes.push(0x35);
            bytes.extend(xor_key.to_le_bytes());
            bytes.extend([0xC1, 0xC8, rotate]);
            bytes.extend([0xC1, 0xE0, 1]);
            bytes.extend([0x25, 0, 0, 0, 0]);
            bytes.extend([0xC1, 0xE8, 1]);
            bytes.extend([0x25, 0, 0, 0, 0]);
            bytes.extend([0x35, 0, 0, 0, 0]);
        } else {
            bytes.extend([0x81, 0xF0 | register]);
            bytes.extend(xor_key.to_le_bytes());
            bytes.extend([0xC1, 0xC8 | register, rotate]);
            bytes.extend([0xC1, 0xE0 | register, 1]);
            bytes.extend([0x81, 0xE0 | register, 0, 0, 0, 0]);
            bytes.extend([0xC1, 0xE8 | register, 1]);
            bytes.extend([0x81, 0xE0 | register, 0, 0, 0, 0]);
            bytes.extend([0x81, 0xF0 | register, 0, 0, 0, 0]);
        }
        bytes
    }

    fn pointer_mix() -> Vec<u8> {
        vec![
            0x48, 0x35, 0, 0, 0, 0, // xor rax, 0
            0x48, 0xC1, 0xC8, 1, // ror rax, 1
            0x48, 0xC1, 0xE0, 1, // shl rax, 1
            0x48, 0x25, 0, 0, 0, 0, // and rax, 0
            0x48, 0xC1, 0xE8, 1, // shr rax, 1
            0x48, 0x25, 0, 0, 0, 0, // and rax, 0
            0x48, 0x35, 0, 0, 0, 0, // xor rax, 0
        ]
    }

    fn xe_shellcode(keyed: bool, mask: u64) -> Vec<u8> {
        let mut bytes = vec![0x90; 0x1000];
        bytes[..3].copy_from_slice(&[0x48, 0x8D, 0x05]);
        bytes[3..7].copy_from_slice(&0x100i32.to_le_bytes());
        let mut cursor = 10;
        if keyed {
            bytes[7..10].copy_from_slice(&[0x48, 0x8B, 0xCA]); // mov rcx, rdx
        }
        bytes[cursor..cursor + 3].copy_from_slice(&[0x48, 0x89, 0xC8]); // mov rax, rcx
        cursor += 3;
        bytes[cursor..cursor + 2].copy_from_slice(&[0x48, 0xBA]);
        cursor += 2;
        bytes[cursor..cursor + 8].copy_from_slice(&mask.to_le_bytes());
        cursor += 8;
        bytes[cursor..cursor + 3].copy_from_slice(&[0x48, 0x31, 0xD0]); // xor rax, rdx
        cursor += 6; // retain three NOPs so the decoded extent is bounded but >= 16
        bytes[cursor] = 0xC3;
        bytes
    }

    fn xe_consumer(site_rva: u32, routine_storage_rva: u32, tag: u8) -> Vec<u8> {
        let mut bytes = write_rip_instruction([0x48, 0x83, 0x3D], site_rva, XE_KEYED_STORAGE_RVA);
        bytes.push(0);
        bytes.extend(write_rip_instruction(
            [0x48, 0x8B, 0x0D],
            site_rva + bytes.len() as u32,
            GNAMES_STORAGE_RVA,
        ));
        bytes.extend([0x75, 0x17]);
        bytes.extend(write_rip_instruction(
            [0x48, 0x8B, 0x05],
            site_rva + bytes.len() as u32,
            routine_storage_rva,
        ));
        bytes.extend([0x48, 0x8B, 0xD1]);
        bytes.push(0xB9);
        bytes.extend(0x41A7_002Du32.to_le_bytes());
        bytes.extend([0xFF, 0xD0, 0x48, 0x8B, 0xD0, tag, 0xC3]);
        bytes
    }

    fn catalog_entry(
        id: &str,
        target: PatternTargetKind,
        aob: &str,
        decoder: PatternDecoderKind,
    ) -> PatternEntry {
        PatternEntry {
            id: id.into(),
            target,
            aob: aob.into(),
            decoder,
            max_matches: 1,
        }
    }

    fn write_name(memory: &mut FakeMemory, chunk: u64, index: u32, entry: u64, name: &str) {
        memory.write_u64(chunk + u64::from(index) * 8, entry);
        let mut bytes = vec![0; 16 + 512];
        bytes[..8].copy_from_slice(&PRIMARY_XE_MASK.to_le_bytes());
        bytes[16..16 + name.len()].copy_from_slice(name.as_bytes());
        memory.write(entry, &bytes);
    }

    fn write_object(
        memory: &mut FakeMemory,
        address: u64,
        slot: usize,
        class: u64,
        name_index: u32,
        outer: u64,
        number: u32,
    ) {
        let mut bytes = vec![0; OBJECT_BYTES];
        bytes[UOBJECT_INTERNAL_INDEX..UOBJECT_INTERNAL_INDEX + 4]
            .copy_from_slice(&(slot as u32).to_le_bytes());
        bytes[UOBJECT_CLASS..UOBJECT_CLASS + 8]
            .copy_from_slice(&pointer_encode(class).to_le_bytes());
        bytes[UOBJECT_NAME_INDEX..UOBJECT_NAME_INDEX + 4]
            .copy_from_slice(&name_index_encode(name_index).to_le_bytes());
        bytes[UOBJECT_NAME_NUMBER..UOBJECT_NAME_NUMBER + 4]
            .copy_from_slice(&name_number_encode(number).to_le_bytes());
        bytes[UOBJECT_OUTER..UOBJECT_OUTER + 8]
            .copy_from_slice(&pointer_encode(outer).to_le_bytes());
        memory.write(address, &bytes);
    }

    fn set_aggregate(
        memory: &mut FakeMemory,
        address: u64,
        size: u32,
        alignment: u32,
        super_address: u64,
    ) {
        memory.write_u64(address + USTRUCT_CHILDREN as u64, 0);
        memory.write_u64(address + USTRUCT_CHILD_PROPERTIES as u64, 0);
        memory.write_u32(address + USTRUCT_PROPERTIES_SIZE as u64, size);
        memory.write_u32(address + USTRUCT_MIN_ALIGNMENT as u64, alignment);
        memory.write_u64(address + USTRUCT_SUPER as u64, super_address);
    }

    fn set_property(
        memory: &mut FakeMemory,
        address: u64,
        element_size: u32,
        offset: u32,
        type_data: u64,
    ) {
        memory.write_u32(address + UPROPERTY_ARRAY_DIM as u64, 1);
        memory.write_u32(address + UPROPERTY_ELEMENT_SIZE as u64, element_size);
        memory.write_u64(address + UPROPERTY_FLAGS as u64, 0);
        memory.write_u32(address + UPROPERTY_OFFSET as u64, offset);
        memory.write_u64(address + UPROPERTY_TYPE_DATA as u64, type_data);
        memory.write_u64(address + UPROPERTY_TYPE_DATA_2 as u64, 0);
    }

    fn link_properties(memory: &mut FakeMemory, owner: u64, properties: &[u64]) {
        memory.write_u64(
            owner + USTRUCT_CHILD_PROPERTIES as u64,
            properties.first().copied().unwrap_or(0),
        );
        for (index, property) in properties.iter().enumerate() {
            memory.write_u64(
                *property + UFIELD_NEXT as u64,
                properties.get(index + 1).copied().unwrap_or(0),
            );
        }
    }

    fn current_schema_replay() -> CurrentSchemaReplay {
        let names = [
            "None",
            "Dummy",
            "/Script/CoreUObject",
            "Class",
            "/Script/Engine",
            "Package",
            "ScriptStruct",
            "ObjectProperty",
            "StructProperty",
            "ByteProperty",
            "World",
            "Level",
            "Actor",
            "SceneComponent",
            "GameInstance",
            "LocalPlayer",
            "PlayerController",
            "Vector",
            "Quat",
            "Transform",
            "TestMap",
            "CurrentLevel",
            "ActorContainer",
            "RootComponent",
            "RelativeLocation",
            "Rotation",
            "Translation",
            "Scale3D",
            "WorldSettings",
        ];
        let name_ids = names
            .iter()
            .enumerate()
            .map(|(position, name)| {
                let index = if position == 0 {
                    0
                } else {
                    (position as u32) * 2 - 1
                };
                (*name, index)
            })
            .collect::<BTreeMap<_, _>>();

        let objects = vec![
            ReplayObject {
                id: "dummy",
                class: "package_class",
                name: "Dummy",
                outer: Some("core_package"),
                number: 0x80_000,
            },
            ReplayObject {
                id: "core_package",
                class: "package_class",
                name: "/Script/CoreUObject",
                outer: None,
                number: 0,
            },
            ReplayObject {
                id: "meta_class",
                class: "meta_class",
                name: "Class",
                outer: Some("core_package"),
                number: 0,
            },
            ReplayObject {
                id: "engine_package",
                class: "package_class",
                name: "/Script/Engine",
                outer: None,
                number: 0,
            },
            ReplayObject {
                id: "package_class",
                class: "meta_class",
                name: "Package",
                outer: Some("core_package"),
                number: 0,
            },
            ReplayObject {
                id: "script_struct_class",
                class: "meta_class",
                name: "ScriptStruct",
                outer: Some("core_package"),
                number: 0,
            },
            ReplayObject {
                id: "object_property_class",
                class: "meta_class",
                name: "ObjectProperty",
                outer: Some("core_package"),
                number: 0,
            },
            ReplayObject {
                id: "struct_property_class",
                class: "meta_class",
                name: "StructProperty",
                outer: Some("core_package"),
                number: 0,
            },
            ReplayObject {
                id: "byte_property_class",
                class: "meta_class",
                name: "ByteProperty",
                outer: Some("core_package"),
                number: 0,
            },
            ReplayObject {
                id: "world_class",
                class: "meta_class",
                name: "World",
                outer: Some("engine_package"),
                number: 0,
            },
            ReplayObject {
                id: "level_class",
                class: "meta_class",
                name: "Level",
                outer: Some("engine_package"),
                number: 0,
            },
            ReplayObject {
                id: "actor_class",
                class: "meta_class",
                name: "Actor",
                outer: Some("engine_package"),
                number: 0,
            },
            ReplayObject {
                id: "scene_component_class",
                class: "meta_class",
                name: "SceneComponent",
                outer: Some("engine_package"),
                number: 0,
            },
            ReplayObject {
                id: "game_instance_class",
                class: "meta_class",
                name: "GameInstance",
                outer: Some("engine_package"),
                number: 0,
            },
            ReplayObject {
                id: "local_player_class",
                class: "meta_class",
                name: "LocalPlayer",
                outer: Some("engine_package"),
                number: 0,
            },
            ReplayObject {
                id: "player_controller_class",
                class: "meta_class",
                name: "PlayerController",
                outer: Some("engine_package"),
                number: 0,
            },
            ReplayObject {
                id: "vector_struct",
                class: "script_struct_class",
                name: "Vector",
                outer: Some("core_package"),
                number: 0,
            },
            ReplayObject {
                id: "quat_struct",
                class: "script_struct_class",
                name: "Quat",
                outer: Some("core_package"),
                number: 0,
            },
            ReplayObject {
                id: "transform_struct",
                class: "script_struct_class",
                name: "Transform",
                outer: Some("core_package"),
                number: 0,
            },
            ReplayObject {
                id: "world",
                class: "world_class",
                name: "TestMap",
                outer: Some("engine_package"),
                number: 0,
            },
            ReplayObject {
                id: "level",
                class: "level_class",
                name: "TestMap",
                outer: Some("world"),
                number: 0,
            },
            ReplayObject {
                id: "game_instance",
                class: "game_instance_class",
                name: "TestMap",
                outer: Some("world"),
                number: 0,
            },
            ReplayObject {
                id: "local_player_one",
                class: "local_player_class",
                name: "TestMap",
                outer: Some("game_instance"),
                number: 0,
            },
            ReplayObject {
                id: "local_player_two",
                class: "local_player_class",
                name: "TestMap",
                outer: Some("game_instance"),
                number: 0,
            },
            ReplayObject {
                id: "controller_one",
                class: "player_controller_class",
                name: "TestMap",
                outer: Some("local_player_one"),
                number: 0,
            },
            ReplayObject {
                id: "controller_two",
                class: "player_controller_class",
                name: "TestMap",
                outer: Some("local_player_two"),
                number: 0,
            },
            ReplayObject {
                id: "actor_one",
                class: "actor_class",
                name: "TestMap",
                outer: Some("level"),
                number: 0,
            },
            ReplayObject {
                id: "actor_two",
                class: "actor_class",
                name: "TestMap",
                outer: Some("level"),
                number: 0,
            },
            ReplayObject {
                id: "component_one",
                class: "scene_component_class",
                name: "TestMap",
                outer: Some("actor_one"),
                number: 0,
            },
            ReplayObject {
                id: "component_two",
                class: "scene_component_class",
                name: "TestMap",
                outer: Some("actor_two"),
                number: 0,
            },
            ReplayObject {
                id: "world_current_level",
                class: "object_property_class",
                name: "CurrentLevel",
                outer: Some("world_class"),
                number: 0,
            },
            ReplayObject {
                id: "level_actor_container",
                class: "byte_property_class",
                name: "ActorContainer",
                outer: Some("level_class"),
                number: 0,
            },
            ReplayObject {
                id: "actor_root_component",
                class: "object_property_class",
                name: "RootComponent",
                outer: Some("actor_class"),
                number: 0,
            },
            ReplayObject {
                id: "component_relative_location",
                class: "struct_property_class",
                name: "RelativeLocation",
                outer: Some("scene_component_class"),
                number: 0,
            },
            ReplayObject {
                id: "transform_rotation",
                class: "struct_property_class",
                name: "Rotation",
                outer: Some("transform_struct"),
                number: 0,
            },
            ReplayObject {
                id: "transform_translation",
                class: "struct_property_class",
                name: "Translation",
                outer: Some("transform_struct"),
                number: 0,
            },
            ReplayObject {
                id: "transform_scale",
                class: "struct_property_class",
                name: "Scale3D",
                outer: Some("transform_struct"),
                number: 0,
            },
            ReplayObject {
                id: "world_settings_class",
                class: "meta_class",
                name: "WorldSettings",
                outer: Some("engine_package"),
                number: 0,
            },
            ReplayObject {
                id: "world_settings",
                class: "world_settings_class",
                name: "WorldSettings",
                outer: Some("level"),
                number: 0,
            },
        ];
        let addresses = objects
            .iter()
            .enumerate()
            .map(|(slot, object)| (object.id, 0x0000_4000_1000_0001 + (slot as u64) * 0x1000))
            .collect::<BTreeMap<_, _>>();

        let mut memory = FakeMemory::new();
        let gnames_root = 0x0000_5000_0000_0001;
        let gnames_chunks = 0x0000_5000_0001_0001;
        let gnames_chunk = 0x0000_5000_0002_0001;
        let actor_container = 0x0000_6100_0000_0001;
        let actor_elements = 0x0000_6100_0001_0001;
        let local_player_elements = 0x0000_6200_0000_0001;
        let default_xe = 0x0000_7000_0000_0001;
        let primary_xe = 0x0000_7000_0010_0001;
        let secondary_xe = 0x0000_7000_0020_0001;

        for (name, index) in &name_ids {
            write_name(
                &mut memory,
                gnames_chunk,
                *index,
                0x0000_5000_0010_0001 + u64::from(*index) * 0x1000,
                name,
            );
        }
        let filler_entry = 0x0000_5000_0010_0001 + u64::from(name_ids["Dummy"]) * 0x1000;
        for index in 0..64u32 {
            let address = gnames_chunk + u64::from(index) * 8;
            if memory.read_bytes(address, 8).is_err() {
                memory.write_u64(address, filler_entry);
            }
        }
        memory.write_u64(gnames_chunk + 64 * 8, 0);
        memory.write_u64(gnames_chunks, gnames_chunk);
        memory.write_u64(gnames_chunks + 8, 0);
        memory.write_u64(gnames_root + 0x10, gnames_chunks ^ PRIMARY_XE_MASK);
        memory.write_u32(gnames_root + 0x20, 64);
        memory.write_u32(gnames_root + 0x24, 1);

        for (slot, object) in objects.iter().enumerate() {
            write_object(
                &mut memory,
                addresses[object.id],
                slot,
                addresses[object.class],
                name_ids[object.name],
                object.outer.map(|outer| addresses[outer]).unwrap_or(0),
                object.number,
            );
        }

        let aggregates = [
            "meta_class",
            "package_class",
            "script_struct_class",
            "object_property_class",
            "struct_property_class",
            "byte_property_class",
            "world_class",
            "level_class",
            "actor_class",
            "scene_component_class",
            "game_instance_class",
            "local_player_class",
            "player_controller_class",
        ];
        for aggregate in aggregates {
            set_aggregate(&mut memory, addresses[aggregate], 0xC0, 8, 0);
        }
        set_aggregate(
            &mut memory,
            addresses["world_settings_class"],
            0xC0,
            8,
            addresses["actor_class"],
        );
        set_aggregate(&mut memory, addresses["vector_struct"], 12, 4, 0);
        set_aggregate(&mut memory, addresses["quat_struct"], 16, 4, 0);
        set_aggregate(&mut memory, addresses["transform_struct"], 44, 4, 0);

        set_property(
            &mut memory,
            addresses["world_current_level"],
            8,
            0xA0,
            addresses["level_class"],
        );
        set_property(&mut memory, addresses["level_actor_container"], 8, 0xA0, 0);
        set_property(
            &mut memory,
            addresses["actor_root_component"],
            8,
            0xA0,
            addresses["scene_component_class"],
        );
        set_property(
            &mut memory,
            addresses["component_relative_location"],
            12,
            COMPONENT_RELATIVE_LOCATION_OFFSET as u32,
            addresses["vector_struct"],
        );
        set_property(
            &mut memory,
            addresses["transform_rotation"],
            16,
            0,
            addresses["quat_struct"],
        );
        set_property(
            &mut memory,
            addresses["transform_translation"],
            12,
            16,
            addresses["vector_struct"],
        );
        set_property(
            &mut memory,
            addresses["transform_scale"],
            12,
            28,
            addresses["vector_struct"],
        );
        link_properties(
            &mut memory,
            addresses["world_class"],
            &[addresses["world_current_level"]],
        );
        link_properties(
            &mut memory,
            addresses["level_class"],
            &[addresses["level_actor_container"]],
        );
        link_properties(
            &mut memory,
            addresses["actor_class"],
            &[addresses["actor_root_component"]],
        );
        link_properties(
            &mut memory,
            addresses["scene_component_class"],
            &[addresses["component_relative_location"]],
        );
        link_properties(
            &mut memory,
            addresses["transform_struct"],
            &[
                addresses["transform_rotation"],
                addresses["transform_translation"],
                addresses["transform_scale"],
            ],
        );

        memory.write_u64(addresses["world"] + 0xA0, addresses["level"]);
        memory.write_u64(addresses["world"] + 0xB0, addresses["game_instance"]);
        memory.write_u64(addresses["level"] + 0xA0, actor_container);
        memory.write_u64(actor_container, actor_elements);
        memory.write_u32(actor_container + 8, 3);
        memory.write_u32(actor_container + 12, 3);
        memory.write_u64(actor_elements, addresses["world_settings"]);
        memory.write_u64(actor_elements + 8, addresses["actor_one"]);
        memory.write_u64(actor_elements + 16, addresses["actor_two"]);
        memory.write_u64(addresses["game_instance"] + 0xA0, local_player_elements);
        memory.write_u32(addresses["game_instance"] + 0xA8, 2);
        memory.write_u32(addresses["game_instance"] + 0xAC, 2);
        memory.write_u64(local_player_elements, addresses["local_player_one"]);
        memory.write_u64(local_player_elements + 8, addresses["local_player_two"]);
        memory.write_u64(
            addresses["local_player_one"] + 0xA0,
            addresses["controller_one"],
        );
        memory.write_u64(
            addresses["local_player_two"] + 0xA0,
            addresses["controller_two"],
        );
        memory.write_u64(
            addresses["actor_one"] + 0xA0,
            addresses["component_one"] ^ DEFAULT_XE_MASK,
        );
        memory.write_u64(
            addresses["actor_two"] + 0xA0,
            addresses["component_two"] ^ DEFAULT_XE_MASK,
        );

        for (component, location) in [
            (addresses["component_one"], [10.0, 20.0, 30.0]),
            (addresses["component_two"], [40.0, 50.0, 60.0]),
        ] {
            memory.write(component, &[0; COMPONENT_SIZE]);
            memory.write(
                component + UOBJECT_INTERNAL_INDEX as u64,
                &(if component == addresses["component_one"] {
                    28u32
                } else {
                    29u32
                })
                .to_le_bytes(),
            );
            memory.write(
                component + UOBJECT_CLASS as u64,
                &pointer_encode(addresses["scene_component_class"]).to_le_bytes(),
            );
            memory.write(
                component + UOBJECT_NAME_INDEX as u64,
                &name_index_encode(name_ids["TestMap"]).to_le_bytes(),
            );
            memory.write(component + UOBJECT_NAME_NUMBER as u64, &0u32.to_le_bytes());
            let owner = if component == addresses["component_one"] {
                addresses["actor_one"]
            } else {
                addresses["actor_two"]
            };
            memory.write(
                component + UOBJECT_OUTER as u64,
                &pointer_encode(owner).to_le_bytes(),
            );
            memory.write(
                component + COMPONENT_TRANSFORM_OFFSET as u64,
                &0f32.to_le_bytes(),
            );
            memory.write(
                component + COMPONENT_TRANSFORM_OFFSET as u64 + 4,
                &0f32.to_le_bytes(),
            );
            memory.write(
                component + COMPONENT_TRANSFORM_OFFSET as u64 + 8,
                &0f32.to_le_bytes(),
            );
            memory.write(
                component + COMPONENT_TRANSFORM_OFFSET as u64 + 12,
                &1f32.to_le_bytes(),
            );
            write_vec3(
                &mut memory,
                component + COMPONENT_TRANSLATION_OFFSET as u64,
                location,
            );
            write_vec3(
                &mut memory,
                component + COMPONENT_TRANSFORM_OFFSET as u64 + 28,
                [1.0, 1.0, 1.0],
            );
            write_vec3(
                &mut memory,
                component + COMPONENT_RELATIVE_LOCATION_OFFSET as u64,
                location,
            );
            write_vec3(
                &mut memory,
                component + COMPONENT_VELOCITY_OFFSET as u64,
                [100.0, 0.0, 0.0],
            );
        }

        memory.write(GOBJECTS_ARRAY, &vec![0; objects.len() * 0x18]);
        memory.write(GOBJECTS_DECOY_ARRAY, &vec![0; objects.len() * 0x18]);
        for (slot, object) in objects.iter().enumerate() {
            memory.write_u64(GOBJECTS_ARRAY + slot as u64 * 0x18, addresses[object.id]);
        }

        memory.write(default_xe, &xe_shellcode(false, DEFAULT_XE_MASK));
        memory.write(primary_xe, &xe_shellcode(true, PRIMARY_XE_MASK));
        memory.write(secondary_xe, &xe_shellcode(true, SECONDARY_XE_MASK));

        let mut writable = vec![0; 0x800];
        let write_data_u64 = |bytes: &mut [u8], rva: u32, value: u64| {
            bytes[rva as usize..rva as usize + 8].copy_from_slice(&value.to_le_bytes());
        };
        write_data_u64(&mut writable, XE_STORAGE_RVA, default_xe);
        write_data_u64(&mut writable, XE_KEYED_STORAGE_RVA, primary_xe);
        write_data_u64(&mut writable, XE_SECONDARY_STORAGE_RVA, secondary_xe);
        write_data_u64(&mut writable, XE_ALIAS_STORAGE_RVA, default_xe);
        let gnames_first_root_step = 0x0000_0006_1000;
        let gnames_second_root_step = 0x0000_0006_2000;
        memory.write_u64(
            gnames_first_root_step,
            gnames_second_root_step ^ PRIMARY_XE_MASK,
        );
        memory.write_u64(gnames_second_root_step, gnames_root ^ PRIMARY_XE_MASK);
        write_data_u64(
            &mut writable,
            GNAMES_STORAGE_RVA,
            gnames_first_root_step ^ PRIMARY_XE_MASK,
        );
        writable[GOBJECTS_COUNT_RVA as usize..GOBJECTS_COUNT_RVA as usize + 4]
            .copy_from_slice(&(objects.len() as u32).to_le_bytes());
        write_data_u64(
            &mut writable,
            GOBJECTS_STORAGE_RVA,
            GOBJECTS_ARRAY ^ PRIMARY_XE_MASK,
        );
        write_data_u64(
            &mut writable,
            GOBJECTS_DECOY_STORAGE_RVA,
            GOBJECTS_DECOY_ARRAY ^ PRIMARY_XE_MASK,
        );
        write_data_u64(
            &mut writable,
            GWORLD_STORAGE_RVA,
            addresses["world"] ^ DEFAULT_XE_MASK,
        );
        memory.write(REPLAY_MODULE_BASE, &writable);

        let xe_site = 0x1000;
        let xe_alias_site = 0x1080;
        let gnames_site = 0x1100;
        let gnames_accessor_site = 0x1180;
        let gobjects_array_site = 0x1200;
        let gobjects_decoy_site = 0x1280;
        let gobjects_count_site = 0x1300;
        let uobject_site = 0x1400;
        let reflection_site = 0x1700;
        let gworld_site = 0x1B00;
        let keyed_site = 0x1C00;
        let mut uobject = write_rip_instruction([0x48, 0x8B, 0x1D], uobject_site, XE_STORAGE_RVA);
        uobject.push(0xCC);
        uobject.extend(word_mix(0, 1, NAME_INDEX_XOR_KEY));
        uobject.extend(word_mix(1, 2, NAME_NUMBER_XOR_KEY));
        uobject.extend(pointer_mix());
        uobject.push(0xC3);
        let mut reflection =
            write_rip_instruction([0x48, 0x8B, 0x35], reflection_site, XE_STORAGE_RVA);
        reflection.push(0x90);
        for offset in [
            UFIELD_NEXT,
            USTRUCT_CHILDREN,
            USTRUCT_CHILD_PROPERTIES,
            USTRUCT_PROPERTIES_SIZE,
            USTRUCT_MIN_ALIGNMENT,
            USTRUCT_SUPER,
            UPROPERTY_ARRAY_DIM,
            UPROPERTY_ELEMENT_SIZE,
            UPROPERTY_FLAGS,
            UPROPERTY_OFFSET,
            UPROPERTY_TYPE_DATA,
            UPROPERTY_TYPE_DATA_2,
            0x80,
            0x81,
            0x82,
            0x88,
            0x90,
            0x94,
        ] {
            reflection.extend([0x48, 0x8B, 0x81]);
            reflection.extend((offset as u32).to_le_bytes());
        }
        reflection.push(0xC3);
        let mut keyed = vec![0xB9];
        keyed.extend(0x41A7_002Du32.to_le_bytes());
        keyed.extend(write_rip_instruction(
            [0x48, 0x8B, 0x05],
            keyed_site + 5,
            XE_KEYED_STORAGE_RVA,
        ));
        keyed.extend([0xFF, 0xD0, 0xC3]);
        let mut module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 0x1234_5678,
                image_size: REPLAY_IMAGE_SIZE,
            },
            sections: vec![
                ExecutableSection {
                    name: ".xe".into(),
                    rva: xe_site,
                    bytes: xe_consumer(xe_site, XE_STORAGE_RVA, 0x90),
                },
                ExecutableSection {
                    name: ".xe-alias".into(),
                    rva: xe_alias_site,
                    bytes: xe_consumer(xe_alias_site, XE_ALIAS_STORAGE_RVA, 0x91),
                },
                ExecutableSection {
                    name: ".gnames".into(),
                    rva: gnames_site,
                    bytes: gnames_consumer(gnames_site, gnames_accessor_site),
                },
                ExecutableSection {
                    name: ".gnames-accessor".into(),
                    rva: gnames_accessor_site,
                    bytes: gnames_accessor(gnames_accessor_site),
                },
                ExecutableSection {
                    name: ".gobjects-array".into(),
                    rva: gobjects_array_site,
                    bytes: {
                        let mut bytes = write_rip_instruction(
                            [0x48, 0x8B, 0x15],
                            gobjects_array_site,
                            GOBJECTS_STORAGE_RVA,
                        );
                        bytes.extend([0xAA, 0xC3]);
                        bytes
                    },
                },
                ExecutableSection {
                    name: ".gobjects-count".into(),
                    rva: gobjects_count_site,
                    bytes: {
                        let mut bytes = write_rip_instruction(
                            [0x4C, 0x8B, 0x05],
                            gobjects_count_site,
                            GOBJECTS_COUNT_RVA,
                        );
                        bytes.extend([0xF8, 0xC3]);
                        bytes
                    },
                },
                ExecutableSection {
                    name: ".gobjects-decoy".into(),
                    rva: gobjects_decoy_site,
                    bytes: {
                        let mut bytes = write_rip_instruction(
                            [0x48, 0x8B, 0x0D],
                            gobjects_decoy_site,
                            GOBJECTS_DECOY_STORAGE_RVA,
                        );
                        bytes.extend([0xAB, 0xC3]);
                        bytes
                    },
                },
                ExecutableSection {
                    name: ".uobject".into(),
                    rva: uobject_site,
                    bytes: uobject,
                },
                ExecutableSection {
                    name: ".reflection".into(),
                    rva: reflection_site,
                    bytes: reflection,
                },
                ExecutableSection {
                    name: ".gworld".into(),
                    rva: gworld_site,
                    bytes: {
                        let mut bytes = write_rip_instruction(
                            [0x48, 0x89, 0x05],
                            gworld_site,
                            GWORLD_STORAGE_RVA,
                        );
                        bytes.extend([0x90, 0xC3]);
                        bytes
                    },
                },
                ExecutableSection {
                    name: ".keyed".into(),
                    rva: keyed_site,
                    bytes: keyed,
                },
            ],
            writable_sections: vec![WritableSection {
                name: ".data".into(),
                rva: 0,
                bytes: writable,
            }],
        };
        module.sections.sort_by_key(|section| section.rva);

        let catalog = PatternCatalog {
            schema_version: crate::pattern_catalog::PATTERN_CATALOG_SCHEMA_VERSION,
            patterns: vec![
                catalog_entry(
                    "xe",
                    PatternTargetKind::XeDecrypt,
                    "48 83 3D ?? ?? ?? ?? 00 48 8B 0D ?? ?? ?? ?? 75 ?? 48 8B 05 ?? ?? ?? ?? 48 8B D1 B9 ?? ?? ?? ?? FF D0 48 8B D0 90",
                    PatternDecoderKind::XeDecryptStorageV1,
                ),
                catalog_entry(
                    "xe-alias",
                    PatternTargetKind::XeDecrypt,
                    "48 83 3D ?? ?? ?? ?? 00 48 8B 0D ?? ?? ?? ?? 75 ?? 48 8B 05 ?? ?? ?? ?? 48 8B D1 B9 ?? ?? ?? ?? FF D0 48 8B D0 91",
                    PatternDecoderKind::XeDecryptStorageV1,
                ),
                catalog_entry(
                    "gnames",
                    PatternTargetKind::GNames,
                    "E8 ?? ?? ?? ?? 48 8B 08 48 83 3D ?? ?? ?? ?? 00 75 ?? 48 8B D1 B9 ?? ?? ?? ?? 48 8B 05 ?? ?? ?? ?? FF D0 ?? 8B ??",
                    PatternDecoderKind::GNamesUnrealNamesAccessorV1,
                ),
                catalog_entry(
                    "gobjects-array",
                    PatternTargetKind::GObjects,
                    "48 8B 15 ?? ?? ?? ?? AA",
                    PatternDecoderKind::GObjectsStorageV1,
                ),
                catalog_entry(
                    "gobjects-count",
                    PatternTargetKind::GObjects,
                    "4C 8B 05 ?? ?? ?? ?? F8",
                    PatternDecoderKind::GObjectsStorageV1,
                ),
                catalog_entry(
                    "gobjects-decoy",
                    PatternTargetKind::GObjects,
                    "48 8B 0D ?? ?? ?? ?? AB",
                    PatternDecoderKind::GObjectsStorageV1,
                ),
                catalog_entry(
                    "uobject",
                    PatternTargetKind::UObjectLayout,
                    "48 8B 1D ?? ?? ?? ?? CC",
                    PatternDecoderKind::UObjectLayoutV1,
                ),
                catalog_entry(
                    "reflection",
                    PatternTargetKind::ReflectionLayout,
                    "48 8B 35 ?? ?? ?? ?? 90",
                    PatternDecoderKind::ReflectionLayoutV1,
                ),
                catalog_entry(
                    "gworld",
                    PatternTargetKind::GWorld,
                    "48 89 05 ?? ?? ?? ?? 90",
                    PatternDecoderKind::GWorldDirectStoreV1,
                ),
                catalog_entry(
                    "projectile-warning",
                    PatternTargetKind::ProjectileWarning,
                    "80 BF 28 06 00 00 00",
                    PatternDecoderKind::ProjectileWarningV1,
                ),
                catalog_entry(
                    "last-update-velocity",
                    PatternTargetKind::LastUpdateVelocity,
                    "F3 0F 58 87 E0 03 00 00",
                    PatternDecoderKind::LastUpdateVelocityV1,
                ),
                catalog_entry(
                    "item-definition",
                    PatternTargetKind::ItemDefinition,
                    "48 8B 81 ?? ?? ?? ?? 48 85 C0 74 0C 80 78 1F 01 75 06",
                    PatternDecoderKind::ItemDefinitionV1,
                ),
            ],
        }
        .validate()
        .expect("closed replay catalog");

        CurrentSchemaReplay {
            module,
            catalog,
            memory: TemporalReplayMemory {
                base: memory,
                component_addresses: [addresses["component_one"], addresses["component_two"]]
                    .into_iter()
                    .collect(),
                component_reads: Mutex::new(BTreeMap::new()),
                velocity_epoch_started: Mutex::new(None),
                registry_reads: AtomicUsize::new(0),
                read_limit_by_start: BTreeMap::new(),
            },
        }
    }

    #[test]
    fn eager_runtime_capture_publishes_component_transform_records_and_target() {
        let replay = current_schema_replay();
        let result = LiveCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            CaptureRequest::eager_runtime(),
            "component-transform-replay".into(),
            MemoryTuning::new(Some(1), Some(1), Some(16)).unwrap(),
        )
        .capture()
        .unwrap();

        let capture = LiveRuntimeCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            result.capture.snapshot,
            &result.runtime_handoff,
        )
        .capture_for_publication()
        .unwrap();

        for id in [
            RuntimeOffsetId::ComponentToWorld,
            RuntimeOffsetId::RootComponentTranslation,
        ] {
            let record = capture
                .snapshot
                .runtime_discoveries
                .iter()
                .find(|record| record.id == id)
                .unwrap_or_else(|| panic!("missing eager runtime record {id:?}"));
            assert!(
                matches!(record.outcome, DiscoveryOutcome::Unique { .. }),
                "{id:?} was not accepted: {:?}",
                record.outcome
            );
        }
        let target = capture
            .snapshot
            .runtime_target_outcomes
            .iter()
            .find(|outcome| outcome.target == RuntimeDiscoveryTargetId::ComponentTransform)
            .expect("Component Transform target outcome");
        assert!(matches!(target.outcome, DiscoveryOutcome::Unique { .. }));
    }

    #[test]
    fn refresh_revalidates_the_retained_world_cohort_without_another_registry_walk() {
        let replay = current_schema_replay();
        let mut result = LiveCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            CaptureRequest::eager_runtime(),
            "retained-world-refresh-replay".into(),
            MemoryTuning::new(Some(1), Some(1), Some(16)).unwrap(),
        )
        .capture()
        .unwrap();
        let baseline = result.capture.snapshot;
        replay.memory.registry_reads.store(0, Ordering::Relaxed);
        let refresh_id =
            crate::sdk_snapshot::RuntimeRefreshId::new("runtime-refresh-retained-world-success")
                .unwrap();
        let mut events = Vec::new();
        let refreshed = LiveRuntimeCapture::new_with_refresh_id(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            baseline.clone(),
            &result.runtime_handoff,
            refresh_id.clone(),
        )
        .capture_for_refresh(
            &mut |event| events.push(event),
            &crate::runtime_catalog_refresh::RuntimeRefreshCancellation::default(),
        )
        .unwrap();
        assert_eq!(
            refreshed.snapshot.runtime_refresh_id.as_ref(),
            Some(&refresh_id)
        );
        assert!(events.iter().any(|event| {
            event.item
                == crate::runtime_catalog_refresh::RuntimeRefreshItem::Stage(
                    crate::runtime_catalog_refresh::RuntimeRefreshStage::ValidatingObjectSnapshot,
                )
        }));
        assert_eq!(
            replay.memory.registry_reads.load(Ordering::Relaxed),
            0,
            "bounded retained-object validation must not repeat the GObjects Walk"
        );

        let world_class = result
            .runtime_handoff
            .objects
            .objects
            .iter()
            .find(|object| {
                result.runtime_handoff.objects.full_name(object) == "/Script/Engine.World"
            })
            .unwrap()
            .addr;
        let retained_world = result
            .runtime_handoff
            .objects
            .objects
            .iter_mut()
            .find(|object| object.class_ptr == world_class)
            .unwrap();
        retained_world.outer_ptr ^= 0x1000;
        let error = LiveRuntimeCapture::new_with_refresh_id(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            baseline,
            &result.runtime_handoff,
            crate::sdk_snapshot::RuntimeRefreshId::new("runtime-refresh-retained-world-stale")
                .unwrap(),
        )
        .capture_for_refresh(
            &mut |_| {},
            &crate::runtime_catalog_refresh::RuntimeRefreshCancellation::default(),
        )
        .unwrap_err();
        assert!(
            format!("{error:#}").contains("retained Object Snapshot"),
            "{error:#}"
        );
        assert!(format!("{error:#}").contains("complete SDK recapture"));
    }

    #[test]
    fn temporal_wait_acknowledges_cancellation_at_a_bounded_checkpoint() {
        let request = CaptureRequest::eager_runtime();
        let cancellation = crate::runtime_catalog_refresh::RuntimeRefreshCancellation::default();
        let trigger = cancellation.clone();
        let worker = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(10));
            trigger.request();
        });
        let mut events = Vec::new();
        let mut emit = |event| events.push(event);
        let mut progress = RuntimeCaptureProgress::new(&request, &mut emit, &cancellation);
        let started = std::time::Instant::now();
        let error = progress
            .cooperative_wait(std::time::Duration::from_secs(1))
            .unwrap_err();
        drop(progress);
        worker.join().unwrap();
        assert!(started.elapsed() < std::time::Duration::from_millis(500));
        assert!(error.to_string().contains("safe checkpoint"));
        assert!(events.iter().any(|event| {
            event.item
                == crate::runtime_catalog_refresh::RuntimeRefreshItem::Stage(
                    crate::runtime_catalog_refresh::RuntimeRefreshStage::Detaching,
                )
                && event.status == crate::runtime_catalog_refresh::RuntimeRefreshStatus::Cancelling
        }));
    }

    #[test]
    fn current_schema_replay_crosses_sdk_json_then_same_attachment_runtime_gate() {
        let replay = current_schema_replay();
        let mut result = LiveCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            CaptureRequest::first_milestone()
                .requesting(crate::capture_profile::OptionalCapability::BoneArray)
                .requesting(crate::capture_profile::OptionalCapability::TrajectoryGravityZ),
            "current-schema-replay".into(),
            MemoryTuning::new(Some(1), Some(1), Some(16)).unwrap(),
        )
        .capture()
        .unwrap_or_else(|error| panic!("current-schema LiveCapture replay failed: {error:#}"));

        result.capture.snapshot.verify().unwrap();
        assert!(
            result.capture.snapshot.runtime_discoveries.is_empty(),
            "the first attachment emits declarations before runtime discovery"
        );
        let decrypt = result
            .capture
            .snapshot
            .bootstrap_discoveries
            .iter()
            .find_map(|record| match record {
                crate::sdk_snapshot::BootstrapDiscoveryRecord::Decrypt(evidence) => Some(evidence),
                _ => None,
            })
            .expect("the replay retains XeDecrypt evidence");
        assert_eq!(decrypt.accounting.examined, 2);
        let crate::sdk_snapshot::DiscoveryOutcome::Unique { value } = &decrypt.outcome else {
            panic!("equivalent XeDecrypt storage aliases must produce one unique outcome");
        };
        assert_eq!(value.routine_storage_rva, XE_STORAGE_RVA);
        assert_eq!(
            value.routine_storage_aliases,
            vec![XE_STORAGE_RVA, XE_ALIAS_STORAGE_RVA]
        );
        assert!(decrypt.anchors.iter().any(|anchor| {
            matches!(
                anchor,
                crate::sdk_snapshot::SemanticAnchor::RuntimeValueInvariant { description }
                    if description.contains("2 viable XeDecrypt storage target(s) normalized to 1 routine identity")
            )
        }));
        assert_eq!(result.summary.names_reported, 64);
        assert_eq!(result.summary.objects_reported, 39);
        assert_eq!(result.capture.snapshot.registry_walks.len(), 2);
        assert_eq!(
            result.capture.snapshot.registry_walks[0],
            crate::sdk_snapshot::RegistryWalkRecord {
                role: crate::sdk_snapshot::RegistryRole::GNames,
                completeness: crate::sdk_snapshot::RegistryTraversalCompleteness::CompleteWalk,
                accounting: crate::sdk_snapshot::RegistryWalkAccounting {
                    reported: result.summary.names_reported.try_into().unwrap(),
                    accounted: result.summary.names_reported.try_into().unwrap(),
                    accepted: result.summary.names_accepted.try_into().unwrap(),
                },
            }
        );
        assert_eq!(
            result.capture.snapshot.registry_walks[1],
            crate::sdk_snapshot::RegistryWalkRecord {
                role: crate::sdk_snapshot::RegistryRole::GObjects,
                completeness: crate::sdk_snapshot::RegistryTraversalCompleteness::CompleteWalk,
                accounting: crate::sdk_snapshot::RegistryWalkAccounting {
                    reported: result.summary.objects_reported.try_into().unwrap(),
                    accounted: result.summary.objects_reported.try_into().unwrap(),
                    accepted: result.summary.objects_accepted.try_into().unwrap(),
                },
            }
        );
        assert!(replay.memory.registry_reads.load(Ordering::Relaxed) > 0);
        assert_eq!(result.summary.reflection_omissions, 0);
        let engine = result
            .capture
            .snapshot
            .packages
            .get_mut("Engine")
            .expect("Engine replay package");
        // The replay deliberately leaves all three ownership roles
        // unreflected. UPlayer exists in the complete SDK hierarchy even
        // though the bounded GObjects sample contains only its LocalPlayer
        // subclass, matching the live nomination shape.
        let local_player_index = engine
            .classes
            .iter()
            .position(|aggregate| aggregate.name == "LocalPlayer")
            .unwrap();
        let mut player = engine.classes[local_player_index].clone();
        player.name = "Player".into();
        player.cpp_name = "UPlayer".into();
        player.super_cpp_name = None;
        player.super_size = 8;
        player.properties.clear();
        player.functions.clear();
        engine.classes[local_player_index].super_cpp_name = Some("UPlayer".into());
        engine.classes[local_player_index].super_size = player.size;
        engine.classes.push(player);
        result
            .capture
            .snapshot
            .populate_test_declaration_relationships();
        let local_player = crate::sdk_snapshot::SdkDeclarationIdentity::Aggregate(
            crate::sdk_snapshot::AggregateIdentity {
                package: "Engine".into(),
                owner_kind: crate::sdk_snapshot::AggregateKind::Class,
                owner: "LocalPlayer".into(),
            },
        );
        result.capture.snapshot.replace_relationships(
            &local_player,
            crate::sdk_snapshot::SdkDeclarationRelationshipKind::Extends,
            vec![crate::sdk_snapshot::SdkDeclarationRelationship::resolved(
                crate::sdk_snapshot::SdkDeclarationRelationshipKind::Extends,
                local_player.clone(),
                crate::sdk_snapshot::SdkDeclarationIdentity::Aggregate(
                    crate::sdk_snapshot::AggregateIdentity {
                        package: "Engine".into(),
                        owner_kind: crate::sdk_snapshot::AggregateKind::Class,
                        owner: "Player".into(),
                    },
                ),
            )],
        );
        result.capture.snapshot.verify().unwrap();
        let root = std::env::temp_dir().join(format!(
            "dumper_full_semantic_replay_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let destination = root.join("published");
        let staging = crate::managed_publication::StagingDirectory::create(&destination).unwrap();
        let stage = staging.path();
        let stage_index = stage.join("sdk-index.json");
        result
            .capture
            .snapshot
            .emit_with_registries(
                crate::sdk_snapshot::RequestedOutputs {
                    cpp_directory: Some(stage.to_path_buf()),
                    index_path: Some(stage_index),
                },
                Some(&result.capture.registries),
                &crate::canonical_names::ValidatedCanonicalCatalog::empty_for(
                    &result.capture.snapshot,
                ),
            )
            .unwrap();
        result.loot_item_evidence.write_to_directory(stage).unwrap();
        crate::managed_publication::promote_sdk(stage, &destination, false).unwrap();
        let detached_index = destination.join("sdk-index.json");
        let detached_json = std::fs::read_to_string(&detached_index).unwrap();
        assert!(detached_json.contains("\"registry_layout\": \"chunked_name_entry_array\""));
        assert!(detached_json.contains("\"completeness\": \"complete_walk\""));
        assert!(!detached_json.contains("world_address"));
        assert!(!detached_json.contains("live_address"));
        let detached = crate::sdk_snapshot::SdkSnapshot::load(&detached_index).unwrap();
        assert_eq!(
            detached.registry_walks,
            result.capture.snapshot.registry_walks
        );
        replay.memory.registry_reads.store(0, Ordering::Relaxed);
        let snapshot = LiveRuntimeCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            detached,
            &result.runtime_handoff,
        )
        .capture()
        .unwrap_or_else(|error| panic!("current-schema eager runtime capture failed: {error:#}"));
        assert_eq!(
            replay.memory.registry_reads.load(Ordering::Relaxed),
            0,
            "the eager runtime phase must not repeat the GObjects walk"
        );
        assert!(snapshot.runtime_discoveries.iter().all(|record| {
            matches!(
                record.outcome,
                DiscoveryOutcome::Unique { .. } | DiscoveryOutcome::Unsupported { .. }
            )
        }));
        snapshot.write_index(&stage.join("sdk-index.json")).unwrap();
        let fixed_catalog = crate::runtime_publication::resolve_catalog(&snapshot)
            .expect("fixed current-capture Core Offset Catalog");
        assert!(
            fixed_catalog.runtime_enrichment.is_some(),
            "primary semantic replay must close complete Runtime Enrichment"
        );
        assert_eq!(
            fixed_catalog.provenance.uworld.representation,
            crate::runtime_publication::DetachedRepresentation::StorageRva
        );
        assert_eq!(
            fixed_catalog.provenance.uworld.coordinate,
            Some(crate::sdk_snapshot::CoordinateKind::StorageRva)
        );
        assert_eq!(
            fixed_catalog.provenance.uworld.authority,
            crate::runtime_publication::AuthorityKind::RuntimeSemantic
        );
        assert_eq!(
            fixed_catalog.provenance.gnames.value.registry_role,
            crate::sdk_snapshot::RegistryRole::GNames
        );
        assert_eq!(
            fixed_catalog.provenance.gnames.value.registry_layout,
            crate::sdk_snapshot::NameRegistryLayout::ChunkedNameEntryArray
        );
        assert_eq!(
            fixed_catalog.provenance.gobjects.value.registry_role,
            crate::sdk_snapshot::RegistryRole::GObjects
        );
        assert_eq!(
            fixed_catalog.provenance.gobjects.value.registry_instance,
            crate::sdk_snapshot::ObjectRegistryInstance::GUObjectArray
        );
        assert_eq!(
            fixed_catalog.provenance.gobjects.value.registry_layout,
            crate::sdk_snapshot::ObjectRegistryLayout::FUObjectArray
        );
        assert_eq!(
            fixed_catalog
                .provenance
                .gobjects
                .value
                .item_layout
                .concrete_layout,
            crate::sdk_snapshot::ObjectRegistryItemLayout::FUObjectItem
        );
        let gworld = snapshot
            .runtime_discoveries
            .iter()
            .find(|record| record.id == crate::sdk_snapshot::RuntimeOffsetId::GWorld)
            .expect("accepted GWorld Storage discovery");
        let crate::sdk_snapshot::DiscoveryOutcome::Unique {
            value: crate::sdk_snapshot::RuntimeDiscoveryValue::StorageRva { rva },
        } = &gworld.outcome
        else {
            panic!("GWorld must publish one Storage RVA");
        };
        assert_eq!(fixed_catalog.provenance.uworld.value.0, *rva);
        assert!(matches!(
            fixed_catalog
                .runtime_enrichment
                .as_ref()
                .unwrap()
                .uworld
                .location,
            crate::runtime_publication::PublishedPathLocation::StorageRva(value)
                if value.0 == *rva
        ));
        assert_eq!(
            fixed_catalog
                .runtime_enrichment
                .as_ref()
                .unwrap()
                .uworld
                .transition,
            crate::runtime_publication::PublishedTransitionKind::ModuleStorage
        );
        assert_eq!(
            fixed_catalog
                .provenance
                .xenuine_decrypt
                .provenance
                .xe_callable_family
                .as_ref()
                .unwrap()
                .routine_storage_aliases,
            vec![
                crate::runtime_publication::HexU32(XE_STORAGE_RVA),
                crate::runtime_publication::HexU32(XE_ALIAS_STORAGE_RVA),
            ]
        );
        crate::runtime_publication::generate_artifacts(&snapshot, stage, false).unwrap();
        crate::managed_publication::promote_runtime_complete(stage, &destination).unwrap();
        for relative in [
            "DUMP",
            "NamesDump.txt",
            "ObjectsDump.txt",
            "sdk-index.json",
            "offsets.rs",
            "offsets-provenance.json",
            "offsets-discovery-report.json",
        ] {
            assert!(destination.join(relative).exists(), "missing {relative}");
        }
        let enriched_index = std::fs::read_to_string(destination.join("sdk-index.json")).unwrap();
        assert!(enriched_index.contains("\"pointer_decoding\""));
        assert!(!enriched_index.contains("world_address"));
        assert!(!enriched_index.contains("live_address"));
        let core_rust = std::fs::read_to_string(destination.join("offsets.rs")).unwrap();
        for symbol in [
            "XENUINE_DECRYPT",
            "UWORLD",
            "GNAMES",
            "CHUNK_SIZE",
            "GOBJECTS",
        ] {
            assert_eq!(
                core_rust.matches(&format!("pub const {symbol}:")).count(),
                1,
                "generated Core catalog must contain exactly one {symbol}"
            );
        }
        assert!(core_rust.contains("registry_layout: NameRegistryLayout::ChunkedNameEntryArray"));
        assert!(core_rust.contains("registry_instance: ObjectRegistryInstance::GUObjectArray"));
        assert!(core_rust.contains("concrete_layout: ObjectRegistryItemLayout::FUObjectItem"));
        assert!(core_rust.contains("pub const UWORLD: StorageRva = StorageRva { value:"));
        assert!(core_rust.contains("authority: AuthorityKind::RuntimeSemantic"));
        assert!(core_rust.contains("authority: AuthorityKind::BootstrapSemantic"));
        assert!(core_rust.contains("PathLocation::StorageRva"));

        let generated = crate::offset_generator::resolve_catalog(
            &snapshot,
            &crate::offset_generator::SelectionManifest::default(),
        )
        .expect("detached generation from a verified live capture");
        let rendered = crate::offset_generator::render_rust(&generated).unwrap();
        assert!(rendered.contains("DecryptNameIndex"));
        assert!(rendered.contains("DecryptNameNumber"));
        assert!(!rendered.contains("OBJECT_ID_2"));
        assert!(generated.functions.iter().any(|function| {
            function.input_role == crate::offset_generator::FNameDecoderRole::Index
        }));
        assert!(generated.functions.iter().any(|function| {
            function.input_role == crate::offset_generator::FNameDecoderRole::Number
        }));
        drop(staging);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn current_schema_replay_accepts_bounded_xedecrypt_routine_reads() {
        let mut replay = current_schema_replay();
        for storage_rva in [
            XE_STORAGE_RVA,
            XE_KEYED_STORAGE_RVA,
            XE_SECONDARY_STORAGE_RVA,
        ] {
            let routine = replay
                .memory
                .read_u64(REPLAY_MODULE_BASE + u64::from(storage_rva))
                .expect("replay routine storage is readable");
            replay
                .memory
                .read_limit_by_start
                .insert(routine, routine + 64);
        }

        let result = LiveCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            CaptureRequest::first_milestone(),
            "bounded-xe-routine-replay".into(),
            MemoryTuning::new(Some(1), Some(1), Some(16)).unwrap(),
        )
        .capture()
        .expect("bounded readable XeDecrypt routines must complete live capture");

        assert_eq!(result.summary.names_reported, 64);
        assert_eq!(result.summary.objects_reported, 39);
    }

    #[test]
    fn eager_runtime_rejects_module_and_capture_provenance_mismatches() {
        let replay = current_schema_replay();
        let result = LiveCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            CaptureRequest::first_milestone(),
            "module-mismatch-replay".into(),
            MemoryTuning::default(),
        )
        .capture()
        .unwrap();
        let mut wrong_module = replay.module.clone();
        wrong_module.identity.timestamp ^= 1;
        let error = LiveRuntimeCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &wrong_module,
            &replay.catalog,
            result.capture.snapshot,
            &result.runtime_handoff,
        )
        .capture()
        .expect_err("a different module identity must invalidate retained object addresses");
        assert!(error.to_string().contains("does not match SDK build"));

        let replay = current_schema_replay();
        let mut result = LiveCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            CaptureRequest::first_milestone(),
            "provenance-mismatch-replay".into(),
            MemoryTuning::default(),
        )
        .capture()
        .unwrap();
        result.runtime_handoff.provenance.capture_id =
            crate::sdk_snapshot::CaptureId::new("different-capture").unwrap();
        let error = LiveRuntimeCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            result.capture.snapshot,
            &result.runtime_handoff,
        )
        .capture()
        .expect_err("a different capture provenance must fail before runtime discovery");
        assert!(error.to_string().contains("different root capture"));
    }

    #[test]
    fn eager_runtime_preserves_typed_gworld_failure_accounting() {
        let mut replay = current_schema_replay();
        let result = LiveCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            CaptureRequest::first_milestone(),
            "missing-gworld-replay".into(),
            MemoryTuning::default(),
        )
        .capture()
        .unwrap();
        let writable = replay
            .module
            .writable_sections
            .iter_mut()
            .find(|section| {
                GWORLD_STORAGE_RVA >= section.rva
                    && GWORLD_STORAGE_RVA + 8 <= section.rva + section.bytes.len() as u32
            })
            .expect("GWorld replay storage section");
        let offset = (GWORLD_STORAGE_RVA - writable.rva) as usize;
        writable.bytes[offset..offset + 8].fill(0);

        let error = LiveRuntimeCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            result.capture.snapshot,
            &result.runtime_handoff,
        )
        .capture()
        .expect_err("a GWorld store without a retained World must fail with typed evidence");
        let failure = error
            .downcast_ref::<RuntimeCaptureFailure>()
            .expect("runtime failure snapshot is retained");
        failure
            .snapshot()
            .verify()
            .expect("typed GWorld omission remains internally valid diagnostic evidence");
        let gworld = failure
            .snapshot()
            .runtime_discoveries
            .iter()
            .find(|record| record.id == RuntimeOffsetId::GWorld)
            .expect("typed GWorld failure record");
        assert!(matches!(gworld.outcome, DiscoveryOutcome::Missing { .. }));
        assert_eq!(gworld.accounting.examined, 1);
        assert_eq!(gworld.accounting.viable, 0);
        assert_eq!(gworld.accounting.accepted, 0);
    }

    #[test]
    fn publication_mode_retains_incomplete_gworld_and_blocked_enrichment_for_reporting() {
        let mut replay = current_schema_replay();
        let result = LiveCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            CaptureRequest::first_milestone(),
            "reported-missing-gworld-replay".into(),
            MemoryTuning::default(),
        )
        .capture()
        .unwrap();
        let writable = replay
            .module
            .writable_sections
            .iter_mut()
            .find(|section| {
                GWORLD_STORAGE_RVA >= section.rva
                    && GWORLD_STORAGE_RVA + 8 <= section.rva + section.bytes.len() as u32
            })
            .unwrap();
        let offset = (GWORLD_STORAGE_RVA - writable.rva) as usize;
        writable.bytes[offset..offset + 8].fill(0);

        let capture = LiveRuntimeCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            result.capture.snapshot,
            &result.runtime_handoff,
        )
        .capture_for_publication()
        .expect("publication mode retains diagnostic outcomes");
        let snapshot = &capture.snapshot;
        snapshot.verify().unwrap();
        assert!(matches!(
            snapshot
                .runtime_discoveries
                .iter()
                .find(|record| record.id == RuntimeOffsetId::GWorld)
                .unwrap()
                .outcome,
            DiscoveryOutcome::Missing { .. }
        ));
        for id in [
            RuntimeOffsetId::ActorsArray,
            RuntimeOffsetId::GameInstance,
            RuntimeOffsetId::LocalPlayers,
            RuntimeOffsetId::PlayerController,
        ] {
            assert!(matches!(
                snapshot
                    .runtime_discoveries
                    .iter()
                    .find(|record| record.id == id)
                    .unwrap()
                    .outcome,
                DiscoveryOutcome::Unsupported { .. }
            ));
        }
        assert!(snapshot.runtime_target_outcomes.iter().all(|outcome| {
            outcome.blocked_by == vec![RuntimeTargetBlocker::Discovery(RuntimeOffsetId::GWorld)]
        }));
        let report = crate::runtime_publication::discovery_report_with_candidates(
            snapshot,
            false,
            &capture.debug_candidates,
        );
        assert!(!report.core_complete);
        assert!(!report.runtime_enrichment_complete);
        let normal_gworld = report
            .detectors
            .iter()
            .find(|detector| detector.discovery == "runtime::GWorld")
            .unwrap();
        assert!(normal_gworld.debug_candidates.is_none());
        assert!(
            normal_gworld
                .rejection_summary
                .as_deref()
                .is_some_and(|summary| summary.contains("candidate(s):"))
        );
        for discovery in [
            "bootstrap::Decrypt",
            "bootstrap::GNames",
            "bootstrap::GObjects",
        ] {
            assert!(
                report
                    .detectors
                    .iter()
                    .find(|detector| detector.discovery == discovery)
                    .unwrap()
                    .debug_candidates
                    .is_none(),
                "normal report exposed {discovery} candidate detail"
            );
        }
        let debug_report = crate::runtime_publication::discovery_report_with_candidates(
            snapshot,
            true,
            &capture.debug_candidates,
        );
        for discovery in [
            "bootstrap::Decrypt",
            "bootstrap::GNames",
            "bootstrap::GObjects",
        ] {
            let candidates = debug_report
                .detectors
                .iter()
                .find(|detector| detector.discovery == discovery)
                .unwrap()
                .debug_candidates
                .as_ref()
                .unwrap();
            assert!(
                !candidates.is_empty(),
                "debug report omitted {discovery} candidates"
            );
            assert!(candidates.iter().any(|candidate| {
                candidate.accepted
                    && candidate
                        .steps
                        .iter()
                        .any(|step| !step.raw_values.is_empty() && !step.selected_values.is_empty())
            }));
        }
        let candidates = debug_report
            .detectors
            .iter()
            .find(|detector| detector.discovery == "runtime::GWorld")
            .unwrap()
            .debug_candidates
            .as_ref()
            .unwrap();
        assert!(!candidates.is_empty());
        assert!(candidates.iter().all(|candidate| {
            candidate
                .steps
                .iter()
                .any(|step| !step.raw_values.is_empty() && !step.xe_decoded_values.is_empty())
                && !candidate.accepted
                && !candidate.rejection_predicates.is_empty()
        }));
        let debug_json = serde_json::to_string(&debug_report).unwrap();
        assert!(debug_json.contains("\"raw_values\":[\"0x0\"]"));
        assert!(debug_json.contains("\"xe_decoded_values\":[\"0x"));
    }

    #[test]
    fn eager_runtime_preserves_ambiguous_gworld_candidate_accounting() {
        let mut replay = current_schema_replay();
        let second_storage = GWORLD_STORAGE_RVA + 8;
        let writable = replay
            .module
            .writable_sections
            .iter_mut()
            .find(|section| {
                second_storage >= section.rva
                    && second_storage + 8 <= section.rva + section.bytes.len() as u32
            })
            .expect("second GWorld replay storage");
        let first_offset = (GWORLD_STORAGE_RVA - writable.rva) as usize;
        let second_offset = (second_storage - writable.rva) as usize;
        let world = writable.bytes[first_offset..first_offset + 8].to_vec();
        writable.bytes[second_offset..second_offset + 8].copy_from_slice(&world);
        let second_site = 0x1B80;
        let mut second_store =
            write_rip_instruction([0x48, 0x89, 0x05], second_site, second_storage);
        second_store.push(0x90);
        replay.module.sections.push(ExecutableSection {
            name: ".gworld-second".into(),
            rva: second_site,
            bytes: second_store,
        });
        replay.catalog = crate::pattern_catalog::PatternCatalog {
            schema_version: crate::pattern_catalog::PATTERN_CATALOG_SCHEMA_VERSION,
            patterns: replay
                .catalog
                .entries()
                .iter()
                .cloned()
                .map(|mut entry| {
                    if entry.id == "gworld" {
                        entry.max_matches = 2;
                    }
                    entry
                })
                .collect(),
        }
        .validate()
        .expect("two-site GWorld replay catalog");

        let result = LiveCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            CaptureRequest::first_milestone(),
            "ambiguous-gworld-replay".into(),
            MemoryTuning::default(),
        )
        .capture()
        .unwrap();
        let error = LiveRuntimeCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            result.capture.snapshot,
            &result.runtime_handoff,
        )
        .capture()
        .expect_err("two authorized GWorld stores must fail with typed ambiguity");
        let failure = error
            .downcast_ref::<RuntimeCaptureFailure>()
            .expect("runtime ambiguity snapshot is retained");
        let gworld = failure
            .snapshot()
            .runtime_discoveries
            .iter()
            .find(|record| record.id == RuntimeOffsetId::GWorld)
            .expect("typed ambiguous GWorld record");
        assert!(matches!(gworld.outcome, DiscoveryOutcome::Ambiguous { .. }));
        assert_eq!(gworld.accounting.examined, 2);
        assert_eq!(gworld.accounting.viable, 2);
        assert_eq!(gworld.accounting.accepted, 0);
    }

    #[test]
    fn current_schema_replay_ignores_untyped_reflection_member_prefixes() {
        let mut replay = current_schema_replay();
        let reflection = replay
            .module
            .sections
            .iter_mut()
            .find(|section| section.name == ".reflection")
            .expect("reflection replay section");
        let mut unrelated_member_loads = vec![0x48, 0x8B, 0x81];
        unrelated_member_loads.extend(0x8u32.to_le_bytes());
        reflection.bytes.splice(8..8, unrelated_member_loads);

        let result = LiveCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            CaptureRequest::first_milestone(),
            "untyped-reflection-prefix-replay".into(),
            MemoryTuning::new(Some(1), Some(1), Some(16)).unwrap(),
        )
        .capture()
        .expect("unrelated member loads must not replace the coherent reflection grammar");

        assert!(
            !result.capture.snapshot.packages.is_empty(),
            "coherent reflection roles must still produce SDK packages"
        );
    }

    #[test]
    fn current_schema_replay_collapses_runtime_equivalent_gobjects_key_recipes() {
        let mut replay = current_schema_replay();
        let keyed_alias_site = 0x1D00;
        let mut keyed_alias = vec![0xB9];
        keyed_alias.extend(0xC0DE_CAFEu32.to_le_bytes());
        keyed_alias.extend(write_rip_instruction(
            [0x48, 0x8B, 0x05],
            keyed_alias_site + 5,
            XE_KEYED_STORAGE_RVA,
        ));
        keyed_alias.extend([0xFF, 0xD0, 0xC3]);
        replay.module.sections.push(ExecutableSection {
            name: ".keyed-alias".into(),
            rva: keyed_alias_site,
            bytes: keyed_alias,
        });
        replay.module.sections.sort_by_key(|section| section.rva);

        let result = LiveCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            CaptureRequest::first_milestone(),
            "equivalent-gobjects-key-replay".into(),
            MemoryTuning::new(Some(1), Some(1), Some(16)).unwrap(),
        )
        .capture()
        .expect("runtime-equivalent GObjects key recipes must collapse before tuple uniqueness");

        assert_eq!(result.summary.objects_reported, 39);
    }

    #[test]
    fn current_schema_replay_rejects_readable_non_registry_uobject_roles() {
        let mut replay = current_schema_replay();
        let native_decoy = 0x0000_7200_0000_0001;
        let native_metaclass_decoy = 0x0000_7200_0001_0001;
        replay.memory.base.write(native_decoy, &[0; 0x40]);
        replay.memory.base.write(native_metaclass_decoy, &[0; 0x40]);
        replay
            .memory
            .base
            .write_u64(native_decoy + 0x10, pointer_encode(native_metaclass_decoy));

        let count = replay
            .memory
            .base
            .read_u32(REPLAY_MODULE_BASE + u64::from(GOBJECTS_COUNT_RVA))
            .unwrap();
        for slot in 0..count {
            let object = replay
                .memory
                .base
                .read_u64(GOBJECTS_ARRAY + u64::from(slot) * 0x18)
                .unwrap();
            replay
                .memory
                .base
                .write_u64(object + 0x10, pointer_encode(native_decoy));
        }

        let result = LiveCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            CaptureRequest::first_milestone(),
            "non-registry-uobject-role-replay".into(),
            MemoryTuning::new(Some(1), Some(1), Some(16)).unwrap(),
        )
        .capture()
        .expect("readable native pointers must not impersonate Class or Outer roles");

        assert_eq!(result.summary.objects_reported, 39);
    }

    #[test]
    fn current_schema_replay_accepts_zero_only_fname_number_cohort() {
        let mut replay = current_schema_replay();
        let count = replay
            .memory
            .base
            .read_u32(REPLAY_MODULE_BASE + u64::from(GOBJECTS_COUNT_RVA))
            .unwrap();
        for slot in 0..count {
            let object = replay
                .memory
                .base
                .read_u64(GOBJECTS_ARRAY + u64::from(slot) * 0x18)
                .unwrap();
            replay
                .memory
                .base
                .write_u32(object + UOBJECT_NAME_NUMBER as u64, name_number_encode(0));
        }

        let result = LiveCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            CaptureRequest::first_milestone(),
            "zero-only-fname-number-replay".into(),
            MemoryTuning::new(Some(1), Some(1), Some(16)).unwrap(),
        )
        .capture()
        .expect("an instruction-derived zero-only FName number must remain viable");

        assert_eq!(result.summary.objects_reported, 39);
    }

    #[test]
    fn current_schema_replay_rejects_two_complete_gobjects_semantic_tuples() {
        let mut replay = current_schema_replay();
        let count = replay
            .memory
            .base
            .read_u32(REPLAY_MODULE_BASE + u64::from(GOBJECTS_COUNT_RVA))
            .unwrap();
        for slot in 0..count {
            let item_offset = u64::from(slot) * 0x18;
            let object = replay
                .memory
                .base
                .read_u64(GOBJECTS_ARRAY + item_offset)
                .unwrap();
            replay
                .memory
                .base
                .write_u64(GOBJECTS_DECOY_ARRAY + item_offset, object);
        }

        let error = LiveCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            CaptureRequest::first_milestone(),
            "ambiguous-gobjects-replay".into(),
            MemoryTuning::new(Some(1), Some(1), Some(16)).unwrap(),
        )
        .capture()
        .expect_err("two complete GObjects identities must remain ambiguous");

        assert!(
            format!("{error:#}")
                .contains("catalog-authorized GObjects/UObject locator produced 2 distinct complete semantic tuples"),
            "unexpected error: {error:#}"
        );
    }

    #[test]
    fn current_schema_replay_rejects_distinct_xedecrypt_routine_identities() {
        let mut replay = current_schema_replay();
        let distinct_default_xe = 0x0000_7000_0030_0001;
        replay.memory.base.write(
            distinct_default_xe,
            &xe_shellcode(false, DEFAULT_XE_MASK ^ 2),
        );
        replay.memory.base.write_u64(
            REPLAY_MODULE_BASE + u64::from(XE_ALIAS_STORAGE_RVA),
            distinct_default_xe,
        );

        let error = LiveCapture::new(
            &replay.memory,
            REPLAY_MODULE_BASE,
            &replay.module,
            &replay.catalog,
            CaptureRequest::first_milestone(),
            "distinct-xe-replay".into(),
            MemoryTuning::new(Some(1), Some(1), Some(16)).unwrap(),
        )
        .capture()
        .expect_err("distinct viable XeDecrypt routines must remain ambiguous");

        assert!(
            format!("{error:#}")
                .contains("2 distinct semantically viable recipes; no catalog order tie-break")
        );
    }
}
