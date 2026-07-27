use crate::decrypt::PointerDecrypt;
use crate::memory::{MemoryReader, MemoryTuning};
use crate::names::{GNames, NameWalkStatus};
use crate::objects::{GObjects, ObjectWalkStatus};
#[cfg(test)]
use crate::sdk_snapshot::{
    CandidateAccounting, CaptureResult, DiscoveryOutcome, RuntimeDiscoveryRecord,
    RuntimeDiscoveryValue, RuntimeOffsetId, RuntimePathEdge, RuntimePathLocation,
    RuntimePathRecipe, RuntimePathRole, RuntimePointerRecipe, RuntimeTransitionKind,
    SemanticAnchor, ValidationEvidence, ValidationPredicate,
};
use anyhow::Context;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TraversalSummary {
    pub configured_gnames_chunk_size: u32,
    pub names_reported: usize,
    pub names_accepted: usize,
    pub names_empty: usize,
    pub names_invalid: usize,
    pub names_invalid_mapping: usize,
    pub names_non_resident: usize,
    pub names_partial: usize,
    pub names_mapping_changed: usize,
    pub names_transport_failed: usize,
    pub names_unreadable: usize,
    pub names_undecodable: usize,
    pub objects_reported: usize,
    pub objects_accepted: usize,
    pub objects_empty: usize,
    pub objects_invalid: usize,
    pub objects_invalid_mapping: usize,
    pub objects_non_resident: usize,
    pub objects_partial: usize,
    pub objects_mapping_changed: usize,
    pub objects_transport_failed: usize,
    pub objects_unreadable: usize,
    pub objects_undecodable: usize,
    pub reflection_omissions: usize,
}

#[cfg(test)]
#[derive(Debug)]
pub struct SinglePassResult {
    pub capture: CaptureResult,
    pub summary: TraversalSummary,
}

/// Retained state after exactly one complete GNames Walk. Its ownership of the
/// name cache prevents a later detector from re-reading the registry.
pub struct CompletedGNamesStage {
    pub(crate) provenance: crate::sdk_snapshot::SdkProvenance,
    pub(crate) decrypt_recipe: crate::bootstrap_discovery::DiscoveredDecrypt,
    pub(crate) gnames_recipe: crate::bootstrap_discovery::DiscoveredGNames,
    pub(crate) bootstrap_records: Vec<crate::sdk_snapshot::BootstrapDiscoveryRecord>,
    pub(crate) names: GNames,
    pub(crate) summary: TraversalSummary,
}

/// Retained state after the dependency-ordered single GObjects Walk. Reflection
/// layout discovery consumes this snapshot; it must not start another registry
/// traversal to obtain class or struct semantics.
#[allow(dead_code)]
pub struct CompletedGObjectsStage {
    pub(crate) provenance: crate::sdk_snapshot::SdkProvenance,
    pub(crate) decrypt_recipe: crate::bootstrap_discovery::DiscoveredDecrypt,
    pub(crate) gnames_recipe: crate::bootstrap_discovery::DiscoveredGNames,
    pub(crate) gobjects_recipe: crate::bootstrap_discovery::DiscoveredGObjects,
    pub(crate) layout: crate::engine::Ue4Layout,
    pub(crate) bootstrap_records: Vec<crate::sdk_snapshot::BootstrapDiscoveryRecord>,
    pub(crate) names: GNames,
    pub(crate) objects: crate::objects::ObjectSnapshot,
    pub(crate) summary: TraversalSummary,
}

/// Retained state after reflection ABI/layout selection.  It still owns the
/// original complete GNames and GObjects snapshots; no downstream code can
/// construct this stage without consuming the preceding typestates.
pub(crate) struct CompletedReflectionStage {
    pub(crate) provenance: crate::sdk_snapshot::SdkProvenance,
    pub(crate) decrypt_recipe: crate::bootstrap_discovery::DiscoveredDecrypt,
    pub(crate) gnames_recipe: crate::bootstrap_discovery::DiscoveredGNames,
    pub(crate) gobjects_recipe: crate::bootstrap_discovery::DiscoveredGObjects,
    pub(crate) layout: crate::engine::Ue4Layout,
    pub(crate) property_offset_program:
        Option<crate::reflection_layout::DecodedPropertyOffsetProgram>,
    pub(crate) bootstrap_records: Vec<crate::sdk_snapshot::BootstrapDiscoveryRecord>,
    pub(crate) names: GNames,
    pub(crate) objects: crate::objects::ObjectSnapshot,
    pub(crate) summary: TraversalSummary,
}

pub fn complete_gnames_stage<M, D>(
    memory: &M,
    decrypt: &D,
    module_base: u64,
    bootstrap: crate::bootstrap_discovery::PreGNamesBootstrap,
    tuning: MemoryTuning,
    safety: crate::capture_profile::CaptureSafetyPolicy,
) -> anyhow::Result<CompletedGNamesStage>
where
    M: MemoryReader,
    D: PointerDecrypt,
{
    let (provenance, decrypt_recipe, gnames_recipe, bootstrap_records) = bootstrap.into_parts();
    crate::sdk_snapshot::validate_pre_gnames_bootstrap(&provenance, &bootstrap_records)
        .context("validate pre-GNames bootstrap evidence before consuming the GNames recipe")?;
    let names = GNames::initialize_from_discovery_with_policy(
        memory,
        decrypt,
        module_base,
        &gnames_recipe,
        safety,
    )
    .context("initialize GNames from accepted pre-walk semantic evidence")?;
    let entries = names
        .walk(memory, decrypt, tuning.walk_batch_slots)
        .context("complete the single GNames Walk before GObjects/UObject discovery")?;
    let mut summary = TraversalSummary {
        configured_gnames_chunk_size: gnames_recipe.chunk_size,
        ..TraversalSummary::default()
    };
    summary.record_names(&entries);
    summary.require_usable_names(&entries)?;
    Ok(CompletedGNamesStage {
        provenance,
        decrypt_recipe,
        gnames_recipe,
        bootstrap_records,
        names,
        summary,
    })
}

pub(crate) fn complete_gobjects_stage<M, D>(
    memory: &M,
    decrypt: &D,
    module_base: u64,
    completed_names: CompletedGNamesStage,
    tuple: crate::bootstrap_discovery::SemanticUObjectTuple,
    tuning: MemoryTuning,
    safety: crate::capture_profile::CaptureSafetyPolicy,
) -> anyhow::Result<CompletedGObjectsStage>
where
    M: MemoryReader,
    D: PointerDecrypt,
{
    let CompletedGNamesStage {
        provenance,
        decrypt_recipe,
        gnames_recipe,
        mut bootstrap_records,
        names,
        mut summary,
    } = completed_names;
    let [gobjects_record, uobject_record] = tuple.accepted_records(&provenance, &names);
    bootstrap_records.extend([gobjects_record, uobject_record]);
    crate::sdk_snapshot::validate_pre_gobjects_bootstrap(&provenance, &bootstrap_records)
        .context("validate GObjects/UObject evidence before consuming the accepted tuple")?;
    let gobjects_recipe = tuple.gobjects.clone();
    let item_layout = tuple.item_layout;
    let layout = tuple.layout;
    let objects = GObjects::initialize_from_discovery_with_policy(
        memory,
        decrypt,
        module_base,
        &gobjects_recipe,
        safety,
    )
    .context("initialize GObjects from the accepted semantic tuple")?;
    let snapshot = objects
        .snapshot_windowed(
            memory,
            decrypt,
            &names,
            &item_layout,
            &layout,
            tuning.walk_batch_slots,
        )
        .context("complete the single GObjects Walk before reflection-layout discovery")?;
    summary.record_objects(&snapshot.entries);
    summary.require_usable_objects(&snapshot.entries)?;
    Ok(CompletedGObjectsStage {
        provenance,
        decrypt_recipe,
        gnames_recipe,
        gobjects_recipe,
        layout,
        bootstrap_records,
        names,
        objects: snapshot,
        summary,
    })
}

/// Reflection layout selection is the final pre-capture stage. Its detector is
/// intentionally kept after the retained GObjects snapshot so it can validate
/// class/struct/property identities without another registry walk.
pub(crate) fn complete_reflection_layout_stage<M: MemoryReader>(
    memory: &M,
    module_base: u64,
    captured_module: &crate::bootstrap::CapturedModule,
    catalog: &crate::pattern_catalog::DecodedPatternCatalog,
    completed: CompletedGObjectsStage,
) -> anyhow::Result<CompletedReflectionStage> {
    let fname_name_index_offset = if completed.layout.uobject_decrypt.name_index_high {
        4
    } else {
        0
    };
    let selected = crate::reflection_layout::select_from_catalog_with_runtime_module(
        memory,
        captured_module,
        module_base,
        catalog,
        &completed.names,
        &completed.objects,
        fname_name_index_offset,
    )
    .context("select one complete reflection ABI/layout from retained snapshots")?;
    let crate::reflection_layout::SelectedReflectionLayout {
        value,
        accounting,
        anchors,
        validations,
        property_offset_program,
    } = selected;
    let mut layout = completed.layout.clone();
    layout.ufield_next = u64::from(value.ufield_next);
    layout.ustruct_children = u64::from(value.ustruct_children);
    layout.ustruct_child_properties = u64::from(value.ustruct_child_properties);
    layout.ustruct_properties_size = u64::from(value.ustruct_properties_size);
    layout.ustruct_min_alignment = u64::from(value.ustruct_min_alignment);
    layout.ustruct_super = u64::from(value.ustruct_super);
    layout.uproperty_array_dim = u64::from(value.uproperty_array_dim);
    layout.uproperty_element_size = u64::from(value.uproperty_element_size);
    layout.uproperty_flags = u64::from(value.uproperty_flags);
    layout.uproperty_offset = u64::from(value.property_offset_storage);
    layout.uproperty_offset_encoding = value.property_offset_encoding;
    layout.uproperty_type_data = u64::from(value.uproperty_type_data);
    layout.uproperty_type_data_2 = u64::from(value.uproperty_type_data_2);
    layout.bool_byte_offset = u64::from(value.bool_byte_offset);
    layout.bool_byte_mask = u64::from(value.bool_byte_mask);
    layout.bool_field_mask = u64::from(value.bool_field_mask);
    layout.uenum_names = u64::from(value.uenum_names);
    layout.uenum_name_index = u64::from(value.uenum_name_index);
    layout.ufunction_flags = u64::from(value.ufunction_flags);

    // The GObjects walk intentionally happens before reflection selection, so
    // its object records cannot know the selected UField/FField next-member
    // displacement yet.  Refresh just that member over the already retained
    // object identities.  This is not a registry walk: it neither touches the
    // GObjects array nor discovers additional objects, and it keeps later
    // declaration traversal anchored to the same snapshot.
    let mut objects = completed.objects;
    refresh_retained_field_links(memory, &mut objects, layout.ufield_next)
        .context("refresh retained reflection field links from the selected layout")?;

    let mut bootstrap_records = completed.bootstrap_records;
    bootstrap_records.push(
        crate::sdk_snapshot::BootstrapDiscoveryRecord::ReflectionLayout(
            crate::sdk_snapshot::ReflectionLayoutEvidence {
                outcome: crate::sdk_snapshot::DiscoveryOutcome::Unique { value },
                build: completed.provenance.build.clone(),
                capture_id: completed.provenance.capture_id.clone(),
                accounting,
                anchors,
                validations,
                dependencies: vec![
                    crate::sdk_snapshot::DiscoveryDependency {
                        discovery: crate::sdk_snapshot::DiscoveryReference::Bootstrap(
                            crate::sdk_snapshot::BootstrapDiscoveryId::GObjects,
                        ),
                        build: completed.provenance.build.clone(),
                        capture_id: completed.provenance.capture_id.clone(),
                    },
                    crate::sdk_snapshot::DiscoveryDependency {
                        discovery: crate::sdk_snapshot::DiscoveryReference::Bootstrap(
                            crate::sdk_snapshot::BootstrapDiscoveryId::UObjectLayout,
                        ),
                        build: completed.provenance.build.clone(),
                        capture_id: completed.provenance.capture_id.clone(),
                    },
                ],
            },
        ),
    );
    crate::sdk_snapshot::validate_preconsumption_bootstrap(
        &completed.provenance,
        &bootstrap_records,
    )
    .context("validate retained bootstrap and selected reflection evidence")?;
    Ok(CompletedReflectionStage {
        provenance: completed.provenance,
        decrypt_recipe: completed.decrypt_recipe,
        gnames_recipe: completed.gnames_recipe,
        gobjects_recipe: completed.gobjects_recipe,
        layout,
        property_offset_program,
        bootstrap_records,
        names: completed.names,
        objects,
        summary: completed.summary,
    })
}

fn refresh_retained_field_links(
    memory: &impl MemoryReader,
    objects: &mut crate::objects::ObjectSnapshot,
    field_next_offset: u64,
) -> anyhow::Result<()> {
    for object in &mut objects.objects {
        let address = object.addr.checked_add(field_next_offset).with_context(|| {
            format!(
                "selected reflection next-link address overflowed at 0x{:016X} + 0x{field_next_offset:X}",
                object.addr
            )
        })?;
        object.field_next = memory.read_u64(address).with_context(|| {
            format!(
                "read selected reflection next-link at 0x{:016X} + 0x{field_next_offset:X}",
                object.addr
            )
        })?;
    }
    Ok(())
}

impl TraversalSummary {
    fn record_names(&mut self, entries: &[crate::names::NameWalkEntry]) {
        self.names_reported = entries.len();
        for entry in entries {
            match entry.status {
                NameWalkStatus::Accepted => self.names_accepted += 1,
                NameWalkStatus::Empty => self.names_empty += 1,
                NameWalkStatus::InvalidPointer => self.names_invalid += 1,
                NameWalkStatus::InvalidMapping => self.names_invalid_mapping += 1,
                NameWalkStatus::NonResident => self.names_non_resident += 1,
                NameWalkStatus::PartialRead => self.names_partial += 1,
                NameWalkStatus::MappingChanged => self.names_mapping_changed += 1,
                NameWalkStatus::TransportFailed => self.names_transport_failed += 1,
                NameWalkStatus::Unreadable => self.names_unreadable += 1,
                NameWalkStatus::Undecodable => self.names_undecodable += 1,
            }
        }
    }

    fn record_objects(&mut self, entries: &[crate::objects::ObjectWalkEntry]) {
        self.objects_reported = entries.len();
        for entry in entries {
            match entry.status {
                ObjectWalkStatus::Accepted => self.objects_accepted += 1,
                ObjectWalkStatus::VisitedEmpty => self.objects_empty += 1,
                ObjectWalkStatus::InvalidPointer => self.objects_invalid += 1,
                ObjectWalkStatus::InvalidMapping => self.objects_invalid_mapping += 1,
                ObjectWalkStatus::NonResident => self.objects_non_resident += 1,
                ObjectWalkStatus::PartialRead => self.objects_partial += 1,
                ObjectWalkStatus::MappingChanged => self.objects_mapping_changed += 1,
                ObjectWalkStatus::TransportFailed => self.objects_transport_failed += 1,
                ObjectWalkStatus::ReadFailed => self.objects_unreadable += 1,
                ObjectWalkStatus::DecodeFailed
                | ObjectWalkStatus::ItemDecodeFailed
                | ObjectWalkStatus::SlotUnstable => self.objects_undecodable += 1,
            }
        }
    }

    fn require_usable_names(&self, entries: &[crate::names::NameWalkEntry]) -> anyhow::Result<()> {
        if self.names_reported > 0 && self.names_accepted == 0 {
            let evidence = entries
                .iter()
                .filter(|entry| {
                    matches!(
                        entry.status,
                        NameWalkStatus::InvalidMapping
                            | NameWalkStatus::NonResident
                            | NameWalkStatus::PartialRead
                            | NameWalkStatus::MappingChanged
                            | NameWalkStatus::TransportFailed
                            | NameWalkStatus::Unreadable
                    )
                })
                .take(3)
                .map(|entry| {
                    format!(
                        "name ID {}: {}",
                        entry.index,
                        entry.detail.as_deref().unwrap_or("unreadable")
                    )
                })
                .collect::<Vec<_>>();
            anyhow::bail!(
                "unusable GNames Walk: registry reported {} elements but accepted none (empty={}, invalid-pointer={}, invalid-mapping={}, non-resident={}, partial={}, mapping-changed={}, transport-failed={}, unreadable={}, undecodable={}); read evidence: {}; SDK Snapshot capture and artifact generation were not started",
                self.names_reported,
                self.names_empty,
                self.names_invalid,
                self.names_invalid_mapping,
                self.names_non_resident,
                self.names_partial,
                self.names_mapping_changed,
                self.names_transport_failed,
                self.names_unreadable,
                self.names_undecodable,
                if evidence.is_empty() {
                    "none".into()
                } else {
                    evidence.join(" | ")
                },
            );
        }
        Ok(())
    }

    fn require_usable_objects(
        &self,
        entries: &[crate::objects::ObjectWalkEntry],
    ) -> anyhow::Result<()> {
        if self.objects_reported > 0 && self.objects_accepted == 0 {
            let evidence = entries
                .iter()
                .filter(|entry| {
                    matches!(
                        entry.status,
                        ObjectWalkStatus::InvalidMapping
                            | ObjectWalkStatus::NonResident
                            | ObjectWalkStatus::PartialRead
                            | ObjectWalkStatus::MappingChanged
                            | ObjectWalkStatus::TransportFailed
                            | ObjectWalkStatus::ReadFailed
                    )
                })
                .take(3)
                .map(|entry| {
                    format!(
                        "slot {}: {}",
                        entry.slot,
                        entry.detail.as_deref().unwrap_or("unreadable")
                    )
                })
                .collect::<Vec<_>>();
            anyhow::bail!(
                "unusable GObjects Walk: registry reported {} slots but accepted none (empty={}, invalid-pointer={}, invalid-mapping={}, non-resident={}, partial={}, mapping-changed={}, transport-failed={}, unreadable={}, undecodable={}); read evidence: {}; SDK Snapshot capture and artifact generation were not started; GNames summary: reported={}, accepted={}, empty={}, invalid-pointer={}, invalid-mapping={}, non-resident={}, partial={}, mapping-changed={}, transport-failed={}, unreadable={}, undecodable={}",
                self.objects_reported,
                self.objects_empty,
                self.objects_invalid,
                self.objects_invalid_mapping,
                self.objects_non_resident,
                self.objects_partial,
                self.objects_mapping_changed,
                self.objects_transport_failed,
                self.objects_unreadable,
                self.objects_undecodable,
                if evidence.is_empty() {
                    "none".into()
                } else {
                    evidence.join(" | ")
                },
                self.names_reported,
                self.names_accepted,
                self.names_empty,
                self.names_invalid,
                self.names_invalid_mapping,
                self.names_non_resident,
                self.names_partial,
                self.names_mapping_changed,
                self.names_transport_failed,
                self.names_unreadable,
                self.names_undecodable,
            );
        }
        Ok(())
    }
}

#[cfg(test)]
fn log_runtime_discovery(record: &RuntimeDiscoveryRecord) {
    tracing::info!(
        discovery = ?record.id,
        status = ?record.outcome.status(),
        examined = record.accounting.examined,
        viable = record.accounting.viable,
        accepted = record.accounting.accepted,
        "Runtime semantic discovery completed"
    );
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub fn capture_single_pass<M, D>(
    memory: &M,
    decrypt: &D,
    module_base: u64,
    bootstrap: crate::bootstrap_discovery::DiscoveredBootstrap,
    captured_module: Option<&crate::bootstrap::CapturedModule>,
    writable_sections: &[crate::bootstrap::WritableSection],
    tuning: MemoryTuning,
) -> anyhow::Result<SinglePassResult>
where
    M: MemoryReader,
    D: PointerDecrypt,
{
    bootstrap
        .validate()
        .context("validate all bootstrap evidence before consuming a discovered recipe")?;
    let (provenance, gnames, gobjects, layout, bootstrap_records) = bootstrap.into_capture_parts();
    let names = GNames::initialize_from_discovery(memory, decrypt, module_base, &gnames)
        .context("initialize GNames from the accepted discovered recipe")?;
    let gnames_evidence = names.initialization_evidence();
    tracing::debug!(
        root = format!("0x{:016X}", gnames_evidence.root_pointer),
        chunks = format!("0x{:016X}", gnames_evidence.chunks_pointer),
        dereferences = gnames_evidence.dereferences.len(),
        xe_decryptions = gnames_evidence.xe_decryptions.len(),
        "Captured reviewable authoritative GNames initialization evidence"
    );
    let objects = GObjects::initialize_from_discovery(memory, decrypt, module_base, &gobjects)
        .context("initialize GObjects from the accepted discovered recipe")?;

    let name_entries = names
        .walk(memory, decrypt, tuning.walk_batch_slots)
        .context("complete the single GNames Walk")?;
    let mut summary = TraversalSummary {
        configured_gnames_chunk_size: gnames.chunk_size,
        ..TraversalSummary::default()
    };
    summary.record_names(&name_entries);
    summary.require_usable_names(&name_entries)?;

    let object_snapshot = objects
        .snapshot_windowed(
            memory,
            decrypt,
            &names,
            &crate::engine::GObjectsItemLayout::raw(0x18, 0),
            &layout,
            tuning.walk_batch_slots,
        )
        .context("complete the single GObjects Walk")?;
    summary.record_objects(&object_snapshot.entries);
    summary.require_usable_objects(&object_snapshot.entries)?;

    let build = provenance.build.clone();
    let capture_id = provenance.capture_id.clone();
    let discovered_gworld = if writable_sections.is_empty() {
        None
    } else {
        let discovery = crate::gworld::discover(
            &object_snapshot,
            decrypt,
            writable_sections,
            captured_module,
        )
        .context("discover GWorld from decoded pattern and SDK-classified World instances")?;
        tracing::info!(
            rva = format!("0x{:08X}", discovery.rva),
            world_objects = discovery.world_object_count,
            "Discovered GWorld storage from the SDK GObjects Walk"
        );
        let record = RuntimeDiscoveryRecord {
            id: RuntimeOffsetId::GWorld,
            outcome: DiscoveryOutcome::Unique {
                value: RuntimeDiscoveryValue::ModuleRva { rva: discovery.rva },
            },
            build: build.clone(),
            capture_id: capture_id.clone(),
            accounting: CandidateAccounting {
                examined: discovery.candidates_examined,
                viable: 1,
                accepted: 1,
            },
            anchors: vec![
                SemanticAnchor::ExactClassName {
                    full_name: "/Script/Engine.World".into(),
                },
                SemanticAnchor::PatternCandidate {
                    pattern_id: crate::bootstrap::GWORLD_STORE_PATTERN_ID.into(),
                    raw_match_count: discovery.pattern_match_count,
                    decoded_target_count: discovery.decoded_pattern_target_count,
                },
                SemanticAnchor::RuntimeValueInvariant {
                    description: format!(
                        "decoded to one of {} exact live World instances",
                        discovery.world_object_count
                    ),
                },
            ],
            validations: vec![ValidationEvidence {
                predicate: ValidationPredicate::ExactClassMembership,
                sample_count: 1,
                passed_count: 1,
                detail: "selected writable storage decoded to an exact captured World instance"
                    .into(),
            }],
            dependencies: Vec::new(),
            path: Some(RuntimePathRecipe {
                edges: vec![RuntimePathEdge {
                    source: RuntimePathRole::Module,
                    destination: RuntimePathRole::World,
                    location: RuntimePathLocation::ModuleRva(discovery.rva),
                    pointer_recipe: RuntimePointerRecipe::CurrentInvocationXe,
                    transition: RuntimeTransitionKind::ModuleStorage,
                }],
                array: None,
            }),
        };
        Some((discovery, record))
    };

    tracing::info!("Capturing reflection declarations from retained registries");
    let mut capture =
        crate::sdk_dump::SdkGenerator::new(memory, decrypt, &names, &object_snapshot, &layout)
            .capture(provenance.clone())
            .context("capture reflection declarations from the retained registries")?;
    tracing::info!(
        packages = capture.snapshot.packages.len(),
        reflection_omissions = capture.diagnostics.len(),
        "Reflection declaration capture completed"
    );
    capture.snapshot.bootstrap_discoveries = bootstrap_records;
    for record in &capture.snapshot.bootstrap_discoveries {
        tracing::info!(
            discovery = ?record.id(),
            "Attaching bootstrap evidence accepted before registry consumption"
        );
    }
    if let Some((discovered_gworld, gworld_record)) = discovered_gworld {
        capture.snapshot.runtime_discoveries.push(gworld_record);

        tracing::info!("Discovering Actors array from retained runtime state");
        let actor_array = crate::runtime_offsets::discover_actor_array_from_world(
            memory,
            decrypt,
            &object_snapshot,
            &capture.snapshot,
            discovered_gworld.world_address,
        );
        log_runtime_discovery(&actor_array.record);
        capture
            .snapshot
            .runtime_discoveries
            .push(actor_array.record.clone());

        tracing::info!("Discovering World ownership chain from retained runtime state");
        let ownership = crate::runtime_offsets::discover_world_ownership_from_world(
            memory,
            decrypt,
            &object_snapshot,
            &capture.snapshot,
            discovered_gworld.world_address,
        );
        let ownership_records = ownership.records();
        for record in [
            ownership_records.0,
            ownership_records.1,
            ownership_records.2,
        ] {
            log_runtime_discovery(record);
        }
        capture
            .snapshot
            .runtime_discoveries
            .extend(ownership.into_records());

        tracing::info!("Discovering component transform from retained Actor identities");
        let component_transform =
            crate::runtime_offsets::discover_component_transform_from_retained_actors(
                memory,
                decrypt,
                &object_snapshot,
                &capture.snapshot,
                &actor_array.actor_addresses,
                crate::capture_profile::RuntimeSampling::default(),
            );
        let transform_records = component_transform.records();
        for record in [transform_records.0, transform_records.1] {
            log_runtime_discovery(record);
        }

        tracing::info!("Discovering component velocity from two live epochs");
        let component_velocity = crate::runtime_offsets::discover_component_velocity_from_transform(
            memory,
            decrypt,
            &object_snapshot,
            &capture.snapshot,
            &component_transform,
            crate::capture_profile::RuntimeSampling::default(),
        );
        log_runtime_discovery(&component_velocity);
        capture
            .snapshot
            .runtime_discoveries
            .extend(component_transform.into_records());
        capture
            .snapshot
            .runtime_discoveries
            .push(component_velocity);
    }
    summary.reflection_omissions = capture.diagnostics.len();
    Ok(SinglePassResult { capture, summary })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bootstrap::ResolvedBootstrap;
    use crate::engine::{
        EngineDefinition, GNamesDefinition, GObjectsDefinition, LocatorDefinition, ModuleIdentity,
        TargetExtraction,
    };
    use crate::memory::FakeMemory;
    use std::path::Path;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct IdentityDecrypt;

    impl PointerDecrypt for IdentityDecrypt {
        fn decrypt_ptr(&self, value: u64) -> u64 {
            value
        }
    }

    struct InstrumentedMemory {
        inner: FakeMemory,
        reads: AtomicUsize,
        name_slot_address: u64,
        object_slot_address: u64,
        object_slot_size: usize,
        name_slot_visits: AtomicUsize,
        object_slot_visits: AtomicUsize,
    }

    impl MemoryReader for InstrumentedMemory {
        fn read_bytes(&self, address: u64, size: usize) -> anyhow::Result<Vec<u8>> {
            self.reads.fetch_add(1, Ordering::Relaxed);
            if address == self.name_slot_address && size == 8 {
                self.name_slot_visits.fetch_add(1, Ordering::Relaxed);
            }
            if address == self.object_slot_address && size == self.object_slot_size {
                self.object_slot_visits.fetch_add(1, Ordering::Relaxed);
            }
            self.inner.read_bytes(address, size)
        }
    }

    fn fixture() -> (InstrumentedMemory, EngineDefinition, ResolvedBootstrap, u64) {
        let module_base = 0x1000_0000;
        let root = 0x5000_0000;
        let chunks = 0x5000_1000;
        let block = 0x5000_2000;
        let entry = 0x5000_3000;
        let array = 0x6000_0000;
        let object = 0x7000_0000;
        let mut memory = FakeMemory::new();
        let mut engine = crate::engine::current_engine();
        engine.layout = crate::engine::Ue4Layout::default();
        engine.gnames = GNamesDefinition {
            locator: dummy_locator("GNames"),
            chunk_size: 4,
            chunks_offset: 0x10,
            element_count_offset: 0x100,
            chunk_count_offset: 0x104,
            count_width: 4,
            counts_encrypted: false,
            chunks_xe_key: None,
            element_count_xe_key: None,
            chunk_count_xe_key: None,
            entry_header_xe_key: None,
            root_pointer_dereferences: 0,
            root_xe_steps: vec![],
            root_steps: vec![],
            entry_xe_keys: vec![],
        };
        engine.gobjects = GObjectsDefinition {
            locator: dummy_locator("GObjects"),
            count_delta: -0x1000,
            array_xe_key: 1,
            array_xe_secondary: false,
        };
        let resolved = ResolvedBootstrap {
            xe_decrypt_rva: 1,
            gnames_rva: 0x1000,
            gobjects_array_rva: 0x3000,
            xe_decrypt_match_rvas: vec![0x10],
            gnames_match_rvas: vec![0x20],
            gobjects_match_rvas: vec![0x30],
        };

        memory.write_u64(module_base + resolved.gnames_rva as u64, root);
        memory.write_u64(root + 0x10, chunks);
        memory.write_u32(root + 0x100, 1);
        memory.write_u32(root + 0x104, 1);
        memory.write_u64(chunks, block);
        memory.write_u64(block, entry);
        let mut name = vec![0u8; 16 + 512];
        name[16..20].copy_from_slice(b"None");
        memory.write(entry, &name);
        memory.write_u32(module_base + 0x2000, 1);
        memory.write_u64(module_base + 0x3000, array);
        memory.write_u64(array, object);
        let object_read_size = engine
            .layout
            .uobject_size
            .max(engine.layout.ufield_next.saturating_add(8) as usize)
            .max(engine.layout.ustruct_super.saturating_add(8) as usize)
            .max(engine.layout.ustruct_properties_size.saturating_add(4) as usize)
            .max(engine.layout.ustruct_min_alignment.saturating_add(4) as usize);
        let mut object_raw = vec![0u8; object_read_size];
        object_raw[engine.layout.uobject_class as usize..engine.layout.uobject_class as usize + 8]
            .copy_from_slice(&object.to_le_bytes());
        object_raw[engine.layout.ustruct_properties_size as usize
            ..engine.layout.ustruct_properties_size as usize + 4]
            .copy_from_slice(&0x10u32.to_le_bytes());
        object_raw[engine.layout.ustruct_min_alignment as usize
            ..engine.layout.ustruct_min_alignment as usize + 4]
            .copy_from_slice(&4u32.to_le_bytes());
        memory.write(object, &object_raw);

        (
            InstrumentedMemory {
                inner: memory,
                reads: AtomicUsize::new(0),
                name_slot_address: block,
                object_slot_address: array,
                object_slot_size: 8,
                name_slot_visits: AtomicUsize::new(0),
                object_slot_visits: AtomicUsize::new(0),
            },
            engine,
            resolved,
            module_base,
        )
    }

    fn dummy_locator(name: &'static str) -> LocatorDefinition {
        LocatorDefinition {
            name,
            pattern: "90",
            extraction: TargetExtraction::RipRelative32 {
                displacement_offset: 0,
                instruction_end_offset: 0,
            },
        }
    }

    fn capture(
        memory: &InstrumentedMemory,
        engine: &EngineDefinition,
        resolved: ResolvedBootstrap,
        module_base: u64,
    ) -> SinglePassResult {
        let bootstrap = discovered(engine, resolved);
        capture_single_pass(
            memory,
            &IdentityDecrypt,
            module_base,
            bootstrap,
            None,
            &[],
            MemoryTuning::new(Some(1), Some(1), Some(8)).unwrap(),
        )
        .unwrap()
    }

    fn discovered(
        engine: &EngineDefinition,
        resolved: ResolvedBootstrap,
    ) -> crate::bootstrap_discovery::DiscoveredBootstrap {
        crate::bootstrap_discovery::test_discovered_bootstrap(
            engine.clone(),
            resolved,
            "fixture".into(),
            ModuleIdentity {
                timestamp: 1,
                image_size: 0x10000,
            },
        )
    }

    fn temp_dir(label: &str) -> std::path::PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("dumper_{label}_{nonce}"))
    }

    #[test]
    fn successful_capture_walks_each_registry_entry_once_and_stability_reads_each_object_slot_twice()
     {
        let (memory, engine, resolved, module_base) = fixture();
        let result = capture(&memory, &engine, resolved, module_base);
        assert_eq!(result.summary.names_reported, 1);
        assert_eq!(result.summary.names_accepted, 1);
        assert_eq!(result.summary.configured_gnames_chunk_size, 4);
        assert_eq!(
            result.capture.snapshot.provenance.build.game_version,
            "fixture"
        );
        assert_eq!(result.capture.snapshot.provenance.build.module.timestamp, 1);
        assert_eq!(result.capture.snapshot.bootstrap_discoveries.len(), 5);
        assert_eq!(
            result
                .capture
                .snapshot
                .bootstrap_discoveries
                .iter()
                .map(crate::sdk_snapshot::BootstrapDiscoveryRecord::id)
                .collect::<Vec<_>>(),
            vec![
                crate::sdk_snapshot::BootstrapDiscoveryId::Decrypt,
                crate::sdk_snapshot::BootstrapDiscoveryId::GNames,
                crate::sdk_snapshot::BootstrapDiscoveryId::GObjects,
                crate::sdk_snapshot::BootstrapDiscoveryId::UObjectLayout,
                crate::sdk_snapshot::BootstrapDiscoveryId::ReflectionLayout,
            ]
        );
        assert!(result.capture.snapshot.runtime_discoveries.is_empty());
        assert_eq!(result.summary.objects_reported, 1);
        assert_eq!(result.summary.objects_accepted, 1);
        assert_eq!(memory.name_slot_visits.load(Ordering::Relaxed), 1);
        assert_eq!(memory.object_slot_visits.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn rendering_uses_only_retained_records_and_emits_no_helper_headers() {
        let (memory, engine, resolved, module_base) = fixture();
        let result = capture(&memory, &engine, resolved, module_base);
        let reads_before = memory.reads.load(Ordering::Relaxed);
        let output = temp_dir("snapshot_render");
        let raw_baseline = output.join("raw-baseline");
        let mandatory = output.join("mandatory");
        let retained_snapshot = result.capture.snapshot.clone();
        crate::sdk_dump::emit_snapshot(
            &result.capture.snapshot,
            Some(&result.capture.registries),
            &raw_baseline,
        )
        .unwrap();
        result
            .capture
            .snapshot
            .emit_with_registries(
                crate::sdk_snapshot::RequestedOutputs {
                    cpp_directory: Some(mandatory.clone()),
                    index_path: None,
                },
                Some(&result.capture.registries),
                &crate::canonical_names::ValidatedCanonicalCatalog::empty_for(
                    &result.capture.snapshot,
                ),
            )
            .unwrap();
        assert_eq!(memory.reads.load(Ordering::Relaxed), reads_before);
        assert_eq!(result.capture.snapshot, retained_snapshot);
        for relative in ["NamesDump.txt", "ObjectsDump.txt"] {
            assert_eq!(
                std::fs::read(raw_baseline.join(relative)).unwrap(),
                std::fs::read(mandatory.join(relative)).unwrap()
            );
        }
        assert_eq!(
            std::fs::read(mandatory.join("NamesDump.txt")).unwrap(),
            b"[000000] None\n"
        );
        assert_eq!(
            std::fs::read(mandatory.join("ObjectsDump.txt")).unwrap(),
            b"[000000] <0x0000000070000000> None None\n"
        );
        for entry in std::fs::read_dir(raw_baseline.join("DUMP")).unwrap() {
            let path = entry.unwrap().path();
            if path.is_file() {
                let relative = path.strip_prefix(&raw_baseline).unwrap();
                assert_eq!(
                    std::fs::read(&path).unwrap(),
                    std::fs::read(mandatory.join(relative)).unwrap()
                );
            }
        }
        assert!(mandatory.join("DUMP_CANONICAL").is_dir());
        assert!(mandatory.join("canonical-name-overlay.json").is_file());
        assert!(!mandatory.join("DUMP").join("SDK.hpp").exists());
        assert!(!mandatory.join("DUMP").join("SDK_Basic.h").exists());
        let _ = std::fs::remove_dir_all(output);
    }

    #[test]
    fn frozen_process_and_driver_fixtures_are_byte_identical() {
        let (process, engine, resolved, module_base) = fixture();
        let (driver, _, _, _) = fixture();
        let process_result = capture(&process, &engine, resolved.clone(), module_base);
        let mut driver_result = capture(&driver, &engine, resolved, module_base);
        let capture_id = process_result
            .capture
            .snapshot
            .provenance
            .capture_id
            .clone();
        driver_result.capture.snapshot.provenance.capture_id = capture_id.clone();
        for record in &mut driver_result.capture.snapshot.bootstrap_discoveries {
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
                crate::sdk_snapshot::BootstrapDiscoveryRecord::UObjectLayout(evidence) => {
                    evidence.capture_id = capture_id.clone();
                    for dependency in &mut evidence.dependencies {
                        dependency.capture_id = capture_id.clone();
                    }
                }
                crate::sdk_snapshot::BootstrapDiscoveryRecord::ReflectionLayout(evidence) => {
                    evidence.capture_id = capture_id.clone();
                    for dependency in &mut evidence.dependencies {
                        dependency.capture_id = capture_id.clone();
                    }
                }
            }
        }
        assert_eq!(
            serde_json::to_vec(&process_result.capture.snapshot).unwrap(),
            serde_json::to_vec(&driver_result.capture.snapshot).unwrap()
        );
        let root = temp_dir("transport_artifacts");
        let process_output = root.join("process");
        let driver_output = root.join("driver");
        process_result
            .capture
            .snapshot
            .emit_with_registries(
                crate::sdk_snapshot::RequestedOutputs {
                    cpp_directory: Some(process_output.clone()),
                    index_path: None,
                },
                Some(&process_result.capture.registries),
                &crate::canonical_names::ValidatedCanonicalCatalog::empty_for(
                    &process_result.capture.snapshot,
                ),
            )
            .unwrap();
        driver_result
            .capture
            .snapshot
            .emit_with_registries(
                crate::sdk_snapshot::RequestedOutputs {
                    cpp_directory: Some(driver_output.clone()),
                    index_path: None,
                },
                Some(&driver_result.capture.registries),
                &crate::canonical_names::ValidatedCanonicalCatalog::empty_for(
                    &driver_result.capture.snapshot,
                ),
            )
            .unwrap();
        fn files(root: &Path) -> std::collections::BTreeMap<std::path::PathBuf, Vec<u8>> {
            fn visit(
                root: &Path,
                directory: &Path,
                files: &mut std::collections::BTreeMap<std::path::PathBuf, Vec<u8>>,
            ) {
                for entry in std::fs::read_dir(directory).unwrap() {
                    let path = entry.unwrap().path();
                    if path.is_dir() {
                        visit(root, &path, files);
                    } else {
                        files.insert(
                            path.strip_prefix(root).unwrap().to_path_buf(),
                            std::fs::read(path).unwrap(),
                        );
                    }
                }
            }
            let mut files = std::collections::BTreeMap::new();
            visit(root, root, &mut files);
            files
        }
        assert_eq!(files(&process_output), files(&driver_output));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn positive_gnames_count_with_no_accepted_names_fails_before_artifacts() {
        let (mut memory, engine, resolved, module_base) = fixture();
        memory.inner.write_u64(memory.name_slot_address, 0);
        let output = temp_dir("unusable_names");
        std::fs::create_dir_all(output.join("DUMP")).unwrap();
        for relative in ["NamesDump.txt", "ObjectsDump.txt", "sdk-index.json"] {
            std::fs::write(output.join(relative), b"preserve-me").unwrap();
        }
        std::fs::write(
            output.join("DUMP").join("Existing_classes.h"),
            b"preserve-me",
        )
        .unwrap();

        let error = format!(
            "{:#}",
            capture_single_pass(
                &memory,
                &IdentityDecrypt,
                module_base,
                discovered(&engine, resolved),
                None,
                &[],
                MemoryTuning::new(Some(1), Some(1), Some(8)).unwrap(),
            )
            .expect_err("zero-accepted GNames Walk must fail")
        );

        assert!(error.contains("unusable GNames Walk"));
        assert!(error.contains("reported 1 elements but accepted none"));
        assert!(error.contains("empty=1"));
        for relative in [
            "NamesDump.txt",
            "ObjectsDump.txt",
            "sdk-index.json",
            "DUMP/Existing_classes.h",
        ] {
            assert_eq!(
                std::fs::read(output.join(relative)).unwrap(),
                b"preserve-me"
            );
        }
        let _ = std::fs::remove_dir_all(output);
    }

    #[test]
    fn positive_gobjects_count_with_no_accepted_objects_reports_all_outcomes() {
        let (mut memory, engine, resolved, module_base) = fixture();
        memory.inner.write_u64(memory.object_slot_address, 0);

        let error = format!(
            "{:#}",
            capture_single_pass(
                &memory,
                &IdentityDecrypt,
                module_base,
                discovered(&engine, resolved),
                None,
                &[],
                MemoryTuning::new(Some(1), Some(1), Some(8)).unwrap(),
            )
            .expect_err("zero-accepted GObjects Walk must fail")
        );

        assert!(error.contains("unusable GObjects Walk"));
        assert!(error.contains("reported 1 slots but accepted none"));
        assert!(error.contains("empty=1"));
        assert!(error.contains("GNames summary: reported=1, accepted=1"));
    }

    #[test]
    fn partially_valid_registries_capture_with_complete_terminal_accounting() {
        let (mut memory, engine, resolved, module_base) = fixture();
        let root = 0x5000_0000;
        memory.inner.write_u32(root + 0x100, 2);
        memory.inner.write_u64(memory.name_slot_address + 8, 0);
        memory.inner.write_u32(module_base + 0x2000, 2);
        memory
            .inner
            .write_u64(memory.object_slot_address + engine.item_layout.stride, 0);

        let result = capture(&memory, &engine, resolved, module_base);

        assert_eq!(result.summary.names_reported, 2);
        assert_eq!(result.summary.names_accepted, 1);
        assert_eq!(result.summary.names_empty, 1);
        assert_eq!(result.summary.objects_reported, 2);
        assert_eq!(result.summary.objects_accepted, 1);
        assert_eq!(result.summary.objects_empty, 1);
    }

    #[test]
    fn every_paging_outcome_maps_to_exactly_one_terminal_gnames_classification() {
        use crate::driver::{DriverMappingKind, DriverPagingEvidence, DriverPagingLevel};
        use crate::memory::{MemoryReadOutcome, MemoryReadResult, MemoryReader};

        struct OutcomeMemory {
            fake: FakeMemory,
            outcome: MemoryReadOutcome,
        }

        impl MemoryReader for OutcomeMemory {
            fn read_bytes(&self, address: u64, size: usize) -> anyhow::Result<Vec<u8>> {
                self.fake.read_bytes(address, size)
            }

            fn read_outcome(&self, address: u64, size: usize) -> MemoryReadResult {
                if self.outcome == MemoryReadOutcome::Success {
                    return MemoryReadResult::success(
                        address,
                        size,
                        self.fake.read_bytes(address, size).unwrap_or(vec![0; size]),
                    );
                }
                MemoryReadResult {
                    address,
                    requested: size,
                    outcome: self.outcome,
                    bytes: if self.outcome == MemoryReadOutcome::Partial {
                        vec![0; size / 2]
                    } else {
                        Vec::new()
                    },
                    evidence: Some(DriverPagingEvidence {
                        mapping: DriverMappingKind::DemandZero,
                        failing_level: DriverPagingLevel::Pt,
                        retry_count: 0,
                        raw_valid_mask: 0x0F,
                        nt_status: 0,
                        physical_copy_transferred: 0,
                        failing_address: address,
                        directory_table_base: 0,
                        physical_address: 0,
                        pml4e: 0,
                        pdpte: 0,
                        pde: 0,
                        pte: 0,
                        prototype_pte_address: 0,
                        prototype_pte: 0,
                    }),
                    detail: None,
                }
            }

            fn read_batch_outcomes(&self, requests: &[(u64, usize)]) -> Vec<MemoryReadResult> {
                requests
                    .iter()
                    .map(|&(address, size)| self.read_outcome(address, size))
                    .collect()
            }
        }

        for (
            outcome,
            expected_names_status,
            expected_gnames_field,
            expected_objects_status,
            expected_objects_field,
        ) in [
            (
                MemoryReadOutcome::Success,
                crate::names::NameWalkStatus::Accepted,
                "unreadable=0",
                crate::objects::ObjectWalkStatus::Accepted,
                "unreadable=0",
            ),
            (
                MemoryReadOutcome::NonResident,
                crate::names::NameWalkStatus::NonResident,
                "non-resident=1",
                crate::objects::ObjectWalkStatus::NonResident,
                "non-resident=1",
            ),
            (
                MemoryReadOutcome::Invalid,
                crate::names::NameWalkStatus::InvalidMapping,
                "invalid-mapping=1",
                crate::objects::ObjectWalkStatus::InvalidMapping,
                "invalid-mapping=1",
            ),
            (
                MemoryReadOutcome::Partial,
                crate::names::NameWalkStatus::PartialRead,
                "partial=1",
                crate::objects::ObjectWalkStatus::PartialRead,
                "partial=1",
            ),
            (
                MemoryReadOutcome::MappingChanged,
                crate::names::NameWalkStatus::MappingChanged,
                "mapping-changed=1",
                crate::objects::ObjectWalkStatus::MappingChanged,
                "mapping-changed=1",
            ),
            (
                MemoryReadOutcome::TransportFailed,
                crate::names::NameWalkStatus::TransportFailed,
                "transport-failed=1",
                crate::objects::ObjectWalkStatus::TransportFailed,
                "transport-failed=1",
            ),
            (
                MemoryReadOutcome::Failed,
                crate::names::NameWalkStatus::Unreadable,
                "unreadable=1",
                crate::objects::ObjectWalkStatus::ReadFailed,
                "unreadable=1",
            ),
            (
                MemoryReadOutcome::PageTableReadFailed,
                crate::names::NameWalkStatus::Unreadable,
                "unreadable=1",
                crate::objects::ObjectWalkStatus::ReadFailed,
                "unreadable=1",
            ),
            (
                MemoryReadOutcome::ProcessUnavailable,
                crate::names::NameWalkStatus::Unreadable,
                "unreadable=1",
                crate::objects::ObjectWalkStatus::ReadFailed,
                "unreadable=1",
            ),
        ] {
            let (base, engine, resolved, module_base) = fixture();
            let mut base_memory = base.inner;

            if expected_names_status != crate::names::NameWalkStatus::Accepted {
                base_memory.write_u64(base.name_slot_address, 0);
            }
            if expected_objects_status != crate::objects::ObjectWalkStatus::Accepted {
                base_memory.write_u64(base.object_slot_address, 0);
            }

            let memory = OutcomeMemory {
                fake: base_memory,
                outcome,
            };

            let result = capture_single_pass(
                &memory,
                &IdentityDecrypt,
                module_base,
                discovered(&engine, resolved),
                None,
                &[],
                MemoryTuning::new(Some(1), Some(1), Some(8)).unwrap(),
            );

            if expected_names_status == crate::names::NameWalkStatus::Accepted
                && expected_objects_status == crate::objects::ObjectWalkStatus::Accepted
            {
                let result = result.unwrap();
                assert_eq!(
                    result.summary.names_accepted, 1,
                    "outcome={outcome:?}: expected names accepted"
                );
                assert_eq!(
                    result.summary.objects_accepted, 1,
                    "outcome={outcome:?}: expected objects accepted"
                );
            } else {
                let error = format!("{:#}", result.unwrap_err());
                assert!(
                    error.contains(expected_gnames_field) || error.contains(expected_objects_field),
                    "outcome={outcome:?}: expected '{expected_gnames_field}' or '{expected_objects_field}' in error: {error}"
                );
            }
        }
    }
}
