use crate::decrypt::PointerDecrypt;
use crate::memory::{CapturedRanges, MemoryReader};
use crate::objects::ObjectSnapshot;
use crate::sdk_snapshot::{
    AggregateIdentity, AggregateKind, BoundaryKind, BuildIdentity, CandidateAccounting, CaptureId,
    DiscoveryDebugCandidate, DiscoveryDebugPointerStep, DiscoveryDependency, DiscoveryOutcome,
    DiscoveryReference, ResolvedProperty, RuntimeArrayGeometry, RuntimeArrayOwner,
    RuntimeDiscoveryRecord, RuntimeDiscoveryValue, RuntimeOffsetId, RuntimePathEdge,
    RuntimePathLocation, RuntimePathRecipe, RuntimePathRole, RuntimePointerRecipe,
    RuntimeTransitionKind, SdkSelector, SdkSnapshot, SemanticAnchor, ValidationEvidence,
    ValidationPredicate,
};
use std::collections::{BTreeMap, BTreeSet};

const MAX_RUNTIME_ARRAY_ELEMENTS: u32 = 1_048_576;
const MAX_RUNTIME_AGGREGATE_SIZE: u32 = 65_536;
const MAX_NATIVE_LEVEL_TAIL_SCAN_BYTES: u32 = 0x40;
const MAX_COMPONENT_TRANSFORM_SAMPLES: usize = 4_096;
const MAX_COMPONENT_VELOCITY_SAMPLES: usize = 4_096;
const MAX_ROOT_COMPONENT_STORAGE_SIZE: u32 = 64;
const MIN_COMPONENT_VELOCITY_ELAPSED_NANOS: u64 = 50_000_000;
const MAX_COMPONENT_VELOCITY_ELAPSED_NANOS: u64 = 10_000_000_000;
const COMPONENT_VELOCITY_ABSOLUTE_TOLERANCE: f32 = 1.0;
const COMPONENT_VELOCITY_RELATIVE_TOLERANCE: f32 = 0.05;
const COMPONENT_STATIONARY_SPEED_TOLERANCE: f32 = 1.0;
const COMPONENT_MOVING_SPEED_THRESHOLD: f32 = 1.0;
const MIN_CANONICAL_USER_ADDRESS: u64 = 0x1_0000;
const MAX_CANONICAL_USER_ADDRESS: u64 = 0x0000_7FFF_FFFF_FFFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CandidateWindow {
    pub start: u32,
    pub end_exclusive: u32,
    pub alignment: u32,
}

pub struct ActorArrayProbe<'a> {
    pub level_address: u64,
    pub objects: &'a ObjectSnapshot,
    pub actor_class_addresses: &'a BTreeSet<u64>,
    pub window: CandidateWindow,
    pub array_layout_span: u32,
    pub build: BuildIdentity,
    pub capture_id: CaptureId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActorArrayDiscovery {
    pub record: RuntimeDiscoveryRecord,
    /// Invocation-only actor identities selected by the accepted path. These
    /// addresses are deliberately absent from detached SDK evidence.
    pub actor_addresses: Vec<u64>,
    pub debug_candidates: Vec<DiscoveryDebugCandidate>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldOwnershipDiscovery {
    pub game_instance: RuntimeDiscoveryRecord,
    pub local_players: RuntimeDiscoveryRecord,
    pub player_controller: RuntimeDiscoveryRecord,
    /// Invocation-only exact PlayerController identities used by selected
    /// terminal detectors. They are never serialized.
    pub player_controller_addresses: Vec<u64>,
    pub debug_candidates: Vec<DiscoveryDebugCandidate>,
}

impl WorldOwnershipDiscovery {
    pub fn into_records(self) -> [RuntimeDiscoveryRecord; 3] {
        [
            self.game_instance,
            self.local_players,
            self.player_controller,
        ]
    }

    #[cfg(test)]
    pub(crate) fn records(
        &self,
    ) -> (
        &RuntimeDiscoveryRecord,
        &RuntimeDiscoveryRecord,
        &RuntimeDiscoveryRecord,
    ) {
        (
            &self.game_instance,
            &self.local_players,
            &self.player_controller,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActorComponentPair {
    pub actor_address: u64,
    pub component_address: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentTransformDiscovery {
    pub component_to_world: RuntimeDiscoveryRecord,
    pub root_component_translation: RuntimeDiscoveryRecord,
    pub samples: Vec<ActorComponentPair>,
}

impl ComponentTransformDiscovery {
    pub fn into_records(self) -> [RuntimeDiscoveryRecord; 2] {
        [self.component_to_world, self.root_component_translation]
    }

    #[cfg(test)]
    pub(crate) fn records(&self) -> (&RuntimeDiscoveryRecord, &RuntimeDiscoveryRecord) {
        (&self.component_to_world, &self.root_component_translation)
    }
}

pub struct ComponentTransformProbe<'a> {
    pub samples: &'a [(u64, u64)],
    pub objects: &'a ObjectSnapshot,
    pub actor_class_addresses: &'a BTreeSet<u64>,
    pub scene_component_class_addresses: &'a BTreeSet<u64>,
    pub component_window: CandidateWindow,
    pub reflected_location_offsets: &'a [u32],
    pub transform_size: u32,
    pub transform_alignment: u32,
    pub transform_rotation_member_offset: u32,
    pub transform_translation_member_offset: u32,
    pub transform_scale_member_offset: u32,
    pub build: BuildIdentity,
    pub capture_id: CaptureId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ComponentTransformCandidate {
    transform_offset: u32,
    translation_member_offset: u32,
    reflected_location_offset: u32,
    sample_count: u32,
    distinct_location_count: u32,
}

pub struct ComponentVelocityProbe<'a> {
    pub samples: &'a [ActorComponentPair],
    pub objects: &'a ObjectSnapshot,
    pub actor_class_addresses: &'a BTreeSet<u64>,
    pub scene_component_class_addresses: &'a BTreeSet<u64>,
    pub root_component_offset: u32,
    pub root_component_storage_size: u32,
    pub component_window: CandidateWindow,
    pub transform_offset: u32,
    pub translation_member_offset: u32,
    pub elapsed_nanos: u64,
    pub build: BuildIdentity,
    pub capture_id: CaptureId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ComponentVelocityCandidate {
    member_offset: u32,
    sample_count: u32,
    moving_sample_count: u32,
    stationary_sample_count: u32,
}

pub struct WorldOwnershipProbe<'a> {
    pub world_address: u64,
    pub objects: &'a ObjectSnapshot,
    pub world_class_addresses: &'a BTreeSet<u64>,
    pub game_instance_class_addresses: &'a BTreeSet<u64>,
    pub local_player_class_addresses: &'a BTreeSet<u64>,
    pub player_controller_class_addresses: &'a BTreeSet<u64>,
    pub world_window: CandidateWindow,
    pub game_instance_window: CandidateWindow,
    pub local_player_window: CandidateWindow,
    pub array_layout_span: u32,
    pub build: BuildIdentity,
    pub capture_id: CaptureId,
}

#[derive(Debug, Clone, Copy)]
pub struct SelectedPointerMemberSpec<'a> {
    pub id: RuntimeOffsetId,
    pub declaration_owner: &'a str,
    pub property: &'a str,
    pub source_class: &'a str,
    pub target_class: &'a str,
    pub source_role: RuntimePathRole,
    pub destination_role: RuntimePathRole,
    pub minimum_non_null_samples: usize,
    pub require_terminal_outer_reaches_source: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedPointerMemberDiscovery {
    pub record: RuntimeDiscoveryRecord,
    /// Invocation-only terminals retained only for dependent live probes.
    pub terminal_addresses: Vec<u64>,
    pub debug_candidates: Vec<DiscoveryDebugCandidate>,
}

fn decode_pointer(recipe: RuntimePointerRecipe, decrypt: &impl PointerDecrypt, value: u64) -> u64 {
    match recipe {
        RuntimePointerRecipe::Raw => value,
        RuntimePointerRecipe::CurrentInvocationXe => decrypt.decrypt_ptr(value),
    }
}

fn pointer_decodings(
    decrypt: &impl PointerDecrypt,
    value: u64,
) -> Vec<(RuntimePointerRecipe, u64)> {
    let raw = decode_pointer(RuntimePointerRecipe::Raw, decrypt, value);
    let current = decode_pointer(RuntimePointerRecipe::CurrentInvocationXe, decrypt, value);
    let mut decodings = vec![(RuntimePointerRecipe::Raw, raw)];
    if current != raw {
        decodings.push((RuntimePointerRecipe::CurrentInvocationXe, current));
    }
    decodings
}

fn pointer_cohort_decodings(
    decrypt: &impl PointerDecrypt,
    values: &[u64],
) -> Vec<(RuntimePointerRecipe, Vec<u64>)> {
    let raw = values.to_vec();
    let current = values
        .iter()
        .map(|&value| decode_pointer(RuntimePointerRecipe::CurrentInvocationXe, decrypt, value))
        .collect::<Vec<_>>();
    let mut decodings = vec![(RuntimePointerRecipe::Raw, raw.clone())];
    if current != raw {
        decodings.push((RuntimePointerRecipe::CurrentInvocationXe, current));
    }
    decodings
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct OwnershipChainCandidate {
    game_instance_offset: u32,
    game_instance_recipe: RuntimePointerRecipe,
    game_instance_address: u64,
    local_players_field_offset: u32,
    data_member_offset: u32,
    data_recipe: RuntimePointerRecipe,
    count_member_offset: u32,
    capacity_member_offset: u32,
    element_recipe: RuntimePointerRecipe,
    local_player_addresses: Vec<u64>,
    player_controller_offset: u32,
    player_controller_recipe: RuntimePointerRecipe,
    player_controller_addresses: Vec<u64>,
    local_player_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct ActorArrayCandidate {
    field_offset: u32,
    data_member_offset: u32,
    data_recipe: RuntimePointerRecipe,
    count_member_offset: u32,
    capacity_member_offset: u32,
    element_recipe: RuntimePointerRecipe,
    count: u32,
    actor_addresses: Vec<u64>,
    non_null_count: u32,
    null_count: u32,
    duplicate_count: u32,
}

struct WorldActorTraversalCandidate {
    record: RuntimeDiscoveryRecord,
    actor_addresses: Vec<u64>,
    level_member: Option<SdkSelector>,
    container_array: Option<SdkSelector>,
}

pub fn discover_actor_array_from_world(
    memory: &impl MemoryReader,
    decrypt: &impl PointerDecrypt,
    objects: &ObjectSnapshot,
    snapshot: &SdkSnapshot,
    world_address: u64,
) -> ActorArrayDiscovery {
    let level_classes = match captured_class_addresses(snapshot, objects, "Engine", "Level") {
        Ok(classes) => classes,
        Err(error) => {
            return unresolved_actor_array_discovery(
                snapshot,
                DiscoveryOutcome::Unsupported {
                    diagnostic: format!("derive exact captured ULevel class identities: {error:#}"),
                },
            );
        }
    };
    let level_selectors = ["CurrentLevel", "PersistentLevel"]
        .into_iter()
        .map(|property| SdkSelector {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: "World".into(),
            property: property.into(),
        })
        .collect::<Vec<_>>();
    let mut level_candidates = BTreeMap::<
        (u32, u64),
        (
            BTreeSet<RuntimePointerRecipe>,
            Vec<SdkSelector>,
            BTreeSet<u64>,
        ),
    >::new();
    let mut declared = 0usize;
    for selector in level_selectors {
        let matches = snapshot.exact_matches(&selector);
        if matches.len() > 1 {
            return unresolved_actor_array_discovery(
                snapshot,
                DiscoveryOutcome::Ambiguous {
                    diagnostic: format!(
                        "ActorLevel alias {} resolved to {} exact declarations",
                        selector.property,
                        matches.len()
                    ),
                },
            );
        }
        let Some(resolved) = matches.first() else {
            continue;
        };
        declared += 1;
        let offset = resolved.property.offset;
        let Some(address) = world_address.checked_add(u64::from(offset)) else {
            return unresolved_actor_array_discovery(
                snapshot,
                DiscoveryOutcome::ReadFailed {
                    diagnostic: format!("World::{} address overflowed", selector.property),
                },
            );
        };
        let raw = match memory.read_bytes(address, 8) {
            Ok(bytes) if bytes.len() == 8 => read_u64(&bytes, 0),
            Ok(bytes) => {
                return unresolved_actor_array_discovery(
                    snapshot,
                    DiscoveryOutcome::ReadFailed {
                        diagnostic: format!(
                            "exact reflected World::{} read returned {} of 8 bytes",
                            selector.property,
                            bytes.len()
                        ),
                    },
                );
            }
            Err(error) => {
                return unresolved_actor_array_discovery(
                    snapshot,
                    DiscoveryOutcome::ReadFailed {
                        diagnostic: format!(
                            "read exact reflected World::{} at 0x{address:016X}: {error:#}",
                            selector.property
                        ),
                    },
                );
            }
        };
        for (recipe, level) in pointer_decodings(decrypt, raw) {
            if is_exact_instance(objects, level, &level_classes)
                && retained_outer_chain_is_acyclic(objects, level)
            {
                let entry = level_candidates.entry((offset, level)).or_default();
                entry.0.insert(recipe);
                entry.1.push(selector.clone());
                entry.2.insert(raw);
            }
        }
    }
    if declared == 0 {
        return unresolved_actor_array_discovery(
            snapshot,
            DiscoveryOutcome::Unsupported {
                diagnostic: "ActorLevel discovery requires an exact Engine.World::CurrentLevel or PersistentLevel declaration".into(),
            },
        );
    }
    if level_candidates.len() != 1 {
        let diagnostic = if level_candidates.is_empty() {
            "no CurrentLevel/PersistentLevel declaration resolved to a retained exact ULevel".into()
        } else {
            format!(
                "CurrentLevel/PersistentLevel produced {} distinct valid offset/live-Level candidates; declaration order cannot select ActorLevel",
                level_candidates.len()
            )
        };
        return unresolved_actor_array_discovery(
            snapshot,
            if level_candidates.is_empty() {
                DiscoveryOutcome::Missing { diagnostic }
            } else {
                DiscoveryOutcome::Ambiguous { diagnostic }
            },
        );
    }
    let (
        (current_level_offset, level_address),
        (recipes, mut actor_level_aliases, actor_level_raw_values),
    ) = level_candidates
        .into_iter()
        .next()
        .expect("one ActorLevel candidate");
    if recipes.len() != 1 {
        return unresolved_actor_array_discovery(
            snapshot,
            DiscoveryOutcome::Ambiguous {
                diagnostic:
                    "the normalized ActorLevel member supports multiple pointer-decoding recipes"
                        .into(),
            },
        );
    }
    let current_level_recipe = *recipes.first().expect("one ActorLevel pointer recipe");
    actor_level_aliases.sort_by(|left, right| left.property.cmp(&right.property));
    let actor_classes = match captured_class_addresses(snapshot, objects, "Engine", "Actor") {
        Ok(classes) => classes,
        Err(error) => {
            return unresolved_actor_array_discovery(
                snapshot,
                DiscoveryOutcome::Unsupported {
                    diagnostic: format!("derive exact captured Actor class identities: {error:#}"),
                },
            );
        }
    };
    let world_settings_classes =
        match captured_class_addresses(snapshot, objects, "Engine", "WorldSettings") {
            Ok(classes) => classes,
            Err(error) => {
                return unresolved_actor_array_discovery(
                    snapshot,
                    DiscoveryOutcome::Unsupported {
                        diagnostic: format!(
                            "derive exact captured WorldSettings class identities: {error:#}"
                        ),
                    },
                );
            }
        };
    let Some(level_aggregate) = snapshot.aggregate(&AggregateIdentity {
        package: "Engine".into(),
        owner_kind: AggregateKind::Class,
        owner: "Level".into(),
    }) else {
        return unresolved_actor_array_discovery(
            snapshot,
            DiscoveryOutcome::Unsupported {
                diagnostic: "SDK Snapshot does not contain the exact Engine.Level aggregate".into(),
            },
        );
    };
    let mut viable = Vec::<WorldActorTraversalCandidate>::new();
    let mut all_debug_candidates = Vec::<DiscoveryDebugCandidate>::new();
    let mut examined = 0u32;
    let mut read_failure = None;

    for level_member in &level_aggregate.properties {
        let Some(container_identity) =
            level_member.normalized_type.target.as_ref().filter(|_| {
                level_member.normalized_type.boundary == BoundaryKind::UObjectReference
            })
        else {
            continue;
        };
        if level_member.size < 8
            || level_member.size > MAX_ROOT_COMPONENT_STORAGE_SIZE
            || level_member.size % 8 != 0
        {
            continue;
        }
        let container_classes = match captured_class_addresses(
            snapshot,
            objects,
            &container_identity.package,
            &container_identity.owner,
        ) {
            Ok(classes) => classes,
            Err(_) => continue,
        };
        let mut container_addresses = BTreeSet::new();
        for storage_offset in (0..level_member.size).step_by(8) {
            examined = examined.saturating_add(1);
            let Some(address) = level_address
                .checked_add(level_member.offset as u64)
                .and_then(|address| address.checked_add(storage_offset as u64))
            else {
                read_failure = Some("Level-to-container member address overflowed".into());
                break;
            };
            let raw = match read_exact(memory, address, 8, "Level-to-container UObject reference") {
                Ok(bytes) => read_u64(&bytes, 0),
                Err(error) => {
                    read_failure = Some(error);
                    break;
                }
            };
            for (recipe, candidate) in pointer_decodings(decrypt, raw) {
                if is_exact_instance(objects, candidate, &container_classes)
                    && retained_outer_chain_is_acyclic(objects, candidate)
                {
                    container_addresses.insert((recipe, candidate, storage_offset, raw));
                }
            }
        }
        if read_failure.is_some() {
            break;
        }
        if container_addresses.len() != 1 {
            continue;
        }
        let (level_to_container_recipe, container_address, storage_offset, container_raw) =
            *container_addresses.first().expect("one container address");
        let selected_container_offset = level_member.offset.saturating_add(storage_offset);
        let Some(container_aggregate) = snapshot.aggregate(container_identity) else {
            continue;
        };
        for array_property in &container_aggregate.properties {
            let actor_target = array_property
                .normalized_type
                .target
                .as_ref()
                .filter(|_| array_property.normalized_type.boundary == BoundaryKind::Array);
            let Some(actor_target) = actor_target else {
                continue;
            };
            let element_classes = match captured_class_addresses(
                snapshot,
                objects,
                &actor_target.package,
                &actor_target.owner,
            ) {
                Ok(classes) => classes,
                Err(_) => continue,
            };
            if array_property.size != 16
                || array_property.array_dim != 1
                || element_classes.is_disjoint(&actor_classes)
                || !element_classes.is_subset(&actor_classes)
            {
                continue;
            }
            let (mut record, actor_addresses, mut debug_candidates) =
                discover_actor_array_candidate(
                    memory,
                    decrypt,
                    ActorArrayProbe {
                        level_address: container_address,
                        objects,
                        actor_class_addresses: &actor_classes,
                        window: CandidateWindow {
                            start: array_property.offset,
                            end_exclusive: array_property
                                .offset
                                .saturating_add(array_property.size),
                            alignment: 8,
                        },
                        array_layout_span: array_property.size,
                        build: snapshot.provenance.build.clone(),
                        capture_id: snapshot.provenance.capture_id.clone(),
                    },
                );
            prepend_actor_path_debug_steps(
                &mut debug_candidates,
                decrypt,
                current_level_offset,
                &actor_level_raw_values,
                current_level_recipe,
                level_address,
                selected_container_offset,
                container_raw,
                level_to_container_recipe,
                container_address,
            );
            examined = examined.saturating_add(record.accounting.examined);
            let candidate_array = record
                .path
                .as_ref()
                .and_then(|path| path.array.as_ref())
                .cloned();
            if let DiscoveryOutcome::Unique {
                value:
                    RuntimeDiscoveryValue::ActorArrayPath {
                        level_to_container_offset,
                        ..
                    },
            } = &mut record.outcome
            {
                match primary_level_actor_array(
                    memory,
                    decrypt,
                    PrimaryLevelActorArrayCandidate {
                        objects,
                        world_settings_classes: &world_settings_classes,
                        level_address,
                        container_address,
                        array: candidate_array.as_ref(),
                        actor_addresses: &actor_addresses,
                    },
                ) {
                    Ok(true) => {}
                    Ok(false) => {
                        reject_actor_debug_candidates(
                            &mut debug_candidates,
                            "candidate is not the direct primary ULevel actor array headed by exact WorldSettings with every retained Actor directly owned by the current Level",
                        );
                        all_debug_candidates.extend(debug_candidates);
                        continue;
                    }
                    Err(error) => {
                        read_failure = Some(error);
                        all_debug_candidates.extend(debug_candidates);
                        break;
                    }
                }
                *level_to_container_offset = selected_container_offset;
                if let Some(path) = &mut record.path {
                    path.edges.splice(
                        0..0,
                        [
                            RuntimePathEdge {
                                source: RuntimePathRole::World,
                                destination: RuntimePathRole::Level,
                                location: RuntimePathLocation::MemberOffset(current_level_offset),
                                pointer_recipe: current_level_recipe,
                                transition: RuntimeTransitionKind::UObject,
                            },
                            RuntimePathEdge {
                                source: RuntimePathRole::Level,
                                destination: RuntimePathRole::NativeActorContainer,
                                location: RuntimePathLocation::MemberOffset(
                                    selected_container_offset,
                                ),
                                pointer_recipe: level_to_container_recipe,
                                transition: RuntimeTransitionKind::UObject,
                            },
                        ],
                    );
                }
                viable.push(WorldActorTraversalCandidate {
                    record,
                    actor_addresses,
                    level_member: Some(selector_for(level_aggregate, level_member)),
                    container_array: Some(selector_for(container_aggregate, array_property)),
                });
            }
            all_debug_candidates.extend(debug_candidates);
        }
    }

    // A current Level may point to a native heap container that has no
    // UObject/GObjects identity. Candidate locations come either from a
    // declaration-backed pointer-shaped field or from an eight-byte slot that
    // the complete SDK proves is outside every reflected field. The latter is
    // Runtime Semantic Discovery: the gap supplies a bounded search location,
    // not a semantic name or a selected value.
    let mut native_container_fields = Vec::<(u32, Option<SdkSelector>)>::new();
    for level_member in &level_aggregate.properties {
        if !matches!(
            level_member.normalized_type.boundary,
            BoundaryKind::Pointer | BoundaryKind::Unknown | BoundaryKind::Collection
        ) || level_member.size < 8
            || level_member.size > MAX_ROOT_COMPONENT_STORAGE_SIZE
            || !level_member.size.is_multiple_of(8)
        {
            continue;
        }
        for storage_offset in (0..level_member.size).step_by(8) {
            native_container_fields.push((
                level_member.offset.saturating_add(storage_offset),
                Some(selector_for(level_aggregate, level_member)),
            ));
        }
    }
    native_container_fields.extend(
        unreflected_qword_offsets(level_aggregate)
            .into_iter()
            .map(|offset| (offset, None)),
    );
    native_container_fields.sort_by_key(|(offset, selector)| (*offset, selector.is_none()));
    native_container_fields.dedup_by(|left, right| left.0 == right.0);

    for (selected_container_offset, level_member) in native_container_fields {
        examined = examined.saturating_add(1);
        let Some(address) = level_address.checked_add(u64::from(selected_container_offset)) else {
            read_failure = Some("Level-to-native-container member address overflowed".into());
            break;
        };
        let raw = match read_exact(memory, address, 8, "Level-to-native-container pointer") {
            Ok(bytes) => read_u64(&bytes, 0),
            Err(error) => {
                read_failure = Some(error);
                break;
            }
        };
        for (level_to_container_recipe, container_address) in pointer_decodings(decrypt, raw) {
            if !is_canonical_user_address(container_address) {
                continue;
            }
            let (mut record, actor_addresses, mut debug_candidates) =
                discover_actor_array_candidate(
                    memory,
                    decrypt,
                    ActorArrayProbe {
                        level_address: container_address,
                        objects,
                        actor_class_addresses: &actor_classes,
                        window: CandidateWindow {
                            start: 0,
                            end_exclusive: 16,
                            alignment: 8,
                        },
                        // A native TArray header is the same 16-byte
                        // data/count/capacity grammar as a reflected array.
                        // Do not require an unrelated trailing qword to be
                        // readable merely because the owner is native.
                        array_layout_span: 16,
                        build: snapshot.provenance.build.clone(),
                        capture_id: snapshot.provenance.capture_id.clone(),
                    },
                );
            prepend_actor_path_debug_steps(
                &mut debug_candidates,
                decrypt,
                current_level_offset,
                &actor_level_raw_values,
                current_level_recipe,
                level_address,
                selected_container_offset,
                raw,
                level_to_container_recipe,
                container_address,
            );
            examined = examined.saturating_add(record.accounting.examined);
            let candidate_array = record
                .path
                .as_ref()
                .and_then(|path| path.array.as_ref())
                .cloned();
            if let DiscoveryOutcome::Unique {
                value:
                    RuntimeDiscoveryValue::ActorArrayPath {
                        level_to_container_offset,
                        ..
                    },
            } = &mut record.outcome
            {
                match primary_level_actor_array(
                    memory,
                    decrypt,
                    PrimaryLevelActorArrayCandidate {
                        objects,
                        world_settings_classes: &world_settings_classes,
                        level_address,
                        container_address,
                        array: candidate_array.as_ref(),
                        actor_addresses: &actor_addresses,
                    },
                ) {
                    Ok(true) => {}
                    Ok(false) => {
                        reject_actor_debug_candidates(
                            &mut debug_candidates,
                            "candidate is not the direct primary ULevel actor array headed by exact WorldSettings with every retained Actor directly owned by the current Level",
                        );
                        all_debug_candidates.extend(debug_candidates);
                        continue;
                    }
                    Err(error) => {
                        read_failure = Some(error);
                        all_debug_candidates.extend(debug_candidates);
                        break;
                    }
                }
                *level_to_container_offset = selected_container_offset;
                if let Some(path) = &mut record.path {
                    path.edges.splice(
                        0..0,
                        [
                            RuntimePathEdge {
                                source: RuntimePathRole::World,
                                destination: RuntimePathRole::Level,
                                location: RuntimePathLocation::MemberOffset(current_level_offset),
                                pointer_recipe: current_level_recipe,
                                transition: RuntimeTransitionKind::UObject,
                            },
                            RuntimePathEdge {
                                source: RuntimePathRole::Level,
                                destination: RuntimePathRole::NativeActorContainer,
                                location: RuntimePathLocation::MemberOffset(
                                    selected_container_offset,
                                ),
                                pointer_recipe: level_to_container_recipe,
                                transition: RuntimeTransitionKind::NativeContainer,
                            },
                        ],
                    );
                }
                let nomination = if level_member.is_some() {
                    "declaration-backed"
                } else {
                    "SDK-gap-nominated unreflected"
                };
                record.anchors.push(SemanticAnchor::RuntimeOwnershipChain {
                    description: format!(
                        "GWorld exact World -> normalized reflected ActorLevel -> exact Level -> {nomination} native heap container -> semantically selected actor-array header"
                    ),
                });
                viable.push(WorldActorTraversalCandidate {
                    record,
                    actor_addresses,
                    level_member: level_member.clone(),
                    container_array: None,
                });
            }
            all_debug_candidates.extend(debug_candidates);
        }
    }

    if let Some(diagnostic) = read_failure {
        let mut discovery =
            unresolved_actor_array_discovery(snapshot, DiscoveryOutcome::ReadFailed { diagnostic });
        discovery.record.accounting.examined = examined;
        reject_actor_debug_candidates(
            &mut all_debug_candidates,
            "a later outer actor-path read failure prevented complete candidate selection",
        );
        reindex_debug_candidates(&mut all_debug_candidates);
        discovery.debug_candidates = all_debug_candidates;
        return discovery;
    }
    if viable.len() != 1 {
        let outcome = if viable.is_empty() {
            DiscoveryOutcome::Missing {
                diagnostic: format!(
                    "no complete SDK-bounded Level -> UObject/native container -> TArray<AActor*> path survived across {examined} candidates"
                ),
            }
        } else {
            DiscoveryOutcome::Ambiguous {
                diagnostic: format!(
                    "{} complete SDK-bounded Level -> UObject/native container -> TArray<AActor*> paths survived",
                    viable.len()
                ),
            }
        };
        let mut discovery = unresolved_actor_array_discovery(snapshot, outcome);
        discovery.record.accounting = CandidateAccounting {
            examined,
            viable: viable.len().try_into().unwrap_or(u32::MAX),
            accepted: 0,
        };
        if viable.len() > 1 {
            reject_actor_debug_candidates(
                &mut all_debug_candidates,
                "another complete World-to-Actor-Array traversal candidate also survived",
            );
        }
        reindex_debug_candidates(&mut all_debug_candidates);
        discovery.debug_candidates = all_debug_candidates;
        return discovery;
    }

    let WorldActorTraversalCandidate {
        mut record,
        actor_addresses,
        level_member,
        container_array,
    } = viable.pop().expect("one viable Actor-array path");
    record.accounting.examined = examined;
    let actor_container_nomination = if level_member.is_some() {
        "declaration-backed actor container"
    } else {
        "SDK-gap-nominated unreflected native actor container"
    };
    record.anchors.push(SemanticAnchor::RuntimeOwnershipChain {
        description: format!(
            "GWorld exact World -> normalized ActorLevel aliases [{}] -> exact Level -> {actor_container_nomination} -> semantically selected TArray<AActor*>",
            actor_level_aliases
                .iter()
                .map(|selector| selector.property.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ),
    });
    record.anchors.push(SemanticAnchor::ExactClassName {
        full_name: "/Script/Engine.WorldSettings".into(),
    });
    record.validations.extend([
        ValidationEvidence {
            predicate: ValidationPredicate::ExactClassMembership,
            sample_count: 1,
            passed_count: 1,
            detail: "selected primary ULevel actor array begins with an exact retained Engine.WorldSettings instance".into(),
        },
        ValidationEvidence {
            predicate: ValidationPredicate::OuterChainAcyclic,
            sample_count: u32::try_from(actor_addresses.len()).unwrap_or(u32::MAX),
            passed_count: u32::try_from(actor_addresses.len()).unwrap_or(u32::MAX),
            detail: "every retained Actor selected from the primary array is directly owned by the current exact ULevel".into(),
        },
    ]);
    record.dependencies = [DiscoveryReference::Runtime(RuntimeOffsetId::GWorld)]
        .into_iter()
        .chain(
            actor_level_aliases
                .into_iter()
                .map(DiscoveryReference::ExactDeclaration),
        )
        .chain(
            level_member
                .into_iter()
                .map(DiscoveryReference::ExactDeclaration),
        )
        .chain(
            container_array
                .into_iter()
                .map(DiscoveryReference::ExactDeclaration),
        )
        .map(|discovery| DiscoveryDependency {
            discovery,
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
        })
        .collect();
    ActorArrayDiscovery {
        record,
        actor_addresses,
        debug_candidates: {
            // `all_debug_candidates` includes rejected probes as well as the
            // accepted traversal. Preserve that complete invocation trace.
            reindex_debug_candidates(&mut all_debug_candidates);
            all_debug_candidates
        },
    }
}

/// Discovers the Level-owned native actor array at the reflected/native
/// `UStruct.PropertiesSize` boundary. The accepted primary Actor List is an
/// explicit prerequisite: it supplies the already validated World-to-Level
/// edge and a same-invocation Actor cohort for comparison evidence that never
/// ranks or selects the ActorsForGC candidate.
pub fn discover_actor_gc_array_from_world(
    memory: &impl MemoryReader,
    decrypt: &impl PointerDecrypt,
    objects: &ObjectSnapshot,
    snapshot: &SdkSnapshot,
    world_address: u64,
    primary: &ActorArrayDiscovery,
    sampling: crate::capture_profile::RuntimeSampling,
) -> ActorArrayDiscovery {
    discover_actor_gc_array_from_world_with_wait(
        memory,
        decrypt,
        objects,
        snapshot,
        world_address,
        primary,
        sampling,
        |duration| {
            std::thread::sleep(duration);
            Ok(())
        },
    )
    .expect("the default temporal wait is infallible")
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn discover_actor_gc_array_from_world_with_wait(
    memory: &impl MemoryReader,
    decrypt: &impl PointerDecrypt,
    objects: &ObjectSnapshot,
    snapshot: &SdkSnapshot,
    world_address: u64,
    primary: &ActorArrayDiscovery,
    sampling: crate::capture_profile::RuntimeSampling,
    mut wait: impl FnMut(std::time::Duration) -> anyhow::Result<()>,
) -> anyhow::Result<ActorArrayDiscovery> {
    if let Err(error) = sampling.validate() {
        return Ok(unresolved_actor_gc_array_discovery(
            snapshot,
            DiscoveryOutcome::Unsupported {
                diagnostic: format!("ActorsForGC temporal sampling is invalid: {error:#}"),
            },
        ));
    }
    let epoch_one = discover_actor_gc_array_epoch_from_world(
        memory,
        decrypt,
        objects,
        snapshot,
        world_address,
        primary,
    );
    if primary.record.outcome.value().is_none() {
        return Ok(epoch_one);
    }
    wait(std::time::Duration::from_millis(
        sampling.temporal_interval_millis,
    ))?;
    let primary_epoch_two =
        discover_actor_array_from_world(memory, decrypt, objects, snapshot, world_address);
    let epoch_two = discover_actor_gc_array_epoch_from_world(
        memory,
        decrypt,
        objects,
        snapshot,
        world_address,
        &primary_epoch_two,
    );
    Ok(reconcile_actor_gc_epochs(
        snapshot,
        primary,
        &primary_epoch_two,
        epoch_one,
        epoch_two,
    ))
}

fn discover_actor_gc_array_epoch_from_world(
    memory: &impl MemoryReader,
    decrypt: &impl PointerDecrypt,
    objects: &ObjectSnapshot,
    snapshot: &SdkSnapshot,
    world_address: u64,
    primary: &ActorArrayDiscovery,
) -> ActorArrayDiscovery {
    if primary.record.id != RuntimeOffsetId::ActorsArray
        || primary.record.outcome.value().is_none()
        || primary.actor_addresses.is_empty()
    {
        return unresolved_actor_gc_array_discovery(
            snapshot,
            DiscoveryOutcome::Unsupported {
                diagnostic: "ActorsForGC discovery requires one accepted primary Actor List cohort"
                    .into(),
            },
        );
    }
    let Some(primary_path) = primary.record.path.as_ref() else {
        return unresolved_actor_gc_array_discovery(
            snapshot,
            DiscoveryOutcome::Unsupported {
                diagnostic:
                    "ActorsForGC discovery requires the primary Actor List World-to-Level recipe"
                        .into(),
            },
        );
    };
    let Some(world_to_level) = primary_path.edges.iter().find(|edge| {
        edge.source == RuntimePathRole::World
            && edge.destination == RuntimePathRole::Level
            && matches!(edge.location, RuntimePathLocation::MemberOffset(_))
    }) else {
        return unresolved_actor_gc_array_discovery(
            snapshot,
            DiscoveryOutcome::Unsupported {
                diagnostic:
                    "ActorsForGC discovery could not recover the accepted World-to-Level edge"
                        .into(),
            },
        );
    };
    let RuntimePathLocation::MemberOffset(level_offset) = world_to_level.location else {
        unreachable!("filtered World-to-Level edge has a member offset");
    };
    let Some(level_storage) = world_address.checked_add(u64::from(level_offset)) else {
        return unresolved_actor_gc_array_discovery(
            snapshot,
            DiscoveryOutcome::ReadFailed {
                diagnostic: "ActorsForGC World-to-Level member address overflowed".into(),
            },
        );
    };
    let level_raw = match read_exact(
        memory,
        level_storage,
        8,
        "ActorsForGC World-to-Level pointer",
    ) {
        Ok(bytes) => read_u64(&bytes, 0),
        Err(diagnostic) => {
            return unresolved_actor_gc_array_discovery(
                snapshot,
                DiscoveryOutcome::ReadFailed { diagnostic },
            );
        }
    };
    let level_address = decode_pointer(world_to_level.pointer_recipe, decrypt, level_raw);
    let level_classes = match captured_class_addresses(snapshot, objects, "Engine", "Level") {
        Ok(classes) => classes,
        Err(error) => {
            return unresolved_actor_gc_array_discovery(
                snapshot,
                DiscoveryOutcome::Unsupported {
                    diagnostic: format!("derive exact captured ULevel class identities: {error:#}"),
                },
            );
        }
    };
    if !is_exact_instance(objects, level_address, &level_classes)
        || !retained_outer_chain_is_acyclic(objects, level_address)
    {
        return unresolved_actor_gc_array_discovery(
            snapshot,
            DiscoveryOutcome::Missing {
                diagnostic:
                    "the accepted World-to-Level recipe no longer resolves to an exact retained ULevel"
                        .into(),
            },
        );
    }
    let Some(level_aggregate) = snapshot.aggregate(&AggregateIdentity {
        package: "Engine".into(),
        owner_kind: AggregateKind::Class,
        owner: "Level".into(),
    }) else {
        return unresolved_actor_gc_array_discovery(
            snapshot,
            DiscoveryOutcome::Unsupported {
                diagnostic: "SDK Snapshot does not contain the exact Engine.Level aggregate".into(),
            },
        );
    };
    if level_aggregate.size < 8 || level_aggregate.size > MAX_RUNTIME_AGGREGATE_SIZE {
        return unresolved_actor_gc_array_discovery(
            snapshot,
            DiscoveryOutcome::Unsupported {
                diagnostic: format!(
                    "Engine.Level reflected PropertiesSize 0x{:X} is outside the runtime aggregate bound",
                    level_aggregate.size
                ),
            },
        );
    }
    let tail_boundary = align_up(level_aggregate.size, 8);
    let unreflected_slots = unreflected_qword_offsets(level_aggregate);
    let tail_start = tail_boundary
        .checked_sub(8)
        .filter(|offset| unreflected_slots.binary_search(offset).is_ok())
        .unwrap_or(tail_boundary);
    let Some(tail_end) = tail_boundary.checked_add(MAX_NATIVE_LEVEL_TAIL_SCAN_BYTES) else {
        return unresolved_actor_gc_array_discovery(
            snapshot,
            DiscoveryOutcome::Unsupported {
                diagnostic: "Engine.Level native-tail candidate window overflowed".into(),
            },
        );
    };
    let actor_classes = match captured_class_addresses(snapshot, objects, "Engine", "Actor") {
        Ok(classes) => classes,
        Err(error) => {
            return unresolved_actor_gc_array_discovery(
                snapshot,
                DiscoveryOutcome::Unsupported {
                    diagnostic: format!("derive exact captured Actor class identities: {error:#}"),
                },
            );
        }
    };

    discover_level_native_tail_actor_array(
        memory,
        decrypt,
        objects,
        &actor_classes,
        &primary.actor_addresses,
        snapshot,
        level_address,
        level_raw,
        world_to_level,
        CandidateWindow {
            start: tail_start,
            end_exclusive: tail_end,
            alignment: 8,
        },
    )
}

fn reconcile_actor_gc_epochs(
    snapshot: &SdkSnapshot,
    primary_epoch_one: &ActorArrayDiscovery,
    primary_epoch_two: &ActorArrayDiscovery,
    mut epoch_one: ActorArrayDiscovery,
    epoch_two: ActorArrayDiscovery,
) -> ActorArrayDiscovery {
    let epoch_one_actors = epoch_one
        .actor_addresses
        .iter()
        .copied()
        .collect::<BTreeSet<_>>();
    let epoch_two_actors = epoch_two
        .actor_addresses
        .iter()
        .copied()
        .collect::<BTreeSet<_>>();
    let stable = primary_epoch_two.record.outcome.value().is_some()
        && epoch_one.record.outcome.value().is_some()
        && epoch_one.record.outcome.value() == epoch_two.record.outcome.value()
        && epoch_one.record.path == epoch_two.record.path
        && !epoch_one_actors.is_empty()
        && epoch_one_actors == epoch_two_actors;

    epoch_one
        .debug_candidates
        .extend(epoch_two.debug_candidates.iter().cloned());
    if stable {
        let first_relation = actor_cohort_relation(
            &epoch_one.actor_addresses,
            &primary_epoch_one.actor_addresses,
        );
        let second_relation = actor_cohort_relation(
            &epoch_two.actor_addresses,
            &primary_epoch_two.actor_addresses,
        );
        epoch_one.record.accounting.examined = epoch_one
            .record
            .accounting
            .examined
            .saturating_add(epoch_two.record.accounting.examined);
        epoch_one.record.accounting.viable = 1;
        epoch_one.record.accounting.accepted = 1;
        epoch_one.record.validations.push(ValidationEvidence {
            predicate: ValidationPredicate::TemporalAgreement,
            sample_count: 2,
            passed_count: 2,
            detail: "the same ActorsForGC field, pointer recipes, geometry, and exact directly Level-owned Actor identity set survived two separated runtime epochs".into(),
        });
        epoch_one.record.validations.push(ValidationEvidence {
            predicate: ValidationPredicate::CrossCandidateConsistency,
            sample_count: 2,
            passed_count: 2,
            detail: format!(
                "ActorsForGC was compared with the independently accepted primary Actor List in both epochs without using similarity for selection: epoch one {first_relation}; epoch two {second_relation}"
            ),
        });
        epoch_one.record.anchors.push(SemanticAnchor::RuntimeValueInvariant {
            description:
                "ActorsForGC and the primary Actor List remained separate typed outcomes across two explicitly separated observations"
                    .into(),
        });
    } else {
        let outcome = if primary_epoch_two.record.outcome.value().is_none() {
            DiscoveryOutcome::Missing {
                diagnostic:
                    "ActorsForGC temporal validation could not reaccept the primary Actor List in epoch two"
                        .into(),
            }
        } else if matches!(
            &epoch_one.record.outcome,
            DiscoveryOutcome::ReadFailed { .. }
        ) || matches!(
            &epoch_two.record.outcome,
            DiscoveryOutcome::ReadFailed { .. }
        ) {
            DiscoveryOutcome::ReadFailed {
                diagnostic:
                    "ActorsForGC temporal validation encountered an incomplete bounded read".into(),
            }
        } else if matches!(
            &epoch_one.record.outcome,
            DiscoveryOutcome::Unsupported { .. }
        ) || matches!(
            &epoch_two.record.outcome,
            DiscoveryOutcome::Unsupported { .. }
        ) {
            DiscoveryOutcome::Unsupported {
                diagnostic: "ActorsForGC temporal validation was unsupported in at least one epoch"
                    .into(),
            }
        } else if matches!(
            &epoch_one.record.outcome,
            DiscoveryOutcome::Ambiguous { .. }
        ) || matches!(
            &epoch_two.record.outcome,
            DiscoveryOutcome::Ambiguous { .. }
        ) || (epoch_one.record.outcome.value().is_some()
            && epoch_two.record.outcome.value().is_some())
        {
            DiscoveryOutcome::Ambiguous {
                diagnostic: "ActorsForGC did not identify one stable native-tail array across two separated epochs; numeric order and cohort similarity cannot resolve the disagreement".into(),
            }
        } else {
            DiscoveryOutcome::Missing {
                diagnostic:
                    "ActorsForGC did not survive direct ownership and bounded array predicates in both separated epochs"
                        .into(),
            }
        };
        epoch_one.record.outcome = outcome;
        epoch_one.record.accounting.examined = epoch_one
            .record
            .accounting
            .examined
            .saturating_add(epoch_two.record.accounting.examined);
        epoch_one.record.accounting.viable = epoch_one
            .record
            .accounting
            .viable
            .max(epoch_two.record.accounting.viable);
        epoch_one.record.accounting.accepted = 0;
        epoch_one.record.validations.clear();
        epoch_one.record.path = None;
        epoch_one.actor_addresses.clear();
        reject_actor_debug_candidates(
            &mut epoch_one.debug_candidates,
            "candidate did not remain uniquely stable across both ActorsForGC epochs",
        );
    }
    reindex_debug_candidates(&mut epoch_one.debug_candidates);
    epoch_one.record.build = snapshot.provenance.build.clone();
    epoch_one.record.capture_id = snapshot.provenance.capture_id.clone();
    epoch_one
}

fn actor_cohort_relation(gc: &[u64], primary: &[u64]) -> &'static str {
    let gc_set = gc.iter().copied().collect::<BTreeSet<_>>();
    let primary_set = primary.iter().copied().collect::<BTreeSet<_>>();
    if gc_set == primary_set {
        if gc == primary {
            "has the same identities in the same order"
        } else {
            "has the same identities in a different order"
        }
    } else if gc_set.is_subset(&primary_set) {
        "is a strict subset"
    } else if gc_set.is_superset(&primary_set) {
        "is a strict superset"
    } else if gc_set.is_disjoint(&primary_set) {
        "is disjoint"
    } else {
        "partially overlaps"
    }
}

#[allow(clippy::too_many_arguments)]
fn discover_level_native_tail_actor_array(
    memory: &impl MemoryReader,
    decrypt: &impl PointerDecrypt,
    objects: &ObjectSnapshot,
    actor_class_addresses: &BTreeSet<u64>,
    primary_actor_addresses: &[u64],
    snapshot: &SdkSnapshot,
    level_address: u64,
    level_raw: u64,
    world_to_level: &RuntimePathEdge,
    window: CandidateWindow,
) -> ActorArrayDiscovery {
    let has_primary_actors = !primary_actor_addresses.is_empty();
    let mut examined = 0u32;
    let mut viable = BTreeSet::<ActorArrayCandidate>::new();
    let mut debug_candidates = Vec::new();
    let mut unreadable_headers = 0u32;
    let mut read_failure = None;
    let window_supported = window.start < window.end_exclusive
        && window.alignment.is_power_of_two()
        && window.alignment >= 8
        && window.end_exclusive - window.start >= 16;

    if window_supported && !actor_class_addresses.is_empty() && has_primary_actors {
        let first_offset = align_up(window.start, window.alignment);
        let last_start_exclusive = window.end_exclusive.saturating_sub(16).saturating_add(1);
        for field_offset in (first_offset..last_start_exclusive).step_by(window.alignment as usize)
        {
            let Some(header_address) = level_address.checked_add(u64::from(field_offset)) else {
                read_failure = Some(format!(
                    "ActorsForGC header address overflowed at Level member offset 0x{field_offset:X}"
                ));
                break;
            };
            let header = match read_candidate_exact(
                memory,
                header_address,
                16,
                &format!(
                    "ActorsForGC native-tail header at Level member offset 0x{field_offset:X}"
                ),
            ) {
                Ok(Some(header)) => header,
                Ok(None) => {
                    unreadable_headers = unreadable_headers.saturating_add(1);
                    continue;
                }
                Err(error) => {
                    read_failure = Some(error);
                    break;
                }
            };
            let raw_data = read_u64(&header, 0);
            let count = read_u32(&header, 8);
            let capacity = read_u32(&header, 12);
            for (data_recipe, data) in pointer_decodings(decrypt, raw_data) {
                if !is_canonical_user_address(data)
                    || count == 0
                    || count > capacity
                    || capacity > MAX_RUNTIME_ARRAY_ELEMENTS
                {
                    let mut rejection_predicates = Vec::new();
                    if !is_canonical_user_address(data) {
                        rejection_predicates
                            .push("array data did not decode to a canonical user address".into());
                    }
                    if count == 0 {
                        rejection_predicates.push("array count is zero".into());
                    }
                    if count > capacity {
                        rejection_predicates.push("array count exceeds capacity".into());
                    }
                    if capacity > MAX_RUNTIME_ARRAY_ELEMENTS {
                        rejection_predicates
                            .push("array capacity exceeds the runtime safety bound".into());
                    }
                    debug_candidates.push(DiscoveryDebugCandidate {
                        discovery: DiscoveryReference::Runtime(RuntimeOffsetId::ActorsForGc),
                        candidate_index: examined,
                        storage_rva: None,
                        steps: vec![DiscoveryDebugPointerStep {
                            label: "ULevel native tail::ActorsForGC data".into(),
                            member_offset: Some(field_offset),
                            raw_values: vec![raw_data],
                            raw_decoded_values: vec![raw_data],
                            xe_decoded_values: vec![decrypt.decrypt_ptr(raw_data)],
                            selected_recipe: Some(data_recipe),
                            selected_values: vec![data],
                        }],
                        accepted: false,
                        rejection_predicates,
                    });
                    examined = examined.saturating_add(1);
                    continue;
                }
                let Some(byte_count) = (count as usize).checked_mul(8) else {
                    continue;
                };
                let elements = match read_candidate_exact(
                    memory,
                    data,
                    byte_count,
                    &format!("ActorsForGC elements for Level native-tail field 0x{field_offset:X}"),
                ) {
                    Ok(Some(elements)) => elements,
                    Ok(None) => continue,
                    Err(error) => {
                        read_failure = Some(error);
                        break;
                    }
                };
                let raw_elements = elements
                    .chunks_exact(8)
                    .map(|bytes| u64::from_le_bytes(bytes.try_into().expect("exact qword chunk")))
                    .collect::<Vec<_>>();
                for (element_recipe, pointers) in pointer_cohort_decodings(decrypt, &raw_elements) {
                    let candidate_index = examined;
                    examined = examined.saturating_add(1);
                    let mut actors = Vec::new();
                    let mut identities = BTreeSet::new();
                    let mut null_count = 0u32;
                    let mut valid = true;
                    for pointer in pointers {
                        if pointer == 0 {
                            null_count = null_count.saturating_add(1);
                            continue;
                        }
                        if !is_canonical_user_address(pointer)
                            || objects.get(pointer).is_none_or(|object| {
                                !actor_class_addresses.contains(&object.class_ptr)
                                    || object.outer_ptr != level_address
                            })
                        {
                            valid = false;
                            break;
                        }
                        identities.insert(pointer);
                        actors.push(pointer);
                    }
                    let non_null_count = u32::try_from(actors.len()).unwrap_or(u32::MAX);
                    let tombstones_are_bounded = null_count <= count.saturating_mul(3) / 4;
                    let mut rejection_predicates = Vec::new();
                    if !valid {
                        rejection_predicates.push(
                            "one or more non-null elements failed exact Actor identity or direct ULevel ownership"
                                .into(),
                        );
                    }
                    if non_null_count == 0 {
                        rejection_predicates
                            .push("array contains no non-null Actor element".into());
                    }
                    if !tombstones_are_bounded {
                        rejection_predicates
                            .push("array tombstones exceed the bounded three-quarter limit".into());
                    }
                    debug_candidates.push(DiscoveryDebugCandidate {
                        discovery: DiscoveryReference::Runtime(RuntimeOffsetId::ActorsForGc),
                        candidate_index,
                        storage_rva: None,
                        steps: vec![
                            DiscoveryDebugPointerStep {
                                label: "ULevel native tail::ActorsForGC data".into(),
                                member_offset: Some(field_offset),
                                raw_values: vec![raw_data],
                                raw_decoded_values: vec![raw_data],
                                xe_decoded_values: vec![decrypt.decrypt_ptr(raw_data)],
                                selected_recipe: Some(data_recipe),
                                selected_values: vec![data],
                            },
                            DiscoveryDebugPointerStep {
                                label: "ActorsForGC elements".into(),
                                member_offset: None,
                                raw_values: raw_elements.clone(),
                                raw_decoded_values: raw_elements.clone(),
                                xe_decoded_values: raw_elements
                                    .iter()
                                    .map(|value| decrypt.decrypt_ptr(*value))
                                    .collect(),
                                selected_recipe: Some(element_recipe),
                                selected_values: actors.clone(),
                            },
                        ],
                        accepted: false,
                        rejection_predicates,
                    });
                    if valid && non_null_count > 0 && tombstones_are_bounded {
                        viable.insert(ActorArrayCandidate {
                            field_offset,
                            data_member_offset: 0,
                            data_recipe,
                            count_member_offset: 8,
                            capacity_member_offset: 12,
                            element_recipe,
                            count,
                            actor_addresses: actors,
                            non_null_count,
                            null_count,
                            duplicate_count: non_null_count.saturating_sub(
                                u32::try_from(identities.len()).unwrap_or(u32::MAX),
                            ),
                        });
                    }
                }
                if read_failure.is_some() {
                    break;
                }
            }
            if read_failure.is_some() {
                break;
            }
        }
    }

    let viable_count = u32::try_from(viable.len()).unwrap_or(u32::MAX);
    if read_failure.is_some() || unreadable_headers > 0 {
        reject_actor_debug_candidates(
            &mut debug_candidates,
            "an incomplete bounded native-tail read prevented complete candidate selection",
        );
    } else if viable.len() > 1 {
        reject_actor_debug_candidates(
            &mut debug_candidates,
            "another complete ULevel native-tail Actor array candidate also survived",
        );
    } else if viable.len() == 1 {
        for candidate in &mut debug_candidates {
            if candidate.rejection_predicates.is_empty() {
                candidate.accepted = true;
            }
        }
    }

    let selected = viable.first().filter(|_| viable.len() == 1).cloned();
    let (outcome, accepted, validations) = if !window_supported {
        (
            DiscoveryOutcome::Unsupported {
                diagnostic:
                    "ActorsForGC native-tail window must contain at least one aligned 16-byte TArray header"
                        .into(),
            },
            0,
            Vec::new(),
        )
    } else if actor_class_addresses.is_empty() || !has_primary_actors {
        (
            DiscoveryOutcome::Unsupported {
                diagnostic:
                    "ActorsForGC discovery requires exact Actor classes and an accepted primary Actor cohort"
                        .into(),
            },
            0,
            Vec::new(),
        )
    } else if let Some(diagnostic) = read_failure {
        (DiscoveryOutcome::ReadFailed { diagnostic }, 0, Vec::new())
    } else if unreadable_headers > 0 {
        (
            DiscoveryOutcome::ReadFailed {
                diagnostic: format!(
                    "{unreadable_headers} ActorsForGC native-tail headers were unreadable, so exactly-one selection cannot be proven"
                ),
            },
            0,
            Vec::new(),
        )
    } else if viable.is_empty() {
        (
            DiscoveryOutcome::Missing {
                diagnostic: format!(
                    "no bounded ULevel native-tail field formed a directly owned Actor TArray across {examined} candidates"
                ),
            },
            0,
            Vec::new(),
        )
    } else if viable.len() > 1 {
        (
            DiscoveryOutcome::Ambiguous {
                diagnostic: format!(
                    "{} bounded ULevel native-tail fields formed directly owned Actor TArrays; offset order cannot select ActorsForGC",
                    viable.len()
                ),
            },
            0,
            Vec::new(),
        )
    } else {
        let candidate = selected
            .as_ref()
            .expect("one selected ActorsForGC candidate");
        (
            DiscoveryOutcome::Unique {
                value: RuntimeDiscoveryValue::ArrayField {
                    field_offset: candidate.field_offset,
                    data_member_offset: candidate.data_member_offset,
                    count_member_offset: candidate.count_member_offset,
                    capacity_member_offset: candidate.capacity_member_offset,
                },
            },
            1,
            vec![
                ValidationEvidence {
                    predicate: ValidationPredicate::CanonicalPointer,
                    sample_count: 1,
                    passed_count: 1,
                    detail: "selected ULevel native-tail TArray data decoded through one current-invocation pointer recipe to a canonical user address".into(),
                },
                ValidationEvidence {
                    predicate: ValidationPredicate::BoundedCount,
                    sample_count: 1,
                    passed_count: 1,
                    detail: format!(
                        "selected native-tail TArray count {} is positive, does not exceed capacity, and is within the runtime bound",
                        candidate.count
                    ),
                },
                ValidationEvidence {
                    predicate: ValidationPredicate::ExactClassMembership,
                    sample_count: candidate.non_null_count,
                    passed_count: candidate.non_null_count,
                    detail: format!(
                        "every non-null native-tail element is an exact retained Actor directly owned by the current ULevel; {} bounded tombstones and {} duplicates remain explicit",
                        candidate.null_count, candidate.duplicate_count
                    ),
                },
            ],
        )
    };

    let actor_addresses = selected
        .as_ref()
        .filter(|_| accepted == 1)
        .map(|candidate| {
            candidate
                .actor_addresses
                .iter()
                .copied()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect()
        })
        .unwrap_or_default();
    let path = selected
        .as_ref()
        .filter(|_| accepted == 1)
        .map(|candidate| RuntimePathRecipe {
            edges: vec![
                world_to_level.clone(),
                RuntimePathEdge {
                    source: RuntimePathRole::Level,
                    destination: RuntimePathRole::ActorGcArray,
                    location: RuntimePathLocation::MemberOffset(candidate.field_offset),
                    pointer_recipe: candidate.data_recipe,
                    transition: RuntimeTransitionKind::Array,
                },
            ],
            array: Some(RuntimeArrayGeometry {
                owner: RuntimeArrayOwner::UObject,
                field_offset: candidate.field_offset,
                data_member_offset: candidate.data_member_offset,
                count_member_offset: candidate.count_member_offset,
                capacity_member_offset: candidate.capacity_member_offset,
                data_recipe: candidate.data_recipe,
                element_recipe: candidate.element_recipe,
            }),
        });
    for candidate in &mut debug_candidates {
        candidate.steps.insert(
            0,
            DiscoveryDebugPointerStep {
                label: "UWorld::ActorLevel".into(),
                member_offset: Some(match world_to_level.location {
                    RuntimePathLocation::MemberOffset(offset) => offset,
                    RuntimePathLocation::ModuleRva(_) | RuntimePathLocation::StorageRva(_) => 0,
                }),
                raw_values: vec![level_raw],
                raw_decoded_values: vec![level_raw],
                xe_decoded_values: vec![decrypt.decrypt_ptr(level_raw)],
                selected_recipe: Some(world_to_level.pointer_recipe),
                selected_values: vec![level_address],
            },
        );
    }
    reindex_debug_candidates(&mut debug_candidates);
    ActorArrayDiscovery {
        record: RuntimeDiscoveryRecord {
            id: RuntimeOffsetId::ActorsForGc,
            outcome,
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
            runtime_refresh_id: None,
            accounting: CandidateAccounting {
                examined,
                viable: viable_count,
                accepted,
            },
            anchors: vec![
                SemanticAnchor::ExactClassName {
                    full_name: "/Script/Engine.Actor".into(),
                },
                SemanticAnchor::RuntimeOwnershipChain {
                    description: "accepted World -> ActorLevel -> bounded post-PropertiesSize ULevel native-tail TArray of directly owned Actors".into(),
                },
                SemanticAnchor::RuntimeValueInvariant {
                    description: format!(
                        "candidate envelope begins at 0x{:X}, no earlier than the final independently unreflected qword adjoining Engine.Level PropertiesSize, and extends through a source-owned 0x{:X}-byte native-tail safety window",
                        window.start,
                        MAX_NATIVE_LEVEL_TAIL_SCAN_BYTES
                    ),
                },
            ],
            validations,
            dependencies: [RuntimeOffsetId::GWorld, RuntimeOffsetId::ActorsArray]
                .into_iter()
                .map(|id| DiscoveryDependency {
                    discovery: DiscoveryReference::Runtime(id),
                    build: snapshot.provenance.build.clone(),
                    capture_id: snapshot.provenance.capture_id.clone(),
                })
                .collect(),
            path,
        },
        actor_addresses,
        debug_candidates,
    }
}

struct PrimaryLevelActorArrayCandidate<'a> {
    objects: &'a ObjectSnapshot,
    world_settings_classes: &'a BTreeSet<u64>,
    level_address: u64,
    container_address: u64,
    array: Option<&'a RuntimeArrayGeometry>,
    actor_addresses: &'a [u64],
}

fn primary_level_actor_array(
    memory: &impl MemoryReader,
    decrypt: &impl PointerDecrypt,
    candidate: PrimaryLevelActorArrayCandidate<'_>,
) -> Result<bool, String> {
    if candidate.actor_addresses.is_empty()
        || candidate.actor_addresses.iter().any(|address| {
            candidate
                .objects
                .get(*address)
                .is_none_or(|object| object.outer_ptr != candidate.level_address)
        })
    {
        return Ok(false);
    }
    let Some(array) = candidate.array else {
        return Ok(false);
    };
    let header_address = candidate
        .container_address
        .checked_add(u64::from(array.field_offset))
        .ok_or_else(|| "primary actor-array header address overflowed".to_owned())?;
    let data_storage = header_address
        .checked_add(u64::from(array.data_member_offset))
        .ok_or_else(|| "primary actor-array data storage address overflowed".to_owned())?;
    let raw_data = read_u64(
        &read_exact(memory, data_storage, 8, "primary actor-array data pointer")?,
        0,
    );
    let data = decode_pointer(array.data_recipe, decrypt, raw_data);
    if !is_canonical_user_address(data) {
        return Ok(false);
    }
    let raw_head = read_u64(
        &read_exact(memory, data, 8, "primary actor-array element zero")?,
        0,
    );
    let head = decode_pointer(array.element_recipe, decrypt, raw_head);
    Ok(
        is_exact_instance(candidate.objects, head, candidate.world_settings_classes)
            && candidate
                .objects
                .get(head)
                .is_some_and(|object| object.outer_ptr == candidate.level_address),
    )
}

fn unreflected_qword_offsets(aggregate: &crate::sdk_snapshot::SdkAggregate) -> Vec<u32> {
    if aggregate.size < 8 || aggregate.size > MAX_RUNTIME_AGGREGATE_SIZE {
        return Vec::new();
    }
    let occupied = aggregate
        .properties
        .iter()
        .filter_map(|property| {
            let end = property.offset.checked_add(property.size)?;
            (property.size > 0 && property.offset < aggregate.size)
                .then_some((property.offset, end.min(aggregate.size)))
        })
        .collect::<Vec<_>>();
    let first = align_up(aggregate.super_size.min(aggregate.size), 8);
    let last_start_exclusive = aggregate.size.saturating_sub(8).saturating_add(1);
    (first..last_start_exclusive)
        .step_by(8)
        .filter(|offset| {
            let end = offset.saturating_add(8);
            occupied.iter().all(|(occupied_start, occupied_end)| {
                end <= *occupied_start || *offset >= *occupied_end
            })
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn prepend_actor_path_debug_steps(
    candidates: &mut [DiscoveryDebugCandidate],
    decrypt: &impl PointerDecrypt,
    actor_level_offset: u32,
    actor_level_raw_values: &BTreeSet<u64>,
    actor_level_recipe: RuntimePointerRecipe,
    level_address: u64,
    container_offset: u32,
    container_raw: u64,
    container_recipe: RuntimePointerRecipe,
    container_address: u64,
) {
    let actor_level_raw_values = actor_level_raw_values.iter().copied().collect::<Vec<_>>();
    let actor_level_xe_values = actor_level_raw_values
        .iter()
        .map(|value| decrypt.decrypt_ptr(*value))
        .collect::<Vec<_>>();
    for candidate in candidates {
        candidate.steps.splice(
            0..0,
            [
                DiscoveryDebugPointerStep {
                    label: "UWorld::ActorLevel".into(),
                    member_offset: Some(actor_level_offset),
                    raw_decoded_values: actor_level_raw_values.clone(),
                    xe_decoded_values: actor_level_xe_values.clone(),
                    raw_values: actor_level_raw_values.clone(),
                    selected_recipe: Some(actor_level_recipe),
                    selected_values: vec![level_address],
                },
                DiscoveryDebugPointerStep {
                    label: "ActorLevel::ActorContainer".into(),
                    member_offset: Some(container_offset),
                    raw_values: vec![container_raw],
                    raw_decoded_values: vec![container_raw],
                    xe_decoded_values: vec![decrypt.decrypt_ptr(container_raw)],
                    selected_recipe: Some(container_recipe),
                    selected_values: vec![container_address],
                },
            ],
        );
    }
}

fn reject_actor_debug_candidates(candidates: &mut [DiscoveryDebugCandidate], reason: &str) {
    for candidate in candidates {
        if candidate.accepted || candidate.rejection_predicates.is_empty() {
            candidate.accepted = false;
            candidate.rejection_predicates.push(reason.into());
        }
    }
}

fn reindex_debug_candidates(candidates: &mut [DiscoveryDebugCandidate]) {
    for (index, candidate) in candidates.iter_mut().enumerate() {
        candidate.candidate_index = index.try_into().unwrap_or(u32::MAX);
    }
}

fn selector_for(
    aggregate: &crate::sdk_snapshot::SdkAggregate,
    property: &crate::sdk_snapshot::SdkProperty,
) -> SdkSelector {
    SdkSelector {
        package: aggregate.package.clone(),
        owner_kind: aggregate.kind,
        owner: aggregate.name.clone(),
        property: property.name.clone(),
    }
}

pub fn discover_component_transform_from_retained_actors(
    memory: &impl MemoryReader,
    decrypt: &impl PointerDecrypt,
    objects: &ObjectSnapshot,
    snapshot: &SdkSnapshot,
    selected_actor_addresses: &[u64],
    sampling: crate::capture_profile::RuntimeSampling,
) -> ComponentTransformDiscovery {
    let root_component = SdkSelector {
        package: "Engine".into(),
        owner_kind: AggregateKind::Class,
        owner: "Actor".into(),
        property: "RootComponent".into(),
    };
    let root_matches = snapshot.exact_matches(&root_component);
    if root_matches.len() != 1 {
        return unresolved_component_transform(
            snapshot,
            DiscoveryOutcome::Unsupported {
                diagnostic: format!(
                    "component-transform discovery requires exactly one Engine.Actor::RootComponent declaration; captured {}",
                    root_matches.len()
                ),
            },
        );
    }
    let root_property = root_matches[0].property;
    if root_property.size < 8
        || root_property.size > MAX_ROOT_COMPONENT_STORAGE_SIZE
        || !root_property.size.is_multiple_of(8)
    {
        return unresolved_component_transform(
            snapshot,
            DiscoveryOutcome::Unsupported {
                diagnostic: format!(
                    "exact Engine.Actor::RootComponent declaration size {} is not an eight-byte-aligned bounded pointer storage size from 8 through {MAX_ROOT_COMPONENT_STORAGE_SIZE}",
                    root_property.size
                ),
            },
        );
    }

    let scene_component_identity = AggregateIdentity {
        package: "Engine".into(),
        owner_kind: AggregateKind::Class,
        owner: "SceneComponent".into(),
    };
    let Some(scene_component) = snapshot.aggregate(&scene_component_identity) else {
        return unresolved_component_transform(
            snapshot,
            DiscoveryOutcome::Unsupported {
                diagnostic:
                    "SDK Snapshot does not contain the exact Engine.SceneComponent aggregate".into(),
            },
        );
    };
    let mut location_selectors = ["RelativeLocation", "RelativeTranslation"]
        .into_iter()
        .filter_map(|property| {
            let selector = SdkSelector {
                package: "Engine".into(),
                owner_kind: AggregateKind::Class,
                owner: "SceneComponent".into(),
                property: property.into(),
            };
            match snapshot.exact_matches(&selector).as_slice() {
                [resolved]
                    if resolved.property.cpp_type == "FVector" && resolved.property.size == 12 =>
                {
                    Some((selector, resolved.property.offset))
                }
                _ => None,
            }
        })
        .collect::<Vec<_>>();
    location_selectors
        .sort_by(|left, right| (left.1, &left.0.property).cmp(&(right.1, &right.0.property)));
    if location_selectors.is_empty() {
        return unresolved_component_transform(
            snapshot,
            DiscoveryOutcome::Unsupported {
                diagnostic: "component-transform discovery requires one exact FVector SceneComponent relative-location declaration (RelativeLocation or RelativeTranslation)".into(),
            },
        );
    }

    let transform_identity = AggregateIdentity {
        package: "CoreUObject".into(),
        owner_kind: AggregateKind::Struct,
        owner: "Transform".into(),
    };
    let Some(transform) = snapshot.aggregate(&transform_identity) else {
        return unresolved_component_transform(
            snapshot,
            DiscoveryOutcome::Unsupported {
                diagnostic:
                    "SDK Snapshot does not contain the exact CoreUObject.Transform aggregate".into(),
            },
        );
    };
    let transform_members = [
        ("Rotation", "FQuat", 16u32),
        ("Translation", "FVector", 12u32),
        ("Scale3D", "FVector", 12u32),
    ]
    .into_iter()
    .map(|(property, cpp_type, size)| {
        let selector = SdkSelector {
            package: "CoreUObject".into(),
            owner_kind: AggregateKind::Struct,
            owner: "Transform".into(),
            property: property.into(),
        };
        let matches = snapshot.exact_matches(&selector);
        match matches.as_slice() {
            [resolved]
                if resolved.property.cpp_type == cpp_type && resolved.property.size == size =>
            {
                Ok((selector, resolved.property.offset))
            }
            _ => Err(format!(
                "exact CoreUObject.Transform::{property} declaration did not resolve once with type {cpp_type} and size {size}"
            )),
        }
    })
    .collect::<Result<Vec<_>, _>>();
    let transform_members = match transform_members {
        Ok(members) => members,
        Err(diagnostic) => {
            return unresolved_component_transform(
                snapshot,
                DiscoveryOutcome::Unsupported { diagnostic },
            );
        }
    };
    if transform.size < 44
        || transform.size > 256
        || scene_component.size == 0
        || scene_component.size > MAX_RUNTIME_AGGREGATE_SIZE
        || !transform.alignment.is_power_of_two()
        || transform.alignment < 4
        || transform.alignment > 64
    {
        return unresolved_component_transform(
            snapshot,
            DiscoveryOutcome::Unsupported {
                diagnostic: format!(
                    "captured CoreUObject.Transform grammar has unsupported size/alignment {}/{}",
                    transform.size, transform.alignment
                ),
            },
        );
    }

    let actor_classes = match captured_class_addresses(snapshot, objects, "Engine", "Actor") {
        Ok(classes) => classes,
        Err(error) => {
            return unresolved_component_transform(
                snapshot,
                DiscoveryOutcome::Unsupported {
                    diagnostic: format!("derive exact captured Actor class identities: {error:#}"),
                },
            );
        }
    };
    let scene_component_classes =
        match captured_class_addresses(snapshot, objects, "Engine", "SceneComponent") {
            Ok(classes) => classes,
            Err(error) => {
                return unresolved_component_transform(
                    snapshot,
                    DiscoveryOutcome::Unsupported {
                        diagnostic: format!(
                            "derive exact captured SceneComponent class identities: {error:#}"
                        ),
                    },
                );
            }
        };

    let actor_samples = selected_actor_addresses
        .iter()
        .filter_map(|address| objects.get(*address))
        .filter(|object| actor_classes.contains(&object.class_ptr))
        .take(sampling.component_sample_limit)
        .collect::<Vec<_>>();
    if actor_samples.len() < 2 {
        return unresolved_component_transform(
            snapshot,
            DiscoveryOutcome::Missing {
                diagnostic: format!(
                    "component-transform discovery requires at least two retained exact Actor instances; captured {}",
                    actor_samples.len()
                ),
            },
        );
    }

    let mut samples = Vec::new();
    let mut read_failure = None;
    for actor in actor_samples {
        let mut component_candidates = Vec::new();
        for member_offset in (0..=root_property.size - 8).step_by(8) {
            let address = match actor
                .addr
                .checked_add(root_property.offset as u64)
                .and_then(|address| address.checked_add(member_offset as u64))
            {
                Some(address) => address,
                None => {
                    read_failure = Some(format!(
                        "Actor::RootComponent storage address overflowed for retained actor 0x{:016X}",
                        actor.addr
                    ));
                    break;
                }
            };
            let raw = match read_exact(
                memory,
                address,
                8,
                &format!(
                    "exact Actor::RootComponent pointer component 0x{member_offset:X} for retained actor 0x{:016X}",
                    actor.addr
                ),
            ) {
                Ok(bytes) => read_u64(&bytes, 0),
                Err(error) => {
                    read_failure = Some(error);
                    break;
                }
            };
            let component = decrypt.decrypt_ptr(raw);
            if is_exact_instance(objects, component, &scene_component_classes)
                && retained_outer_chain_reaches(objects, component, actor.addr)
            {
                component_candidates.push(component);
            }
        }
        if read_failure.is_some() {
            break;
        }
        match component_candidates.as_slice() {
            [component] => samples.push((actor.addr, *component)),
            [] => {}
            _ => {
                return unresolved_component_transform(
                    snapshot,
                    DiscoveryOutcome::Ambiguous {
                        diagnostic: format!(
                            "exact Actor::RootComponent storage for retained actor 0x{:016X} decoded to {} exact owned SceneComponent instances",
                            actor.addr,
                            component_candidates.len()
                        ),
                    },
                );
            }
        }
    }
    if let Some(diagnostic) = read_failure {
        return unresolved_component_transform(
            snapshot,
            DiscoveryOutcome::ReadFailed { diagnostic },
        );
    }
    if samples.len() < 2 {
        return unresolved_component_transform(
            snapshot,
            DiscoveryOutcome::Missing {
                diagnostic: format!(
                    "fewer than two retained Actor -> exact owned SceneComponent samples survived exact RootComponent resolution (survived {})",
                    samples.len()
                ),
            },
        );
    }

    let reflected_location_offsets = location_selectors
        .iter()
        .map(|(_, offset)| *offset)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let mut discovery = discover_component_transform(
        memory,
        ComponentTransformProbe {
            samples: &samples,
            objects,
            actor_class_addresses: &actor_classes,
            scene_component_class_addresses: &scene_component_classes,
            component_window: CandidateWindow {
                start: 0,
                end_exclusive: scene_component.size,
                alignment: transform.alignment,
            },
            reflected_location_offsets: &reflected_location_offsets,
            transform_size: transform.size,
            transform_alignment: transform.alignment,
            transform_rotation_member_offset: transform_members[0].1,
            transform_translation_member_offset: transform_members[1].1,
            transform_scale_member_offset: transform_members[2].1,
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
        },
    );
    let root_anchor = SemanticAnchor::RuntimeOwnershipChain {
        description: "multiple retained exact Actor instances -> exact reflected Actor::RootComponent storage -> exact owned SceneComponent instances".into(),
    };
    for record in [
        &mut discovery.component_to_world,
        &mut discovery.root_component_translation,
    ] {
        record.anchors.push(root_anchor.clone());
        record.dependencies = vec![
            DiscoveryDependency {
                discovery: DiscoveryReference::Runtime(RuntimeOffsetId::ActorsArray),
                build: snapshot.provenance.build.clone(),
                capture_id: snapshot.provenance.capture_id.clone(),
            },
            DiscoveryDependency {
                discovery: DiscoveryReference::ExactDeclaration(root_component.clone()),
                build: snapshot.provenance.build.clone(),
                capture_id: snapshot.provenance.capture_id.clone(),
            },
        ];
        record
            .dependencies
            .extend(
                location_selectors
                    .iter()
                    .map(|(selector, _)| DiscoveryDependency {
                        discovery: DiscoveryReference::ExactDeclaration(selector.clone()),
                        build: snapshot.provenance.build.clone(),
                        capture_id: snapshot.provenance.capture_id.clone(),
                    }),
            );
        record
            .dependencies
            .extend(
                transform_members
                    .iter()
                    .map(|(selector, _)| DiscoveryDependency {
                        discovery: DiscoveryReference::ExactDeclaration(selector.clone()),
                        build: snapshot.provenance.build.clone(),
                        capture_id: snapshot.provenance.capture_id.clone(),
                    }),
            );
    }
    discovery
}

pub fn discover_component_transform(
    memory: &impl MemoryReader,
    probe: ComponentTransformProbe<'_>,
) -> ComponentTransformDiscovery {
    let samples_supported = (2..=MAX_COMPONENT_TRANSFORM_SAMPLES).contains(&probe.samples.len())
        && !probe.actor_class_addresses.is_empty()
        && !probe.scene_component_class_addresses.is_empty();
    let grammar_supported = probe.component_window.start < probe.component_window.end_exclusive
        && probe.component_window.end_exclusive <= MAX_RUNTIME_AGGREGATE_SIZE
        && probe.component_window.alignment.is_power_of_two()
        && probe.component_window.alignment >= 4
        && probe.component_window.alignment <= 64
        && probe.transform_size >= 44
        && probe.transform_alignment == probe.component_window.alignment
        && probe.transform_rotation_member_offset.saturating_add(16) <= probe.transform_size
        && probe.transform_translation_member_offset.saturating_add(12) <= probe.transform_size
        && probe.transform_scale_member_offset.saturating_add(12) <= probe.transform_size
        && !probe.reflected_location_offsets.is_empty()
        && probe
            .reflected_location_offsets
            .iter()
            .all(|offset| offset.saturating_add(12) <= probe.component_window.end_exclusive);
    if !samples_supported || !grammar_supported {
        return component_transform_discovery(
            &probe,
            DiscoveryOutcome::Unsupported {
                diagnostic: "component-transform discovery requires at least two exact Actor/SceneComponent samples, nonempty exact class identities, bounded reflected location members, and a coherent captured FTransform grammar".into(),
            },
            Vec::new(),
            0,
        );
    }
    if !probe.samples.iter().all(|(actor, component)| {
        is_exact_instance(probe.objects, *actor, probe.actor_class_addresses)
            && is_exact_instance(
                probe.objects,
                *component,
                probe.scene_component_class_addresses,
            )
            && retained_outer_chain_reaches(probe.objects, *component, *actor)
    }) {
        return component_transform_discovery(
            &probe,
            DiscoveryOutcome::Missing {
                diagnostic: "one or more transform samples is not an exact retained Actor -> owned SceneComponent pair".into(),
            },
            Vec::new(),
            0,
        );
    }

    let mut component_bytes = BTreeMap::<u64, Vec<u8>>::new();
    for &(_, component) in probe.samples {
        if component_bytes.contains_key(&component) {
            continue;
        }
        match read_member_window(
            memory,
            component,
            probe.component_window,
            "SceneComponent complete captured aggregate window",
        ) {
            Ok(bytes) => {
                component_bytes.insert(component, bytes);
            }
            Err(diagnostic) => {
                return component_transform_discovery(
                    &probe,
                    DiscoveryOutcome::ReadFailed { diagnostic },
                    Vec::new(),
                    0,
                );
            }
        }
    }

    let mut examined = 0u32;
    let mut candidates = Vec::new();
    let first_offset = align_up(probe.component_window.start, probe.transform_alignment);
    let end = probe
        .component_window
        .end_exclusive
        .saturating_sub(probe.transform_size)
        .saturating_add(1);
    for transform_offset in (first_offset..end).step_by(probe.transform_alignment as usize) {
        for &reflected_location_offset in probe.reflected_location_offsets {
            examined = examined.saturating_add(1);
            let observations = probe
                .samples
                .iter()
                .map(|(_, component)| {
                    let bytes = &component_bytes[component];
                    let base = (transform_offset - probe.component_window.start) as usize;
                    let transform = &bytes[base..base + probe.transform_size as usize];
                    let rotation =
                        read_float4(transform, probe.transform_rotation_member_offset as usize);
                    let translation = read_float3(
                        transform,
                        probe.transform_translation_member_offset as usize,
                    );
                    let scale =
                        read_float3(transform, probe.transform_scale_member_offset as usize);
                    let reflected_location = read_float3(
                        bytes,
                        (reflected_location_offset - probe.component_window.start) as usize,
                    );
                    (
                        rotation.iter().all(|value| value.is_finite())
                            && translation.iter().all(|value| value.is_finite())
                            && scale.iter().all(|value| value.is_finite())
                            && nondegenerate_quaternion(rotation)
                            && nondegenerate_scale(scale)
                            && vectors_agree(translation, reflected_location),
                        translation.map(f32::to_bits),
                    )
                })
                .collect::<Vec<_>>();
            let distinct_locations = observations
                .iter()
                .map(|(_, location)| *location)
                .collect::<BTreeSet<_>>();
            if observations.iter().all(|(valid, _)| *valid) && distinct_locations.len() >= 2 {
                candidates.push(ComponentTransformCandidate {
                    transform_offset,
                    translation_member_offset: probe.transform_translation_member_offset,
                    reflected_location_offset,
                    sample_count: probe.samples.len().try_into().unwrap_or(u32::MAX),
                    distinct_location_count: distinct_locations
                        .len()
                        .try_into()
                        .unwrap_or(u32::MAX),
                });
            }
        }
    }

    let viable = candidates.len().try_into().unwrap_or(u32::MAX);
    let outcome = if candidates.is_empty() {
        DiscoveryOutcome::Missing {
            diagnostic: format!(
                "no common transform-shaped region agreed with exact reflected SceneComponent relative-location state across {} independent Actor/RootComponent samples and {examined} common layout candidates",
                probe.samples.len()
            ),
        }
    } else if candidates.len() > 1 {
        DiscoveryOutcome::Ambiguous {
            diagnostic: format!(
                "{} common transform-shaped regions agreed across every independent Actor/RootComponent sample: {}",
                candidates.len(),
                candidates
                    .iter()
                    .map(|candidate| format!(
                        "transform=0x{:X}/translation=0x{:X}/reflected_location=0x{:X}",
                        candidate.transform_offset,
                        candidate.translation_member_offset,
                        candidate.reflected_location_offset
                    ))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    } else {
        DiscoveryOutcome::Unique {
            value: RuntimeDiscoveryValue::TransformField {
                transform_offset: candidates[0].transform_offset,
                translation_member_offset: candidates[0].translation_member_offset,
            },
        }
    };
    component_transform_discovery(&probe, outcome, candidates, examined.max(viable))
}

fn component_transform_discovery(
    probe: &ComponentTransformProbe<'_>,
    outcome: DiscoveryOutcome<RuntimeDiscoveryValue>,
    candidates: Vec<ComponentTransformCandidate>,
    examined: u32,
) -> ComponentTransformDiscovery {
    let viable = candidates.len().try_into().unwrap_or(u32::MAX);
    let accepted = u32::from(
        candidates.len() == 1 && outcome.status() == crate::sdk_snapshot::DiscoveryStatus::Unique,
    );
    let validations = candidates.first().filter(|_| accepted == 1).map_or_else(
        Vec::new,
        |candidate| {
            vec![
                ValidationEvidence {
                    predicate: ValidationPredicate::ExactClassMembership,
                    sample_count: candidate.sample_count.saturating_mul(2),
                    passed_count: candidate.sample_count.saturating_mul(2),
                    detail: "every selected pair is a retained exact Actor and exact owned SceneComponent instance".into(),
                },
                ValidationEvidence {
                    predicate: ValidationPredicate::OuterChainAcyclic,
                    sample_count: candidate.sample_count,
                    passed_count: candidate.sample_count,
                    detail: "every selected RootComponent has a retained acyclic outer chain that reaches its Actor".into(),
                },
                ValidationEvidence {
                    predicate: ValidationPredicate::TransformTranslationAgreement,
                    sample_count: candidate.sample_count,
                    passed_count: candidate.sample_count,
                    detail: format!(
                        "the selected common FTransform-shaped region has finite nondegenerate quaternion/scale members and its translation agrees component-wise with exact reflected relative-location state for every independent component across {} distinct locations",
                        candidate.distinct_location_count
                    ),
                },
            ]
        },
    );
    let projected_outcome = match (&outcome, candidates.as_slice()) {
        (DiscoveryOutcome::Unique { .. }, [candidate]) => DiscoveryOutcome::Unique {
            value: RuntimeDiscoveryValue::TransformField {
                transform_offset: candidate.transform_offset,
                translation_member_offset: candidate.translation_member_offset,
            },
        },
        (DiscoveryOutcome::Missing { diagnostic }, _) => DiscoveryOutcome::Missing {
            diagnostic: diagnostic.clone(),
        },
        (DiscoveryOutcome::Ambiguous { diagnostic }, _) => DiscoveryOutcome::Ambiguous {
            diagnostic: diagnostic.clone(),
        },
        (DiscoveryOutcome::Unsupported { diagnostic }, _) => DiscoveryOutcome::Unsupported {
            diagnostic: diagnostic.clone(),
        },
        (DiscoveryOutcome::ReadFailed { diagnostic }, _) => DiscoveryOutcome::ReadFailed {
            diagnostic: diagnostic.clone(),
        },
        _ => DiscoveryOutcome::Unsupported {
            diagnostic:
                "component-transform discovery produced inconsistent internal candidate state"
                    .into(),
        },
    };
    let record = |id| {
        let path = projected_outcome
            .value()
            .and_then(|value| match (id, value) {
                (
                    RuntimeOffsetId::ComponentToWorld,
                    RuntimeDiscoveryValue::TransformField {
                        transform_offset, ..
                    },
                ) => Some(RuntimePathRecipe {
                    edges: vec![RuntimePathEdge {
                        source: RuntimePathRole::SceneComponent,
                        destination: RuntimePathRole::ComponentTransform,
                        location: RuntimePathLocation::MemberOffset(*transform_offset),
                        pointer_recipe: RuntimePointerRecipe::Raw,
                        transition: RuntimeTransitionKind::Inline,
                    }],
                    array: None,
                }),
                (
                    RuntimeOffsetId::RootComponentTranslation,
                    RuntimeDiscoveryValue::TransformField {
                        transform_offset,
                        translation_member_offset,
                    },
                ) => Some(RuntimePathRecipe {
                    edges: vec![
                        RuntimePathEdge {
                            source: RuntimePathRole::SceneComponent,
                            destination: RuntimePathRole::ComponentTransform,
                            location: RuntimePathLocation::MemberOffset(*transform_offset),
                            pointer_recipe: RuntimePointerRecipe::Raw,
                            transition: RuntimeTransitionKind::Inline,
                        },
                        RuntimePathEdge {
                            source: RuntimePathRole::ComponentTransform,
                            destination: RuntimePathRole::RootComponentTranslation,
                            location: RuntimePathLocation::MemberOffset(*translation_member_offset),
                            pointer_recipe: RuntimePointerRecipe::Raw,
                            transition: RuntimeTransitionKind::Inline,
                        },
                    ],
                    array: None,
                }),
                _ => None,
            });
        RuntimeDiscoveryRecord {
        id,
        outcome: projected_outcome.clone(),
        build: probe.build.clone(),
        capture_id: probe.capture_id.clone(),
        runtime_refresh_id: None,
        accounting: CandidateAccounting {
            examined,
            viable,
            accepted,
        },
        anchors: vec![
            SemanticAnchor::ExactClassName {
                full_name: "/Script/Engine.SceneComponent".into(),
            },
            SemanticAnchor::RuntimeValueInvariant {
                description: "exactly one common transform-shaped layout must survive across multiple independent exact Actor RootComponents, with translation agreeing with exact reflected SceneComponent relative-location state".into(),
            },
        ],
        validations: validations.clone(),
        dependencies: Vec::new(),
        path,
    }
    };
    ComponentTransformDiscovery {
        component_to_world: record(RuntimeOffsetId::ComponentToWorld),
        root_component_translation: record(RuntimeOffsetId::RootComponentTranslation),
        samples: if accepted == 1 {
            probe
                .samples
                .iter()
                .map(|&(actor_address, component_address)| ActorComponentPair {
                    actor_address,
                    component_address,
                })
                .collect()
        } else {
            Vec::new()
        },
    }
}

fn unresolved_component_transform(
    snapshot: &SdkSnapshot,
    outcome: DiscoveryOutcome<RuntimeDiscoveryValue>,
) -> ComponentTransformDiscovery {
    let empty_classes = BTreeSet::new();
    component_transform_discovery(
        &ComponentTransformProbe {
            samples: &[],
            objects: &ObjectSnapshot::from_entries(Vec::new()),
            actor_class_addresses: &empty_classes,
            scene_component_class_addresses: &empty_classes,
            component_window: CandidateWindow {
                start: 0,
                end_exclusive: 0,
                alignment: 1,
            },
            reflected_location_offsets: &[],
            transform_size: 0,
            transform_alignment: 1,
            transform_rotation_member_offset: 0,
            transform_translation_member_offset: 0,
            transform_scale_member_offset: 0,
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
        },
        outcome,
        Vec::new(),
        0,
    )
}

pub fn discover_component_velocity_from_transform(
    memory: &impl MemoryReader,
    decrypt: &impl PointerDecrypt,
    objects: &ObjectSnapshot,
    snapshot: &SdkSnapshot,
    transform: &ComponentTransformDiscovery,
    sampling: crate::capture_profile::RuntimeSampling,
) -> RuntimeDiscoveryRecord {
    let transform_value = match (
        transform.component_to_world.outcome.value(),
        transform.root_component_translation.outcome.value(),
    ) {
        (
            Some(RuntimeDiscoveryValue::TransformField {
                transform_offset,
                translation_member_offset,
            }),
            Some(RuntimeDiscoveryValue::TransformField {
                transform_offset: root_transform_offset,
                translation_member_offset: root_translation_member_offset,
            }),
        ) if transform_offset == root_transform_offset
            && translation_member_offset == root_translation_member_offset =>
        {
            (*transform_offset, *translation_member_offset)
        }
        _ => {
            return unresolved_component_velocity(
                snapshot,
                DiscoveryOutcome::Unsupported {
                    diagnostic: "component-velocity discovery requires the current capture's unique and internally consistent ComponentToWorld/RootComponentTranslation discovery".into(),
                },
            );
        }
    };
    let root_component = SdkSelector {
        package: "Engine".into(),
        owner_kind: AggregateKind::Class,
        owner: "Actor".into(),
        property: "RootComponent".into(),
    };
    let root_matches = snapshot.exact_matches(&root_component);
    let root_property = match root_matches.as_slice() {
        [resolved]
            if resolved.property.size >= 8
                && resolved.property.size <= MAX_ROOT_COMPONENT_STORAGE_SIZE
                && resolved.property.size % 8 == 0 =>
        {
            resolved.property
        }
        _ => {
            return unresolved_component_velocity(
                snapshot,
                DiscoveryOutcome::Unsupported {
                    diagnostic: format!(
                        "component-velocity discovery requires exactly one bounded exact Engine.Actor::RootComponent declaration; captured {}",
                        root_matches.len()
                    ),
                },
            );
        }
    };
    let scene_component = match snapshot.aggregate(&AggregateIdentity {
        package: "Engine".into(),
        owner_kind: AggregateKind::Class,
        owner: "SceneComponent".into(),
    }) {
        Some(aggregate) if aggregate.size > 0 && aggregate.size <= MAX_RUNTIME_AGGREGATE_SIZE => {
            aggregate
        }
        _ => {
            return unresolved_component_velocity(
                snapshot,
                DiscoveryOutcome::Unsupported {
                    diagnostic: format!(
                        "component-velocity discovery requires an exact captured Engine.SceneComponent aggregate no larger than {MAX_RUNTIME_AGGREGATE_SIZE} bytes"
                    ),
                },
            );
        }
    };
    let actor_classes = match captured_class_addresses(snapshot, objects, "Engine", "Actor") {
        Ok(classes) => classes,
        Err(error) => {
            return unresolved_component_velocity(
                snapshot,
                DiscoveryOutcome::Unsupported {
                    diagnostic: format!("derive exact captured Actor class identities: {error:#}"),
                },
            );
        }
    };
    let scene_component_classes =
        match captured_class_addresses(snapshot, objects, "Engine", "SceneComponent") {
            Ok(classes) => classes,
            Err(error) => {
                return unresolved_component_velocity(
                    snapshot,
                    DiscoveryOutcome::Unsupported {
                        diagnostic: format!(
                            "derive exact captured SceneComponent class identities: {error:#}"
                        ),
                    },
                );
            }
        };
    let samples = transform
        .samples
        .iter()
        .copied()
        .take(sampling.component_sample_limit)
        .collect::<Vec<_>>();
    if samples.len() < 2 {
        return unresolved_component_velocity(
            snapshot,
            DiscoveryOutcome::Missing {
                diagnostic: format!(
                    "component-velocity discovery requires at least two independently validated Actor/RootComponent identities from ComponentToWorld discovery; captured {}",
                    samples.len()
                ),
            },
        );
    }

    let requests = samples
        .iter()
        .flat_map(|sample| {
            [
                (sample.component_address, scene_component.size as usize),
                (
                    sample.actor_address + root_property.offset as u64,
                    root_property.size as usize,
                ),
            ]
        })
        .collect::<Vec<_>>();
    let epoch_one = CapturedRanges::capture(memory, &requests);
    let epoch_one_completed = std::time::Instant::now();
    std::thread::sleep(std::time::Duration::from_millis(
        sampling.temporal_interval_millis,
    ));
    let epoch_two = CapturedRanges::capture(memory, &requests);
    let elapsed_nanos = epoch_one_completed
        .elapsed()
        .as_nanos()
        .try_into()
        .unwrap_or(u64::MAX);
    let mut record = discover_component_velocity_with_decrypt(
        &epoch_one,
        &epoch_two,
        decrypt,
        ComponentVelocityProbe {
            samples: &samples,
            objects,
            actor_class_addresses: &actor_classes,
            scene_component_class_addresses: &scene_component_classes,
            root_component_offset: root_property.offset,
            root_component_storage_size: root_property.size,
            component_window: CandidateWindow {
                start: 0,
                end_exclusive: scene_component.size,
                alignment: 4,
            },
            transform_offset: transform_value.0,
            translation_member_offset: transform_value.1,
            elapsed_nanos,
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
        },
    );
    record.dependencies = vec![
        runtime_dependency(snapshot, RuntimeOffsetId::ComponentToWorld),
        runtime_dependency(snapshot, RuntimeOffsetId::RootComponentTranslation),
        DiscoveryDependency {
            discovery: DiscoveryReference::ExactDeclaration(root_component),
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
        },
    ];
    record
}

const MAX_PROJECTILE_STATE_WINDOW_BYTES: usize = 0x40;
const MAX_PROJECTILE_STATE_OFFSET: u32 = 0x4000;

/// Locate the exact SDK-reflected `TslProjectile::TimeTillExplosion` member so
/// its offset can anchor the projectile owner in code.
fn reflected_time_till_explosion(snapshot: &SdkSnapshot) -> Option<(SdkSelector, u32)> {
    let mut fallback: Option<(SdkSelector, u32)> = None;
    for aggregate in snapshot.aggregates() {
        if let Some(property) = aggregate
            .properties
            .iter()
            .find(|property| property.name == "TimeTillExplosion")
        {
            let selector = SdkSelector {
                package: aggregate.package.clone(),
                owner_kind: aggregate.kind,
                owner: aggregate.name.clone(),
                property: property.name.clone(),
            };
            if aggregate.name == "TslProjectile" {
                return Some((selector, property.offset));
            }
            fallback.get_or_insert((selector, property.offset));
        }
    }
    fallback
}

/// Scan `.text` for `movss xmm, [proj + time_till_explosion]` reads and, for
/// each, recover the immediately preceding `cmp byte [proj + X]` impact guard on
/// the same base register. `X` is the candidate ExplodeState offset. Returns the
/// number of examined reflected-anchored code clusters and the distinct
/// candidate offsets. Working from the reflected sibling keeps the owner exact
/// and the recovered offset build-agnostic.
fn scan_projectile_explode_state_offsets(
    module: &crate::bootstrap::CapturedModule,
    time_till_explosion: u32,
) -> (u32, BTreeSet<u32>) {
    use iced_x86::{Decoder, DecoderOptions, Mnemonic, OpKind, Register};

    let Some(section) = module
        .sections
        .iter()
        .find(|section| section.name == ".text")
    else {
        return (0, BTreeSet::new());
    };
    let bytes = &section.bytes;
    let displacement = time_till_explosion.to_le_bytes();
    let mut examined = 0u32;
    let mut offsets = BTreeSet::new();

    // Locate `F3 [REX] 0F 10 <modrm> <disp32 == time_till_explosion>` movss reads.
    let mut cursor = 0usize;
    while cursor + 4 <= bytes.len() {
        let Some(relative) = bytes[cursor..]
            .windows(4)
            .position(|window| window == displacement)
        else {
            break;
        };
        let displacement_at = cursor + relative;
        cursor = displacement_at + 1;
        // The `movss` opcode + modrm occupy 4 bytes (no REX) or 5 bytes (REX)
        // before the disp32. Only `[base + disp32]` addressing (mod == 0b10,
        // rm != rsp/rbp special forms) carries a plain base displacement here.
        let movss_at = if displacement_at >= 4
            && bytes[displacement_at - 4] == 0xF3
            && bytes[displacement_at - 3] == 0x0F
            && bytes[displacement_at - 2] == 0x10
        {
            displacement_at - 4
        } else if displacement_at >= 5
            && bytes[displacement_at - 5] == 0xF3
            && (0x40..=0x4F).contains(&bytes[displacement_at - 4])
            && bytes[displacement_at - 3] == 0x0F
            && bytes[displacement_at - 2] == 0x10
        {
            displacement_at - 5
        } else {
            continue;
        };
        let movss_rva = section.rva.saturating_add(movss_at as u32);
        let mut decoder = Decoder::with_ip(
            64,
            &bytes[movss_at..],
            u64::from(movss_rva),
            DecoderOptions::NONE,
        );
        if !decoder.can_decode() {
            continue;
        }
        let movss = decoder.decode();
        if movss.is_invalid()
            || movss.mnemonic() != Mnemonic::Movss
            || movss.op0_kind() != OpKind::Register
            || movss.op1_kind() != OpKind::Memory
            || movss.memory_base() == Register::RIP
            || movss.memory_index() != Register::None
            || u32::try_from(movss.memory_displacement64()).ok() != Some(time_till_explosion)
        {
            continue;
        }
        let base = movss.memory_base();
        if base == Register::None {
            continue;
        }
        examined += 1;
        if let Some(offset) = explode_state_guard_before(section, movss_at, movss_rva, base) {
            offsets.insert(offset);
        }
    }
    (examined, offsets)
}

/// Decode a bounded window before `movss_at` and return the displacement of the
/// first `cmp byte [base + X]` guard reached on the way to the movss, but only
/// when at least two distinct byte guards precede the movss in the same aligned
/// cluster. This filters out code sites where a single unrelated guard (e.g., a
/// different flag check) happens to precede the TimeTillExplosion read.
fn explode_state_guard_before(
    section: &crate::bootstrap::ExecutableSection,
    movss_at: usize,
    movss_rva: u32,
    base: iced_x86::Register,
) -> Option<u32> {
    use iced_x86::{Decoder, DecoderOptions, Mnemonic, OpKind};

    let bytes = &section.bytes;
    let window_start = movss_at.saturating_sub(MAX_PROJECTILE_STATE_WINDOW_BYTES);
    for start in window_start..movss_at {
        let mut decoder = Decoder::with_ip(
            64,
            &bytes[start..movss_at],
            u64::from(section.rva.saturating_add(start as u32)),
            DecoderOptions::NONE,
        );
        let mut guards: Vec<u32> = Vec::new();
        let mut aligned = false;
        while decoder.can_decode() {
            let instruction = decoder.decode();
            if instruction.is_invalid() {
                break;
            }
            if instruction.next_ip() > u64::from(movss_rva) {
                break;
            }
            if instruction.mnemonic() == Mnemonic::Cmp
                && instruction.op0_kind() == OpKind::Memory
                && instruction.memory_base() == base
                && instruction.memory_index() == iced_x86::Register::None
                && instruction.memory_size().size() == 1
                && let Ok(displacement) = u32::try_from(instruction.memory_displacement64())
                && displacement > 0
                && displacement < MAX_PROJECTILE_STATE_OFFSET
                && !guards.contains(&displacement)
            {
                guards.push(displacement);
            }
            if instruction.next_ip() == u64::from(movss_rva) {
                aligned = true;
                break;
            }
        }
        if aligned && guards.len() >= 2 {
            return guards.first().copied();
        }
    }
    None
}

/// Recover the unreflected `ATslProjectile::ExplodeState` native byte offset.
///
/// The field is a lifecycle byte that is almost always zero and only changes on
/// an active explosion, so it cannot be discovered by sampling live state during
/// a bounded capture. It is instead code-anchored: the impact path guards on
/// `cmp byte [proj + ExplodeState]` in the same basic block that later reads the
/// reflected `TimeTillExplosion` via `movss xmm, [proj + TimeTillExplosion]`.
/// Matching that movss displacement to the exact SDK-reflected
/// `TslProjectile::TimeTillExplosion` offset proves the base is an
/// `ATslProjectile`, and the guard displacement is ExplodeState. Requiring
/// exactly one distinct guard displacement across every reflected-anchored
/// cluster keeps the result fail-closed.
pub fn discover_projectile_explode_state(
    module: &crate::bootstrap::CapturedModule,
    snapshot: &SdkSnapshot,
) -> RuntimeDiscoveryRecord {
    let build = snapshot.provenance.build.clone();
    let capture_id = snapshot.provenance.capture_id.clone();
    let unsupported = |diagnostic: String, examined: u32, viable: u32| RuntimeDiscoveryRecord {
        id: RuntimeOffsetId::ProjectileExplodeState,
        outcome: DiscoveryOutcome::Unsupported { diagnostic },
        build: build.clone(),
        capture_id: capture_id.clone(),
        runtime_refresh_id: None,
        accounting: CandidateAccounting {
            examined,
            viable,
            accepted: 0,
        },
        anchors: Vec::new(),
        validations: Vec::new(),
        dependencies: Vec::new(),
        path: None,
    };

    let Some((owner_selector, time_till_explosion)) = reflected_time_till_explosion(snapshot)
    else {
        return unsupported(
            "no reflected TslProjectile::TimeTillExplosion is available to anchor the projectile owner"
                .into(),
            0,
            0,
        );
    };

    let (examined, offsets) = scan_projectile_explode_state_offsets(module, time_till_explosion);
    match offsets.iter().copied().collect::<Vec<_>>().as_slice() {
        [] => unsupported(
            format!(
                "no `cmp byte [proj + X]` impact guard accompanies a reflected TimeTillExplosion (+0x{time_till_explosion:X}) read across {examined} examined code clusters"
            ),
            examined,
            0,
        ),
        [offset] => {
            let offset = *offset;
            RuntimeDiscoveryRecord {
                id: RuntimeOffsetId::ProjectileExplodeState,
                outcome: DiscoveryOutcome::Unique {
                    value: RuntimeDiscoveryValue::MemberOffset { offset },
                },
                build,
                capture_id: capture_id.clone(),
                runtime_refresh_id: None,
                accounting: CandidateAccounting {
                    examined,
                    viable: 1,
                    accepted: 1,
                },
                anchors: vec![
                    SemanticAnchor::ExactClassName {
                        full_name: "/Script/TslGame.TslProjectile".into(),
                    },
                    SemanticAnchor::RuntimeValueInvariant {
                        description: format!(
                            "impact-path guard `cmp byte [proj + 0x{offset:X}]` precedes the reflected TimeTillExplosion read `movss [proj + 0x{time_till_explosion:X}]` in the same code cluster, proving the base is an exact ATslProjectile"
                        ),
                    },
                ],
                validations: vec![
                    ValidationEvidence {
                        predicate: ValidationPredicate::ExactClassMembership,
                        sample_count: 1,
                        passed_count: 1,
                        detail: format!(
                            "the byte guard shares its base register with a movss that reads the exact reflected TslProjectile::TimeTillExplosion at +0x{time_till_explosion:X}"
                        ),
                    },
                    ValidationEvidence {
                        predicate: ValidationPredicate::CandidateExecutableStructure,
                        sample_count: 1,
                        passed_count: 1,
                        detail: format!(
                            "exactly one distinct byte-guard displacement (0x{offset:X}) survives across {examined} reflected-anchored projectile code clusters"
                        ),
                    },
                ],
                dependencies: vec![DiscoveryDependency {
                    discovery: DiscoveryReference::ExactDeclaration(owner_selector),
                    build: snapshot.provenance.build.clone(),
                    capture_id,
                }],
                // Detached recipe for a code-anchored class-relative field: from the
                // exact ATslProjectile (Actor base), the ExplodeState byte is an
                // inline member at the discovered displacement. The exact-class
                // identity is carried by the anchors/dependency, not the geometry.
                path: Some(RuntimePathRecipe {
                    edges: vec![RuntimePathEdge {
                        source: RuntimePathRole::Actor,
                        destination: RuntimePathRole::ProjectileExplodeState,
                        location: RuntimePathLocation::MemberOffset(offset),
                        pointer_recipe: RuntimePointerRecipe::Raw,
                        transition: RuntimeTransitionKind::Inline,
                    }],
                    array: None,
                }),
            }
        }
        ambiguous => unsupported(
            format!(
                "{} distinct byte-guard displacements accompany the reflected TimeTillExplosion read; the ExplodeState owner is ambiguous",
                ambiguous.len()
            ),
            examined,
            u32::try_from(ambiguous.len()).unwrap_or(u32::MAX),
        ),
    }
}

/// Byte-mask that recognizes a single UItem override-float getter/setter
/// prelude. The eight sibling members at UItem's override-float cluster share
/// this exact 18-byte prefix; only bytes 3..7 (the ItemDefinition-pointer
/// disp32) vary between builds, and every match on 2608.1.2.7 carries
/// `B0 00 00 00`. Any disp32 falling in this slot names the same field.
const ITEM_DEFINITION_PATTERN: [u8; 18] = [
    0x48, 0x8B, 0x81, // mov rax, qword ptr [rcx + disp32]
    0x00, 0x00, 0x00, 0x00, // wildcarded disp32
    0x48, 0x85, 0xC0, // test rax, rax
    0x74, 0x0C, // jz +0x0C (short forward)
    0x80, 0x78, 0x1F, 0x01, // cmp byte ptr [rax + 0x1F], 0x01
    0x75, 0x06, // jnz +0x06 (short forward)
];
const ITEM_DEFINITION_MASK: [bool; 18] = [
    true, true, true, // opcode + ModR/M
    false, false, false, false, // disp32 wildcarded
    true, true, true, // test rax, rax
    true, true, // jz +0x0C
    true, true, true, true, // cmp byte [rax+0x1F], 0x01
    true, true, // jnz +0x06
];
const ITEM_DEFINITION_DISPLACEMENT_OFFSET: usize = 3;
const MAX_ITEM_DEFINITION_OFFSET: u32 = 0x2000;

/// Scan `.text` for the UItem override-float getter/setter prelude and return
/// the number of examined clusters plus the distinct ItemDefinition-pointer
/// displacements they carry. Matching the exact null-guard shape and the
/// `cmp byte [rax+0x1F], 0x01` flag read keeps the base register exact —
/// unrelated `mov rax, [rcx+X]` sites cannot satisfy the eleven-byte suffix.
fn scan_item_definition_offsets(module: &crate::bootstrap::CapturedModule) -> (u32, BTreeSet<u32>) {
    let Some(section) = module
        .sections
        .iter()
        .find(|section| section.name == ".text")
    else {
        return (0, BTreeSet::new());
    };
    let bytes = &section.bytes;
    if bytes.len() < ITEM_DEFINITION_PATTERN.len() {
        return (0, BTreeSet::new());
    }
    let mut examined = 0u32;
    let mut offsets = BTreeSet::new();
    let mut cursor = 0usize;
    let end = bytes.len().saturating_sub(ITEM_DEFINITION_PATTERN.len());
    while cursor <= end {
        let window = &bytes[cursor..cursor + ITEM_DEFINITION_PATTERN.len()];
        if ITEM_DEFINITION_MASK
            .iter()
            .zip(window.iter().zip(ITEM_DEFINITION_PATTERN.iter()))
            .all(|(&keep, (&actual, &expected))| !keep || actual == expected)
        {
            let disp_bytes: [u8; 4] = window
                [ITEM_DEFINITION_DISPLACEMENT_OFFSET..ITEM_DEFINITION_DISPLACEMENT_OFFSET + 4]
                .try_into()
                .expect("18-byte window covers the 4-byte disp32");
            let displacement = u32::from_le_bytes(disp_bytes);
            examined = examined.saturating_add(1);
            if displacement > 0 && displacement < MAX_ITEM_DEFINITION_OFFSET {
                offsets.insert(displacement);
            }
        }
        cursor += 1;
    }
    (examined, offsets)
}

/// Recover the unreflected `UItem::ItemDefinition` native pointer offset.
///
/// The field is a pointer to a `UDataAsset` whose reflected `ItemID` `FName`
/// lives at +0x240 on the target side; the pointer itself is a native member,
/// so no reflected sibling exists on the `UItem` side to sample. It is instead
/// code-anchored: UItem emits an override-float getter/setter cluster (four
/// pairs on 2608.1.2.7) that loads `[rcx + ItemDefinition]`, null-checks the
/// pointer, then either returns the definition's overridden value or falls
/// back to a movss from the item's own default. Requiring exactly one distinct
/// displacement across every match keeps the result fail-closed. See
/// `docs/research/tslgame-2608-1-2-7-item-definition-signature-recipe-20260827.md`.
pub fn discover_item_definition(
    module: &crate::bootstrap::CapturedModule,
    snapshot: &SdkSnapshot,
) -> RuntimeDiscoveryRecord {
    let build = snapshot.provenance.build.clone();
    let capture_id = snapshot.provenance.capture_id.clone();
    let unsupported = |diagnostic: String, examined: u32, viable: u32| RuntimeDiscoveryRecord {
        id: RuntimeOffsetId::ItemDefinition,
        outcome: DiscoveryOutcome::Unsupported { diagnostic },
        build: build.clone(),
        capture_id: capture_id.clone(),
        runtime_refresh_id: None,
        accounting: CandidateAccounting {
            examined,
            viable,
            accepted: 0,
        },
        anchors: Vec::new(),
        validations: Vec::new(),
        dependencies: Vec::new(),
        path: None,
    };

    let (examined, offsets) = scan_item_definition_offsets(module);
    match offsets.iter().copied().collect::<Vec<_>>().as_slice() {
        [] => unsupported(
            format!(
                "no UItem override-float getter/setter cluster (`mov rax,[rcx+disp32]; test; jz; cmp byte [rax+0x1F],1; jnz`) matches across {examined} examined code sites"
            ),
            examined,
            0,
        ),
        [offset] => {
            let offset = *offset;
            RuntimeDiscoveryRecord {
                id: RuntimeOffsetId::ItemDefinition,
                outcome: DiscoveryOutcome::Unique {
                    value: RuntimeDiscoveryValue::MemberOffset { offset },
                },
                build,
                capture_id,
                runtime_refresh_id: None,
                accounting: CandidateAccounting {
                    examined,
                    viable: 1,
                    accepted: 1,
                },
                anchors: vec![
                    SemanticAnchor::ExactClassName {
                        full_name: "/Script/TslGame.Item".into(),
                    },
                    SemanticAnchor::RuntimeValueInvariant {
                        description: format!(
                            "the UItem override-float getter/setter prelude `mov rax,[rcx+0x{offset:X}]; test rax,rax; jz +0x0C; cmp byte [rax+0x1F],0x01; jnz +0x06` loads the ItemDefinition pointer under a null-guard that dereferences the loaded pointer, proving the field is a raw pointer at UItem+0x{offset:X}"
                        ),
                    },
                ],
                validations: vec![ValidationEvidence {
                    predicate: ValidationPredicate::CandidateExecutableStructure,
                    sample_count: 1,
                    passed_count: 1,
                    detail: format!(
                        "exactly one distinct pointer displacement (0x{offset:X}) survives across {examined} UItem override-float getter/setter clusters"
                    ),
                }],
                dependencies: Vec::new(),
                path: Some(RuntimePathRecipe {
                    edges: vec![RuntimePathEdge {
                        source: RuntimePathRole::Actor,
                        destination: RuntimePathRole::ItemDefinition,
                        location: RuntimePathLocation::MemberOffset(offset),
                        pointer_recipe: RuntimePointerRecipe::Raw,
                        transition: RuntimeTransitionKind::Pointer,
                    }],
                    array: None,
                }),
            }
        }
        ambiguous => unsupported(
            format!(
                "{} distinct pointer displacements survived the UItem override-float getter/setter scan; the ItemDefinition owner is ambiguous",
                ambiguous.len()
            ),
            examined,
            u32::try_from(ambiguous.len()).unwrap_or(u32::MAX),
        ),
    }
}

#[cfg(test)]
pub fn discover_component_velocity(
    epoch_one: &impl MemoryReader,
    epoch_two: &impl MemoryReader,
    probe: ComponentVelocityProbe<'_>,
) -> RuntimeDiscoveryRecord {
    struct IdentityDecrypt;

    impl PointerDecrypt for IdentityDecrypt {
        fn decrypt_ptr(&self, value: u64) -> u64 {
            value
        }
    }

    discover_component_velocity_with_decrypt(epoch_one, epoch_two, &IdentityDecrypt, probe)
}

fn discover_component_velocity_with_decrypt(
    epoch_one: &impl MemoryReader,
    epoch_two: &impl MemoryReader,
    decrypt: &impl PointerDecrypt,
    probe: ComponentVelocityProbe<'_>,
) -> RuntimeDiscoveryRecord {
    let grammar_supported = (2..=MAX_COMPONENT_VELOCITY_SAMPLES).contains(&probe.samples.len())
        && !probe.actor_class_addresses.is_empty()
        && !probe.scene_component_class_addresses.is_empty()
        && probe.root_component_storage_size >= 8
        && probe.root_component_storage_size <= MAX_ROOT_COMPONENT_STORAGE_SIZE
        && probe.root_component_storage_size.is_multiple_of(8)
        && probe.component_window.start < probe.component_window.end_exclusive
        && probe.component_window.end_exclusive <= MAX_RUNTIME_AGGREGATE_SIZE
        && probe.component_window.alignment == 4
        && probe
            .transform_offset
            .saturating_add(probe.translation_member_offset)
            .saturating_add(12)
            <= probe.component_window.end_exclusive;
    if !grammar_supported {
        return component_velocity_record(
            &probe,
            DiscoveryOutcome::Unsupported {
                diagnostic: "component-velocity discovery requires at least two exact Actor-owned SceneComponent samples, a bounded four-byte-aligned aggregate window, and an in-bounds translation layout from current ComponentToWorld discovery".into(),
            },
            Vec::new(),
            0,
        );
    }
    if !(MIN_COMPONENT_VELOCITY_ELAPSED_NANOS..=MAX_COMPONENT_VELOCITY_ELAPSED_NANOS)
        .contains(&probe.elapsed_nanos)
    {
        return component_velocity_record(
            &probe,
            DiscoveryOutcome::Unsupported {
                diagnostic: format!(
                    "component-velocity elapsed interval {} ns is outside the supported monotonic range {}..={} ns",
                    probe.elapsed_nanos,
                    MIN_COMPONENT_VELOCITY_ELAPSED_NANOS,
                    MAX_COMPONENT_VELOCITY_ELAPSED_NANOS
                ),
            },
            Vec::new(),
            0,
        );
    }
    if !probe.samples.iter().all(|sample| {
        is_exact_instance(
            probe.objects,
            sample.actor_address,
            probe.actor_class_addresses,
        ) && is_exact_instance(
            probe.objects,
            sample.component_address,
            probe.scene_component_class_addresses,
        ) && retained_outer_chain_reaches(
            probe.objects,
            sample.component_address,
            sample.actor_address,
        )
    }) {
        return component_velocity_record(
            &probe,
            DiscoveryOutcome::Missing {
                diagnostic: "one or more temporal velocity samples lost exact retained Actor/SceneComponent identity or ownership before validation".into(),
            },
            Vec::new(),
            0,
        );
    }
    for sample in probe.samples {
        let actor_root_address = match sample
            .actor_address
            .checked_add(probe.root_component_offset as u64)
        {
            Some(address) => address,
            None => {
                return component_velocity_record(
                    &probe,
                    DiscoveryOutcome::ReadFailed {
                        diagnostic: format!(
                            "Actor::RootComponent temporal identity address overflowed for retained actor 0x{:016X}",
                            sample.actor_address
                        ),
                    },
                    Vec::new(),
                    0,
                );
            }
        };
        let epoch_matches = [
            temporal_root_component_matches(
                epoch_one,
                decrypt,
                actor_root_address,
                probe.root_component_storage_size,
                sample.component_address,
                "epoch one",
                sample.actor_address,
            ),
            temporal_root_component_matches(
                epoch_two,
                decrypt,
                actor_root_address,
                probe.root_component_storage_size,
                sample.component_address,
                "epoch two",
                sample.actor_address,
            ),
        ];
        for (epoch, matching_components) in
            ["epoch one", "epoch two"].into_iter().zip(epoch_matches)
        {
            let matching_components = match matching_components {
                Ok(count) => count,
                Err(diagnostic) => {
                    return component_velocity_record(
                        &probe,
                        DiscoveryOutcome::ReadFailed { diagnostic },
                        Vec::new(),
                        0,
                    );
                }
            };
            if matching_components != 1 {
                return component_velocity_record(
                    &probe,
                    DiscoveryOutcome::Missing {
                        diagnostic: format!(
                            "retained actor 0x{:016X} did not resolve to the same exact RootComponent 0x{:016X} exactly once in {epoch} (matches {matching_components})",
                            sample.actor_address, sample.component_address
                        ),
                    },
                    Vec::new(),
                    0,
                );
            }
        }
    }

    let mut first_windows = BTreeMap::new();
    let mut second_windows = BTreeMap::new();
    for sample in probe.samples {
        let first = match read_member_window(
            epoch_one,
            sample.component_address,
            probe.component_window,
            "SceneComponent epoch-one aggregate window",
        ) {
            Ok(bytes) => bytes,
            Err(diagnostic) => {
                return component_velocity_record(
                    &probe,
                    DiscoveryOutcome::ReadFailed { diagnostic },
                    Vec::new(),
                    0,
                );
            }
        };
        let second = match read_member_window(
            epoch_two,
            sample.component_address,
            probe.component_window,
            "SceneComponent epoch-two aggregate window",
        ) {
            Ok(bytes) => bytes,
            Err(diagnostic) => {
                return component_velocity_record(
                    &probe,
                    DiscoveryOutcome::ReadFailed { diagnostic },
                    Vec::new(),
                    0,
                );
            }
        };
        first_windows.insert(sample.component_address, first);
        second_windows.insert(sample.component_address, second);
    }

    let elapsed_seconds = probe.elapsed_nanos as f64 / 1_000_000_000.0;
    let translation_offset = probe
        .transform_offset
        .saturating_add(probe.translation_member_offset);
    let observations = probe
        .samples
        .iter()
        .map(|sample| {
            let first = &first_windows[&sample.component_address];
            let second = &second_windows[&sample.component_address];
            let first_translation = read_float3(
                first,
                (translation_offset - probe.component_window.start) as usize,
            );
            let second_translation = read_float3(
                second,
                (translation_offset - probe.component_window.start) as usize,
            );
            let finite = first_translation.iter().all(|value| value.is_finite())
                && second_translation.iter().all(|value| value.is_finite());
            let expected_velocity = std::array::from_fn(|index| {
                ((second_translation[index] as f64 - first_translation[index] as f64)
                    / elapsed_seconds) as f32
            });
            (sample.component_address, finite, expected_velocity)
        })
        .collect::<Vec<_>>();
    if observations
        .iter()
        .any(|(_, finite, expected)| !finite || expected.iter().any(|value| !value.is_finite()))
    {
        return component_velocity_record(
            &probe,
            DiscoveryOutcome::Missing {
                diagnostic: "one or more selected ComponentToWorld translations did not produce a finite temporal displacement".into(),
            },
            Vec::new(),
            0,
        );
    }
    let moving_sample_count = observations
        .iter()
        .filter(|(_, _, velocity)| vector_magnitude(*velocity) > COMPONENT_MOVING_SPEED_THRESHOLD)
        .count();
    let stationary_sample_count = observations.len().saturating_sub(moving_sample_count);
    if moving_sample_count == 0 {
        return component_velocity_record(
            &probe,
            DiscoveryOutcome::Missing {
                diagnostic: "two-epoch capture contained no moving SceneComponent sample, so stationary zero-filled fields cannot establish ComponentVelocity".into(),
            },
            Vec::new(),
            0,
        );
    }

    let mut examined = 0u32;
    let mut candidates = Vec::new();
    let first_offset = align_up(probe.component_window.start, 4);
    let end = probe
        .component_window
        .end_exclusive
        .saturating_sub(12)
        .saturating_add(1);
    for member_offset in (first_offset..end).step_by(4) {
        if member_offset == translation_offset {
            continue;
        }
        examined = examined.saturating_add(1);
        let agrees = observations.iter().all(|(component, _, expected)| {
            let first = &first_windows[component];
            let second = &second_windows[component];
            let relative = (member_offset - probe.component_window.start) as usize;
            let first_velocity = read_float3(first, relative);
            let second_velocity = read_float3(second, relative);
            first_velocity.iter().all(|value| value.is_finite())
                && second_velocity.iter().all(|value| value.is_finite())
                && temporal_vectors_agree(first_velocity, *expected)
                && temporal_vectors_agree(second_velocity, *expected)
                && (vector_magnitude(*expected) > COMPONENT_MOVING_SPEED_THRESHOLD
                    || vector_magnitude(first_velocity) <= COMPONENT_STATIONARY_SPEED_TOLERANCE
                        && vector_magnitude(second_velocity)
                            <= COMPONENT_STATIONARY_SPEED_TOLERANCE)
        });
        if agrees {
            candidates.push(ComponentVelocityCandidate {
                member_offset,
                sample_count: probe.samples.len().try_into().unwrap_or(u32::MAX),
                moving_sample_count: moving_sample_count.try_into().unwrap_or(u32::MAX),
                stationary_sample_count: stationary_sample_count.try_into().unwrap_or(u32::MAX),
            });
        }
    }

    let outcome = match candidates.as_slice() {
        [] => DiscoveryOutcome::Missing {
            diagnostic: format!(
                "no common finite FVector-shaped member agreed with position delta / elapsed time across {} stable Actor-owned SceneComponents and {examined} member candidates",
                probe.samples.len()
            ),
        },
        [candidate] => DiscoveryOutcome::Unique {
            value: RuntimeDiscoveryValue::MemberOffset {
                offset: candidate.member_offset,
            },
        },
        _ => DiscoveryOutcome::Ambiguous {
            diagnostic: format!(
                "{} common FVector-shaped members agreed with position delta / elapsed time across every temporal sample: {}",
                candidates.len(),
                candidates
                    .iter()
                    .map(|candidate| format!("0x{:X}", candidate.member_offset))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        },
    };
    component_velocity_record(&probe, outcome, candidates, examined)
}

fn temporal_root_component_matches(
    memory: &impl MemoryReader,
    decrypt: &impl PointerDecrypt,
    actor_root_address: u64,
    storage_size: u32,
    component_address: u64,
    epoch: &str,
    actor_address: u64,
) -> Result<usize, String> {
    let storage = read_exact(
        memory,
        actor_root_address,
        storage_size as usize,
        &format!(
            "exact Actor::RootComponent temporal identity storage in {epoch} for retained actor 0x{actor_address:016X}"
        ),
    )?;
    Ok(storage
        .chunks_exact(8)
        .filter(|bytes| {
            decrypt.decrypt_ptr(u64::from_le_bytes(
                (*bytes).try_into().expect("exact qword chunk"),
            )) == component_address
        })
        .count())
}

fn component_velocity_record(
    probe: &ComponentVelocityProbe<'_>,
    outcome: DiscoveryOutcome<RuntimeDiscoveryValue>,
    candidates: Vec<ComponentVelocityCandidate>,
    examined: u32,
) -> RuntimeDiscoveryRecord {
    let viable = candidates.len().try_into().unwrap_or(u32::MAX);
    let accepted = u32::from(
        candidates.len() == 1 && outcome.status() == crate::sdk_snapshot::DiscoveryStatus::Unique,
    );
    let validations = candidates.first().filter(|_| accepted == 1).map_or_else(
        Vec::new,
        |candidate| {
            vec![
                ValidationEvidence {
                    predicate: ValidationPredicate::ExactClassMembership,
                    sample_count: candidate.sample_count.saturating_mul(2),
                    passed_count: candidate.sample_count.saturating_mul(2),
                    detail: "every temporal sample retained exact Actor and exact owned SceneComponent identity across both immutable epochs".into(),
                },
                ValidationEvidence {
                    predicate: ValidationPredicate::OuterChainAcyclic,
                    sample_count: candidate.sample_count,
                    passed_count: candidate.sample_count,
                    detail: "every temporal SceneComponent retained an acyclic outer chain reaching the same Actor identity used by the first epoch".into(),
                },
                ValidationEvidence {
                    predicate: ValidationPredicate::TemporalAgreement,
                    sample_count: candidate.sample_count,
                    passed_count: candidate.sample_count,
                    detail: format!(
                        "the selected common FVector member agreed in both immutable epochs with ComponentToWorld translation delta divided by {:.6} seconds within abs {:.3} + rel {:.3} tolerance (moving samples {}, stationary samples {})",
                        probe.elapsed_nanos as f64 / 1_000_000_000.0,
                        COMPONENT_VELOCITY_ABSOLUTE_TOLERANCE,
                        COMPONENT_VELOCITY_RELATIVE_TOLERANCE,
                        candidate.moving_sample_count,
                        candidate.stationary_sample_count
                    ),
                },
            ]
        },
    );
    let path = outcome.value().and_then(|value| match value {
        RuntimeDiscoveryValue::MemberOffset { offset } => Some(RuntimePathRecipe {
            edges: vec![RuntimePathEdge {
                source: RuntimePathRole::SceneComponent,
                destination: RuntimePathRole::ComponentVelocity,
                location: RuntimePathLocation::MemberOffset(*offset),
                pointer_recipe: RuntimePointerRecipe::Raw,
                transition: RuntimeTransitionKind::Inline,
            }],
            array: None,
        }),
        _ => None,
    });
    RuntimeDiscoveryRecord {
        id: RuntimeOffsetId::ComponentVelocity,
        outcome,
        build: probe.build.clone(),
        capture_id: probe.capture_id.clone(),
        runtime_refresh_id: None,
        accounting: CandidateAccounting {
            examined: examined.max(viable),
            viable,
            accepted,
        },
        anchors: vec![
            SemanticAnchor::ExactClassName {
                full_name: "/Script/Engine.SceneComponent".into(),
            },
            SemanticAnchor::RuntimeOwnershipChain {
                description: "the same retained exact Actor-owned SceneComponent identities were sampled in two explicitly separated immutable epochs".into(),
            },
            SemanticAnchor::RuntimeValueInvariant {
                description: "exactly one common FVector-shaped member must agree with current ComponentToWorld translation delta divided by monotonic elapsed time across every temporal sample".into(),
            },
        ],
        validations,
        dependencies: Vec::new(),
        path,
    }
}

fn unresolved_component_velocity(
    snapshot: &SdkSnapshot,
    outcome: DiscoveryOutcome<RuntimeDiscoveryValue>,
) -> RuntimeDiscoveryRecord {
    let empty = BTreeSet::new();
    component_velocity_record(
        &ComponentVelocityProbe {
            samples: &[],
            objects: &ObjectSnapshot::from_entries(Vec::new()),
            actor_class_addresses: &empty,
            scene_component_class_addresses: &empty,
            root_component_offset: 0,
            root_component_storage_size: 0,
            component_window: CandidateWindow {
                start: 0,
                end_exclusive: 0,
                alignment: 4,
            },
            transform_offset: 0,
            translation_member_offset: 0,
            elapsed_nanos: 0,
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
        },
        outcome,
        Vec::new(),
        0,
    )
}

fn temporal_vectors_agree(observed: [f32; 3], expected: [f32; 3]) -> bool {
    observed
        .into_iter()
        .zip(expected)
        .all(|(observed, expected)| {
            let tolerance = COMPONENT_VELOCITY_ABSOLUTE_TOLERANCE
                + COMPONENT_VELOCITY_RELATIVE_TOLERANCE * expected.abs();
            (observed - expected).abs() <= tolerance
        })
}

fn vector_magnitude(value: [f32; 3]) -> f32 {
    value
        .into_iter()
        .map(|component| component * component)
        .sum::<f32>()
        .sqrt()
}

pub fn discover_world_ownership_from_world(
    memory: &impl MemoryReader,
    decrypt: &impl PointerDecrypt,
    objects: &ObjectSnapshot,
    snapshot: &SdkSnapshot,
    world_address: u64,
) -> WorldOwnershipDiscovery {
    let nominations = [
        (
            "GameInstance",
            nominate_ownership_member(
                snapshot,
                "World",
                "World",
                &["OwningGameInstance", "GameInstance"],
                BoundaryKind::UObjectReference,
                "GameInstance",
                8,
            ),
        ),
        (
            "LocalPlayers",
            nominate_ownership_member(
                snapshot,
                "GameInstance",
                "GameInstance",
                &["LocalPlayers"],
                BoundaryKind::Array,
                "LocalPlayer",
                16,
            ),
        ),
        (
            "PlayerController",
            nominate_ownership_member(
                snapshot,
                "LocalPlayer",
                "Player",
                &["PlayerController"],
                BoundaryKind::UObjectReference,
                "PlayerController",
                8,
            ),
        ),
    ];
    let mut nominated = BTreeMap::new();
    for (role, result) in nominations {
        match result {
            Ok(candidate) => {
                nominated.insert(role, candidate);
            }
            Err(diagnostic) => {
                return unresolved_world_ownership(
                    snapshot,
                    DiscoveryOutcome::Unsupported { diagnostic },
                );
            }
        }
    }
    let class_sets = [
        (
            "World",
            captured_class_addresses(snapshot, objects, "Engine", "World"),
        ),
        (
            "GameInstance",
            captured_class_addresses(snapshot, objects, "Engine", "GameInstance"),
        ),
        (
            "LocalPlayer",
            captured_class_addresses(snapshot, objects, "Engine", "LocalPlayer"),
        ),
        (
            "PlayerController",
            captured_class_addresses(snapshot, objects, "Engine", "PlayerController"),
        ),
    ];
    let mut resolved_classes = BTreeMap::new();
    for (name, result) in class_sets {
        match result {
            Ok(classes) => {
                resolved_classes.insert(name, classes);
            }
            Err(error) => {
                return unresolved_world_ownership(
                    snapshot,
                    DiscoveryOutcome::Unsupported {
                        diagnostic: format!(
                            "derive exact captured {name} class identities: {error:#}"
                        ),
                    },
                );
            }
        }
    }

    let probe = WorldOwnershipProbe {
        world_address,
        objects,
        world_class_addresses: &resolved_classes["World"],
        game_instance_class_addresses: &resolved_classes["GameInstance"],
        local_player_class_addresses: &resolved_classes["LocalPlayer"],
        player_controller_class_addresses: &resolved_classes["PlayerController"],
        world_window: nominated["GameInstance"].windows[0],
        game_instance_window: nominated["LocalPlayers"].windows[0],
        local_player_window: nominated["PlayerController"].windows[0],
        // LocalPlayers is a native TArray header. Its ABI boundary is 16
        // bytes even when reflection nominates a wider unreflected gap; bytes
        // after that header belong to adjacent GameInstance fields and must
        // not become alternate Count/Capacity candidates.
        array_layout_span: 16,
        build: snapshot.provenance.build.clone(),
        capture_id: snapshot.provenance.capture_id.clone(),
    };
    let mut discovery = discover_world_ownership_in_windows(
        memory,
        decrypt,
        probe,
        &nominated["GameInstance"].windows,
        &nominated["LocalPlayers"].windows,
        &nominated["PlayerController"].windows,
    );
    let gap_roles = ["GameInstance", "LocalPlayers", "PlayerController"]
        .into_iter()
        .filter(|role| nominated[*role].sdk_gap)
        .collect::<Vec<_>>();
    let ownership_anchor = SemanticAnchor::RuntimeOwnershipChain {
        description: format!(
            "selected GWorld exact World instance -> exact referenced GameInstance instance -> bounded LocalPlayers TArray element zero -> exact LocalPlayer instance -> exact PlayerController-derived instance; later elements are ignored and every selected object has an independently acyclic outer chain; SDK-gap-nominated unreflected roles: {}",
            if gap_roles.is_empty() {
                "none".into()
            } else {
                gap_roles.join(", ")
            }
        ),
    };
    for record in [
        &mut discovery.game_instance,
        &mut discovery.local_players,
        &mut discovery.player_controller,
    ] {
        record.anchors.push(ownership_anchor.clone());
    }
    discovery.game_instance.dependencies = [runtime_dependency(snapshot, RuntimeOffsetId::GWorld)]
        .into_iter()
        .chain(
            nominated["GameInstance"]
                .selectors
                .iter()
                .cloned()
                .map(|selector| exact_declaration_dependency(snapshot, selector)),
        )
        .collect();
    discovery.local_players.dependencies = vec![
        runtime_dependency(snapshot, RuntimeOffsetId::GWorld),
        runtime_dependency(snapshot, RuntimeOffsetId::GameInstance),
    ]
    .into_iter()
    .chain(
        nominated["LocalPlayers"]
            .selectors
            .iter()
            .cloned()
            .map(|selector| exact_declaration_dependency(snapshot, selector)),
    )
    .collect();
    discovery.player_controller.dependencies = [
        runtime_dependency(snapshot, RuntimeOffsetId::GWorld),
        runtime_dependency(snapshot, RuntimeOffsetId::GameInstance),
        runtime_dependency(snapshot, RuntimeOffsetId::LocalPlayers),
    ]
    .into_iter()
    .chain(
        nominated["PlayerController"]
            .selectors
            .iter()
            .cloned()
            .map(|selector| exact_declaration_dependency(snapshot, selector)),
    )
    .collect();
    discovery
}

fn selected_pointer_member_declarations<'a>(
    snapshot: &'a SdkSnapshot,
    spec: SelectedPointerMemberSpec<'_>,
) -> (SdkSelector, Vec<ResolvedProperty<'a>>, bool) {
    let mut selector = SdkSelector {
        package: "Engine".into(),
        owner_kind: AggregateKind::Class,
        owner: spec.declaration_owner.into(),
        property: spec.property.into(),
    };
    let mut matches = snapshot.exact_matches(&selector);
    let used_acknowledged_pawn_fingerprint = matches.is_empty()
        && spec.id == RuntimeOffsetId::AcknowledgedPawn
        && spec.declaration_owner == "PlayerController"
        && spec.target_class == "Pawn";
    if used_acknowledged_pawn_fingerprint {
        let owner = AggregateIdentity {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: spec.declaration_owner.into(),
        };
        matches = snapshot
            .aggregate(&owner)
            .into_iter()
            .flat_map(|aggregate| {
                aggregate
                    .properties
                    .iter()
                    .filter(|property| {
                        property.property_class == "EncryptedObjectProperty"
                            && property.cpp_type == "TEncryptedObjectPtr<APawn>"
                            && property.element_size == 16
                            && property.size == 16
                            && property.array_dim == 1
                            && property.normalized_type.boundary == BoundaryKind::UObjectReference
                            && property
                                .normalized_type
                                .target
                                .as_ref()
                                .is_some_and(|target| {
                                    target.package == "Engine"
                                        && target.owner_kind == AggregateKind::Class
                                        && target.owner == spec.target_class
                                })
                    })
                    .map(|property| ResolvedProperty { property })
            })
            .collect();
        if let [resolved] = matches.as_slice() {
            selector.property = resolved.property.name.clone();
        }
    }
    (selector, matches, used_acknowledged_pawn_fingerprint)
}

/// Resolves a pointer-member coordinate and decoding recipe solely from one
/// exact reflected declaration. This authority is intentionally narrower than
/// live terminal validation: it is used for nullable pawn alternatives whose
/// member coordinate remains valid even when the current lobby has no Pawn.
pub fn discover_reflected_pointer_member(
    snapshot: &SdkSnapshot,
    spec: SelectedPointerMemberSpec<'_>,
) -> SelectedPointerMemberDiscovery {
    let (selector, matches, used_acknowledged_pawn_fingerprint) =
        selected_pointer_member_declarations(snapshot, spec);
    let unresolved = |outcome| SelectedPointerMemberDiscovery {
        record: RuntimeDiscoveryRecord {
            id: spec.id,
            outcome,
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
            runtime_refresh_id: None,
            accounting: CandidateAccounting {
                examined: 0,
                viable: 0,
                accepted: 0,
            },
            anchors: vec![SemanticAnchor::ExactClassName {
                full_name: format!("/Script/Engine.{}", spec.target_class),
            }],
            validations: Vec::new(),
            dependencies: (matches.len() == 1)
                .then(|| exact_declaration_dependency(snapshot, selector.clone()))
                .into_iter()
                .collect(),
            path: None,
        },
        terminal_addresses: Vec::new(),
        debug_candidates: Vec::new(),
    };
    if matches.len() != 1 {
        let diagnostic = format!(
            "selected pointer role Engine.{}::{} resolved to {} exact directly declaring SDK declarations{}",
            spec.declaration_owner,
            spec.property,
            matches.len(),
            if used_acknowledged_pawn_fingerprint {
                " after the canonical name was absent and the complete encrypted Engine.Pawn-reference fingerprint was applied"
            } else {
                ""
            }
        );
        if matches.is_empty() {
            return unresolved(DiscoveryOutcome::Missing { diagnostic });
        }
        let mut discovery = unresolved(DiscoveryOutcome::Ambiguous { diagnostic });
        let count = matches.len().try_into().unwrap_or(u32::MAX);
        discovery.record.accounting = CandidateAccounting {
            examined: count,
            viable: count,
            accepted: 0,
        };
        return discovery;
    }
    let property = matches[0].property;
    if property.normalized_type.boundary != BoundaryKind::UObjectReference
        || property
            .normalized_type
            .target
            .as_ref()
            .is_none_or(|target| {
                target.package != "Engine"
                    || target.owner_kind != AggregateKind::Class
                    || target.owner != spec.target_class
            })
        || property.size < 8
        || property.size > MAX_ROOT_COMPONENT_STORAGE_SIZE
        || !property.offset.is_multiple_of(8)
    {
        return unresolved(DiscoveryOutcome::Unsupported {
            diagnostic: format!(
                "exact Engine.{}::{} declaration is not a bounded, aligned UObject reference to Engine.{}",
                spec.declaration_owner, spec.property, spec.target_class
            ),
        });
    }
    let encrypted_property_class = property.property_class == "EncryptedObjectProperty";
    let encrypted_cpp_type = property.cpp_type.starts_with("TEncryptedObjectPtr<");
    let pointer_recipe = match (encrypted_property_class, encrypted_cpp_type) {
        (true, true) => RuntimePointerRecipe::CurrentInvocationXe,
        (false, false) => RuntimePointerRecipe::Raw,
        _ => {
            return unresolved(DiscoveryOutcome::Unsupported {
                diagnostic: format!(
                    "exact Engine.{}::{} declaration has inconsistent reflected pointer-storage metadata",
                    spec.declaration_owner, spec.property
                ),
            });
        }
    };
    let owner = AggregateIdentity {
        package: "Engine".into(),
        owner_kind: AggregateKind::Class,
        owner: spec.declaration_owner.into(),
    };
    let Some(aggregate) = snapshot.aggregate(&owner) else {
        return unresolved(DiscoveryOutcome::Missing {
            diagnostic: format!(
                "exact Engine.{} aggregate disappeared while resolving {}",
                spec.declaration_owner, spec.property
            ),
        });
    };
    let property_inside_aggregate = property
        .offset
        .checked_add(property.size)
        .is_some_and(|end| end <= aggregate.size);
    if !property_inside_aggregate {
        return unresolved(DiscoveryOutcome::Unsupported {
            diagnostic: format!(
                "exact Engine.{}::{} declaration exceeds its reflected aggregate boundary",
                spec.declaration_owner, spec.property
            ),
        });
    }
    SelectedPointerMemberDiscovery {
        record: RuntimeDiscoveryRecord {
            id: spec.id,
            outcome: DiscoveryOutcome::Unique {
                value: RuntimeDiscoveryValue::MemberOffset {
                    offset: property.offset,
                },
            },
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
            runtime_refresh_id: None,
            accounting: CandidateAccounting {
                examined: 1,
                viable: 1,
                accepted: 1,
            },
            anchors: vec![
                SemanticAnchor::ExactClassName {
                    full_name: format!("/Script/Engine.{}", spec.target_class),
                },
                SemanticAnchor::PropertyBoundaryConsistency,
            ],
            validations: vec![ValidationEvidence {
                predicate: ValidationPredicate::PropertyInsideAggregate,
                sample_count: 1,
                passed_count: 1,
                detail: format!(
                    "one exact reflected Engine.{}::{} declaration supplies bounded member offset 0x{:X} and {:?} pointer storage independently of nullable live terminals",
                    spec.declaration_owner, spec.property, property.offset, pointer_recipe
                ),
            }],
            dependencies: vec![exact_declaration_dependency(snapshot, selector)],
            path: Some(RuntimePathRecipe {
                edges: vec![RuntimePathEdge {
                    source: spec.source_role,
                    destination: spec.destination_role,
                    location: RuntimePathLocation::MemberOffset(property.offset),
                    pointer_recipe,
                    transition: RuntimeTransitionKind::UObject,
                }],
                array: None,
            }),
        },
        terminal_addresses: Vec::new(),
        debug_candidates: Vec::new(),
    }
}

pub fn discover_selected_pointer_member(
    memory: &impl MemoryReader,
    decrypt: &impl PointerDecrypt,
    objects: &ObjectSnapshot,
    snapshot: &SdkSnapshot,
    source_addresses: &[u64],
    spec: SelectedPointerMemberSpec<'_>,
) -> SelectedPointerMemberDiscovery {
    let (selector, matches, used_acknowledged_pawn_fingerprint) =
        selected_pointer_member_declarations(snapshot, spec);
    let unresolved = |outcome| SelectedPointerMemberDiscovery {
        record: RuntimeDiscoveryRecord {
            id: spec.id,
            outcome,
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
            runtime_refresh_id: None,
            accounting: CandidateAccounting {
                examined: 0,
                viable: 0,
                accepted: 0,
            },
            anchors: vec![SemanticAnchor::ExactClassName {
                full_name: format!("/Script/Engine.{}", spec.target_class),
            }],
            validations: Vec::new(),
            dependencies: (matches.len() == 1)
                .then(|| exact_declaration_dependency(snapshot, selector.clone()))
                .into_iter()
                .collect(),
            path: None,
        },
        terminal_addresses: Vec::new(),
        debug_candidates: Vec::new(),
    };
    if matches.len() != 1 {
        let diagnostic = format!(
            "selected pointer role Engine.{}::{} resolved to {} exact directly declaring SDK declarations{}",
            spec.declaration_owner,
            spec.property,
            matches.len(),
            if used_acknowledged_pawn_fingerprint {
                " after the canonical name was absent and the complete encrypted Engine.Pawn-reference fingerprint was applied"
            } else {
                ""
            }
        );
        if matches.is_empty() {
            return unresolved(DiscoveryOutcome::Missing { diagnostic });
        }
        let mut discovery = unresolved(DiscoveryOutcome::Ambiguous { diagnostic });
        let count = matches.len().try_into().unwrap_or(u32::MAX);
        discovery.record.accounting = CandidateAccounting {
            examined: count,
            viable: count,
            accepted: 0,
        };
        return discovery;
    }
    let property = matches[0].property;
    if property.normalized_type.boundary != BoundaryKind::UObjectReference
        || property
            .normalized_type
            .target
            .as_ref()
            .is_none_or(|target| {
                target.package != "Engine"
                    || target.owner_kind != AggregateKind::Class
                    || target.owner != spec.target_class
            })
        || property.size < 8
        || property.size > MAX_ROOT_COMPONENT_STORAGE_SIZE
        || !property.offset.is_multiple_of(8)
    {
        return unresolved(DiscoveryOutcome::Unsupported {
            diagnostic: format!(
                "exact Engine.{}::{} declaration is not a bounded, aligned UObject reference to Engine.{}",
                spec.declaration_owner, spec.property, spec.target_class
            ),
        });
    }
    let source_classes =
        match captured_class_addresses(snapshot, objects, "Engine", spec.source_class) {
            Ok(classes) => classes,
            Err(error) => {
                return unresolved(DiscoveryOutcome::Unsupported {
                    diagnostic: format!(
                        "derive exact captured {} source identities: {error:#}",
                        spec.source_class
                    ),
                });
            }
        };
    let target_classes =
        match captured_class_addresses(snapshot, objects, "Engine", spec.target_class) {
            Ok(classes) => classes,
            Err(error) => {
                return unresolved(DiscoveryOutcome::Unsupported {
                    diagnostic: format!(
                        "derive exact captured {} terminal identities: {error:#}",
                        spec.target_class
                    ),
                });
            }
        };
    if source_addresses.len() > MAX_COMPONENT_TRANSFORM_SAMPLES {
        return unresolved(DiscoveryOutcome::Unsupported {
            diagnostic: format!(
                "selected {} detector received {} sources, above the bounded maximum of {}",
                spec.property,
                source_addresses.len(),
                MAX_COMPONENT_TRANSFORM_SAMPLES
            ),
        });
    }
    let sources = source_addresses
        .iter()
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    if sources.len() < spec.minimum_non_null_samples {
        return unresolved(DiscoveryOutcome::Missing {
            diagnostic: format!(
                "selected {} detector requires at least {} distinct exact source samples, found {}",
                spec.property,
                spec.minimum_non_null_samples,
                sources.len()
            ),
        });
    }
    if let Some(changed) = sources.iter().find(|address| {
        !is_exact_instance(objects, **address, &source_classes)
            || !retained_outer_chain_is_acyclic(objects, **address)
    }) {
        return unresolved(DiscoveryOutcome::Missing {
            diagnostic: format!(
                "selected {} source cohort changed identity or retained outer-chain validity at 0x{changed:016X}",
                spec.property
            ),
        });
    }
    let mut raw_values = Vec::with_capacity(sources.len());
    for source in &sources {
        let address = match source.checked_add(u64::from(property.offset)) {
            Some(address) => address,
            None => {
                return unresolved(DiscoveryOutcome::ReadFailed {
                    diagnostic: format!(
                        "{} member address overflowed for source 0x{source:016X}",
                        spec.property
                    ),
                });
            }
        };
        let bytes = match read_exact(memory, address, 8, spec.property) {
            Ok(bytes) => bytes,
            Err(diagnostic) => {
                return unresolved(DiscoveryOutcome::ReadFailed { diagnostic });
            }
        };
        raw_values.push(u64::from_le_bytes(
            bytes.try_into().expect("exact selected pointer qword"),
        ));
    }
    let raw = raw_values.clone();
    let xe = raw_values
        .iter()
        .map(|value| {
            if *value == 0 {
                0
            } else {
                decrypt.decrypt_ptr(*value)
            }
        })
        .collect::<Vec<_>>();
    let mut decoded = vec![(RuntimePointerRecipe::Raw, raw)];
    if xe != raw_values {
        decoded.push((RuntimePointerRecipe::CurrentInvocationXe, xe));
    }
    let examined = decoded.len().try_into().unwrap_or(u32::MAX);
    let mut candidates = Vec::new();
    let mut debug_candidates = Vec::new();
    for (candidate_index, (recipe, terminals)) in decoded.into_iter().enumerate() {
        let non_null = terminals
            .iter()
            .copied()
            .filter(|address| *address != 0)
            .collect::<Vec<_>>();
        let accepted = non_null.len() >= spec.minimum_non_null_samples
            && sources.iter().zip(&terminals).all(|(source, address)| {
                *address == 0
                    || (is_exact_instance(objects, *address, &target_classes)
                        && retained_outer_chain_is_acyclic(objects, *address)
                        && (!spec.require_terminal_outer_reaches_source
                            || retained_outer_chain_reaches(objects, *address, *source)))
            });
        debug_candidates.push(DiscoveryDebugCandidate {
            discovery: DiscoveryReference::Runtime(spec.id),
            candidate_index: candidate_index.try_into().unwrap_or(u32::MAX),
            storage_rva: None,
            steps: vec![DiscoveryDebugPointerStep {
                label: format!(
                    "Engine.{}::{}",
                    spec.declaration_owner, spec.property
                ),
                member_offset: Some(property.offset),
                raw_values: raw_values.clone(),
                raw_decoded_values: raw_values.clone(),
                xe_decoded_values: raw_values
                    .iter()
                    .map(|value| if *value == 0 { 0 } else { decrypt.decrypt_ptr(*value) })
                    .collect(),
                selected_recipe: Some(recipe),
                selected_values: terminals.clone(),
            }],
            accepted: false,
            rejection_predicates: if accepted {
                Vec::new()
            } else {
                vec![format!(
                    "fewer than {} non-null terminals closed through exact retained {} identity and acyclic outer chains",
                    spec.minimum_non_null_samples, spec.target_class
                )]
            },
        });
        if accepted {
            candidates.push((recipe, terminals, non_null));
        }
    }
    let viable = candidates.len().try_into().unwrap_or(u32::MAX);
    let outcome = match candidates.as_slice() {
        [] => DiscoveryOutcome::Missing {
            diagnostic: format!(
                "no Raw or Xe pointer recipe for Engine.{}::{} produced enough exact non-null {} terminals",
                spec.declaration_owner, spec.property, spec.target_class
            ),
        },
        [(_, _, _)] => DiscoveryOutcome::Unique {
            value: RuntimeDiscoveryValue::MemberOffset {
                offset: property.offset,
            },
        },
        _ => DiscoveryOutcome::Ambiguous {
            diagnostic: format!(
                "{} pointer recipes for Engine.{}::{} produced valid but distinct terminal cohorts",
                candidates.len(),
                spec.declaration_owner,
                spec.property
            ),
        },
    };
    let accepted = u32::from(matches!(outcome, DiscoveryOutcome::Unique { .. }));
    if accepted == 1
        && let Some(candidate) = debug_candidates
            .iter_mut()
            .find(|candidate| candidate.rejection_predicates.is_empty())
    {
        candidate.accepted = true;
    }
    let (path, terminal_addresses, validations) = candidates
        .first()
        .filter(|_| accepted == 1)
        .map_or_else(
            || (None, Vec::new(), Vec::new()),
            |(recipe, _, non_null)| {
                let count = non_null.len().try_into().unwrap_or(u32::MAX);
                (
                    Some(RuntimePathRecipe {
                        edges: vec![RuntimePathEdge {
                            source: spec.source_role,
                            destination: spec.destination_role,
                            location: RuntimePathLocation::MemberOffset(property.offset),
                            pointer_recipe: *recipe,
                            transition: RuntimeTransitionKind::UObject,
                        }],
                        array: None,
                    }),
                    non_null.clone(),
                    vec![
                        ValidationEvidence {
                            predicate: ValidationPredicate::ExactClassMembership,
                            sample_count: count,
                            passed_count: count,
                            detail: format!(
                                "every non-null {} terminal resolves through the retained GObjects Walk to {} or an exact captured subclass",
                                spec.property, spec.target_class
                            ),
                        },
                        ValidationEvidence {
                            predicate: ValidationPredicate::OuterChainAcyclic,
                            sample_count: count,
                            passed_count: count,
                            detail: if spec.require_terminal_outer_reaches_source {
                                "every selected terminal has a bounded acyclic retained outer chain that reaches its source Actor"
                                    .into()
                            } else {
                                "every selected terminal has a bounded acyclic retained outer chain"
                                    .into()
                            },
                        },
                    ],
                )
            },
        );
    SelectedPointerMemberDiscovery {
        record: RuntimeDiscoveryRecord {
            id: spec.id,
            outcome,
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
            runtime_refresh_id: None,
            accounting: CandidateAccounting {
                examined,
                viable,
                accepted,
            },
            anchors: [
                SemanticAnchor::ExactClassName {
                    full_name: format!("/Script/Engine.{}", spec.target_class),
                },
                SemanticAnchor::RuntimeValueInvariant {
                    description: format!(
                        "exact Engine.{}::{} member validated across a bounded exact {} cohort without numeric ranking",
                        spec.declaration_owner, spec.property, spec.source_class
                    ),
                },
            ]
            .into_iter()
            .chain(spec.require_terminal_outer_reaches_source.then(|| {
                SemanticAnchor::RuntimeOwnershipChain {
                    description:
                        "each selected terminal's retained outer chain reaches its source Actor"
                            .into(),
                }
            }))
            .collect(),
            validations,
            dependencies: vec![exact_declaration_dependency(snapshot, selector)],
            path,
        },
        terminal_addresses,
        debug_candidates,
    }
}

struct OwnershipMemberNomination {
    windows: Vec<CandidateWindow>,
    selectors: Vec<SdkSelector>,
    sdk_gap: bool,
}

fn nominate_ownership_member(
    snapshot: &SdkSnapshot,
    declaration_owner: &str,
    gap_owner: &str,
    property_names: &[&str],
    expected_boundary: BoundaryKind,
    expected_target: &str,
    minimum_size: u32,
) -> Result<OwnershipMemberNomination, String> {
    let declaration_count = property_names
        .iter()
        .map(|property| {
            snapshot
                .exact_matches(&SdkSelector {
                    package: "Engine".into(),
                    owner_kind: AggregateKind::Class,
                    owner: declaration_owner.into(),
                    property: (*property).into(),
                })
                .len()
        })
        .sum::<usize>();
    if declaration_count > 0 {
        let (window, selectors) = nominate_exact_ownership_member(
            snapshot,
            declaration_owner,
            property_names,
            expected_boundary,
            expected_target,
            minimum_size,
        )?;
        return Ok(OwnershipMemberNomination {
            windows: vec![window],
            selectors,
            sdk_gap: false,
        });
    }

    let aggregate = snapshot
        .aggregate(&AggregateIdentity {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: gap_owner.into(),
        })
        .ok_or_else(|| {
            format!(
                "ownership role Engine.{declaration_owner} requires an exact declaration named {} or the exact Engine.{gap_owner} aggregate for bounded SDK-gap nomination",
                property_names.join(" or ")
            )
        })?;
    let windows = contiguous_qword_windows(&unreflected_qword_offsets(aggregate));
    if windows.is_empty() {
        return Err(format!(
            "ownership role Engine.{declaration_owner} has no exact declaration named {} and Engine.{gap_owner} has no bounded unreflected qword gaps",
            property_names.join(" or ")
        ));
    }
    Ok(OwnershipMemberNomination {
        windows,
        selectors: Vec::new(),
        sdk_gap: true,
    })
}

fn contiguous_qword_windows(offsets: &[u32]) -> Vec<CandidateWindow> {
    let mut windows = Vec::new();
    let Some(&first) = offsets.first() else {
        return windows;
    };
    let mut start = first;
    let mut previous = first;
    for &offset in &offsets[1..] {
        if offset == previous.saturating_add(8) {
            previous = offset;
            continue;
        }
        windows.push(CandidateWindow {
            start,
            end_exclusive: previous.saturating_add(8),
            alignment: 8,
        });
        start = offset;
        previous = offset;
    }
    windows.push(CandidateWindow {
        start,
        end_exclusive: previous.saturating_add(8),
        alignment: 8,
    });
    windows
}

fn nominate_exact_ownership_member(
    snapshot: &SdkSnapshot,
    owner: &str,
    property_names: &[&str],
    expected_boundary: BoundaryKind,
    expected_target: &str,
    minimum_size: u32,
) -> Result<(CandidateWindow, Vec<SdkSelector>), String> {
    let mut candidates = BTreeMap::<(u32, u32), Vec<SdkSelector>>::new();
    for property in property_names {
        let selector = SdkSelector {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: owner.into(),
            property: (*property).into(),
        };
        let matches = snapshot.exact_matches(&selector);
        if matches.len() > 1 {
            return Err(format!(
                "ownership role {owner}::{property} has {} exact declarations",
                matches.len()
            ));
        }
        let Some(resolved) = matches.first() else {
            continue;
        };
        let field = resolved.property;
        if field.normalized_type.boundary != expected_boundary
            || field.normalized_type.target.as_ref().is_none_or(|target| {
                target.package != "Engine"
                    || target.owner_kind != AggregateKind::Class
                    || target.owner != expected_target
            })
            || field.size < minimum_size
            || !field.offset.is_multiple_of(8)
        {
            return Err(format!(
                "exact declaration Engine.{owner}::{property} does not have the required {expected_boundary:?} Engine.{expected_target} shape"
            ));
        }
        let end = field
            .offset
            .checked_add(field.size)
            .ok_or_else(|| format!("Engine.{owner}::{property} declaration range overflowed"))?;
        candidates
            .entry((field.offset, end))
            .or_default()
            .push(selector);
    }
    if candidates.len() != 1 {
        return Err(if candidates.is_empty() {
            format!(
                "ownership role Engine.{owner} requires one exact declaration named {}",
                property_names.join(" or ")
            )
        } else {
            format!(
                "ownership role Engine.{owner} has {} distinct exact declaration candidates",
                candidates.len()
            )
        });
    }
    let ((start, end_exclusive), mut selectors) = candidates
        .into_iter()
        .next()
        .expect("one exact ownership nomination");
    selectors.sort_by(|left, right| left.property.cmp(&right.property));
    Ok((
        CandidateWindow {
            start,
            end_exclusive,
            alignment: 8,
        },
        selectors,
    ))
}

pub fn discover_world_ownership(
    memory: &impl MemoryReader,
    decrypt: &impl PointerDecrypt,
    probe: WorldOwnershipProbe<'_>,
) -> WorldOwnershipDiscovery {
    let world_windows = [probe.world_window];
    let game_instance_windows = [probe.game_instance_window];
    let local_player_windows = [probe.local_player_window];
    discover_world_ownership_in_windows(
        memory,
        decrypt,
        probe,
        &world_windows,
        &game_instance_windows,
        &local_player_windows,
    )
}

fn discover_world_ownership_in_windows(
    memory: &impl MemoryReader,
    decrypt: &impl PointerDecrypt,
    probe: WorldOwnershipProbe<'_>,
    world_windows: &[CandidateWindow],
    game_instance_windows: &[CandidateWindow],
    local_player_windows: &[CandidateWindow],
) -> WorldOwnershipDiscovery {
    let windows_supported = !world_windows.is_empty()
        && !game_instance_windows.is_empty()
        && !local_player_windows.is_empty()
        && world_windows
            .iter()
            .chain(game_instance_windows)
            .chain(local_player_windows)
            .copied()
            .all(supported_pointer_window);
    let class_sets_supported = !probe.world_class_addresses.is_empty()
        && !probe.game_instance_class_addresses.is_empty()
        && !probe.local_player_class_addresses.is_empty()
        && !probe.player_controller_class_addresses.is_empty();
    let array_span_supported = probe.array_layout_span >= 16
        && probe.array_layout_span <= 64
        && probe.array_layout_span.is_multiple_of(8);
    if !windows_supported || !array_span_supported {
        return ownership_discovery(
            &probe,
            DiscoveryOutcome::Unsupported {
                diagnostic: "ownership-chain member windows must be nonempty with power-of-two alignment of at least eight bytes, and the array-layout span must be an eight-byte-aligned value from 16 through 64".into(),
            },
            Vec::new(),
            0,
            Vec::new(),
        );
    }
    if !class_sets_supported {
        return ownership_discovery(
            &probe,
            DiscoveryOutcome::Unsupported {
                diagnostic: "ownership-chain discovery requires exact captured World, GameInstance, LocalPlayer, and PlayerController class identities".into(),
            },
            Vec::new(),
            0,
            Vec::new(),
        );
    }
    if !is_exact_instance(
        probe.objects,
        probe.world_address,
        probe.world_class_addresses,
    ) || !retained_outer_chain_is_acyclic(probe.objects, probe.world_address)
    {
        return ownership_discovery(
            &probe,
            DiscoveryOutcome::Missing {
                diagnostic: format!(
                    "selected GWorld address 0x{:016X} is not a retained exact World instance with a bounded acyclic outer chain",
                    probe.world_address
                ),
            },
            Vec::new(),
            0,
            Vec::new(),
        );
    }

    let mut examined = 0u32;
    let mut candidates = BTreeSet::new();
    let mut debug_candidates = Vec::new();
    let mut read_failure = None;
    let mut world_window_bytes = Vec::new();
    for &window in world_windows {
        match read_member_window(memory, probe.world_address, window, "World member window") {
            Ok(bytes) => world_window_bytes.push((window, bytes)),
            Err(diagnostic) => {
                return ownership_discovery(
                    &probe,
                    DiscoveryOutcome::ReadFailed { diagnostic },
                    Vec::new(),
                    0,
                    Vec::new(),
                );
            }
        }
    }
    let mut game_instance_window_bytes = BTreeMap::<(u64, u32, u32), Vec<u8>>::new();
    let mut local_player_window_bytes = BTreeMap::<(u64, u32, u32), Vec<u8>>::new();

    'world_fields: for (world_window, world_bytes) in &world_window_bytes {
        for game_instance_offset in pointer_offsets(*world_window) {
            let raw_game_instance = read_u64(
                world_bytes,
                (game_instance_offset - world_window.start) as usize,
            );
            for (game_instance_recipe, game_instance_address) in
                pointer_decodings(decrypt, raw_game_instance)
            {
                if !is_exact_instance(
                    probe.objects,
                    game_instance_address,
                    probe.game_instance_class_addresses,
                ) || !retained_outer_chain_is_acyclic(probe.objects, game_instance_address)
                {
                    continue;
                }
                for &game_instance_window in game_instance_windows {
                    let game_instance_key = (
                        game_instance_address,
                        game_instance_window.start,
                        game_instance_window.end_exclusive,
                    );
                    if let std::collections::btree_map::Entry::Vacant(entry) =
                        game_instance_window_bytes.entry(game_instance_key)
                    {
                        let bytes = match read_member_window(
                            memory,
                            game_instance_address,
                            game_instance_window,
                            "GameInstance member window",
                        ) {
                            Ok(bytes) => bytes,
                            Err(error) => {
                                read_failure = Some(error);
                                break 'world_fields;
                            }
                        };
                        entry.insert(bytes);
                    }
                    let game_instance_bytes = &game_instance_window_bytes[&game_instance_key];

                    for local_players_field_offset in pointer_offsets(game_instance_window) {
                        let field_base =
                            (local_players_field_offset - game_instance_window.start) as usize;
                        for (data_member_offset, count_member_offset, capacity_member_offset) in
                            array_layout_candidates(probe.array_layout_span)
                        {
                            let layout_end = data_member_offset
                                .saturating_add(8)
                                .max(count_member_offset.saturating_add(4))
                                .max(capacity_member_offset.saturating_add(4));
                            let Some(field_end) =
                                local_players_field_offset.checked_add(layout_end)
                            else {
                                continue;
                            };
                            if field_end > game_instance_window.end_exclusive {
                                continue;
                            }
                            let raw_data = read_u64(
                                game_instance_bytes,
                                field_base + data_member_offset as usize,
                            );
                            let count = read_u32(
                                game_instance_bytes,
                                field_base + count_member_offset as usize,
                            );
                            let capacity = read_u32(
                                game_instance_bytes,
                                field_base + capacity_member_offset as usize,
                            );
                            for (data_recipe, data) in pointer_decodings(decrypt, raw_data) {
                                if !is_canonical_user_address(data)
                                    || count == 0
                                    || count > capacity
                                    || capacity > MAX_RUNTIME_ARRAY_ELEMENTS
                                {
                                    continue;
                                }
                                // The production ownership contract consumes only
                                // LocalPlayers[0]. Later elements never rank, rescue,
                                // or make the selected index-zero chain ambiguous.
                                let byte_count = 8usize;
                                let elements = match read_candidate_exact(
                                    memory,
                                    data,
                                    byte_count,
                                    &format!(
                                        "LocalPlayers elements for GameInstance field 0x{local_players_field_offset:X}"
                                    ),
                                ) {
                                    Ok(Some(bytes)) => bytes,
                                    Ok(None) => continue,
                                    Err(error) => {
                                        read_failure = Some(error);
                                        break 'world_fields;
                                    }
                                };
                                let raw_local_players = vec![u64::from_le_bytes(
                                    elements[..8].try_into().expect("exact first qword"),
                                )];
                                for (element_recipe, local_player_addresses) in
                                    pointer_cohort_decodings(decrypt, &raw_local_players)
                                {
                                    if !local_player_addresses.iter().all(|address| {
                                        is_exact_instance(
                                            probe.objects,
                                            *address,
                                            probe.local_player_class_addresses,
                                        ) && retained_outer_chain_is_acyclic(
                                            probe.objects,
                                            *address,
                                        )
                                    }) {
                                        continue;
                                    }
                                    for &local_player_window in local_player_windows {
                                        for &local_player_address in &local_player_addresses {
                                            let local_player_key = (
                                                local_player_address,
                                                local_player_window.start,
                                                local_player_window.end_exclusive,
                                            );
                                            if let std::collections::btree_map::Entry::Vacant(
                                                entry,
                                            ) = local_player_window_bytes.entry(local_player_key)
                                            {
                                                let bytes = match read_member_window(
                                                    memory,
                                                    local_player_address,
                                                    local_player_window,
                                                    "LocalPlayer member window",
                                                ) {
                                                    Ok(bytes) => bytes,
                                                    Err(error) => {
                                                        read_failure = Some(error);
                                                        break 'world_fields;
                                                    }
                                                };
                                                entry.insert(bytes);
                                            }
                                        }

                                        for player_controller_offset in
                                            pointer_offsets(local_player_window)
                                        {
                                            let raw_controllers = local_player_addresses
                                                .iter()
                                                .map(|local_player_address| {
                                                    let bytes = &local_player_window_bytes[&(
                                                        *local_player_address,
                                                        local_player_window.start,
                                                        local_player_window.end_exclusive,
                                                    )];
                                                    read_u64(
                                                        bytes,
                                                        (player_controller_offset
                                                            - local_player_window.start)
                                                            as usize,
                                                    )
                                                })
                                                .collect::<Vec<_>>();
                                            for (
                                                player_controller_recipe,
                                                player_controller_addresses,
                                            ) in
                                                pointer_cohort_decodings(decrypt, &raw_controllers)
                                            {
                                                let candidate_index = examined;
                                                examined = examined.saturating_add(1);
                                                let accepted_terminal = player_controller_addresses
                                                    .iter()
                                                    .all(|address| {
                                                        is_exact_instance(
                                                            probe.objects,
                                                            *address,
                                                            probe.player_controller_class_addresses,
                                                        ) && retained_outer_chain_is_acyclic(
                                                            probe.objects,
                                                            *address,
                                                        )
                                                    });
                                                let rejection_predicates = if accepted_terminal {
                                                    Vec::new()
                                                } else {
                                                    vec!["decoded PlayerController values do not all close through exact retained class identity and acyclic outer chains".into()]
                                                };
                                                debug_candidates.push(DiscoveryDebugCandidate {
                                                    discovery: DiscoveryReference::Runtime(
                                                        RuntimeOffsetId::GameInstance,
                                                    ),
                                                    candidate_index,
                                                    storage_rva: None,
                                                    steps: vec![
                                                        DiscoveryDebugPointerStep {
                                                            label: "UWorld::GameInstance".into(),
                                                            member_offset: Some(
                                                                game_instance_offset,
                                                            ),
                                                            raw_values: vec![raw_game_instance],
                                                            raw_decoded_values: vec![
                                                                raw_game_instance,
                                                            ],
                                                            xe_decoded_values: vec![
                                                                decrypt
                                                                    .decrypt_ptr(raw_game_instance),
                                                            ],
                                                            selected_recipe: Some(
                                                                game_instance_recipe,
                                                            ),
                                                            selected_values: vec![
                                                                game_instance_address,
                                                            ],
                                                        },
                                                        DiscoveryDebugPointerStep {
                                                            label:
                                                                "GameInstance::LocalPlayers data"
                                                                    .into(),
                                                            member_offset: Some(
                                                                local_players_field_offset,
                                                            ),
                                                            raw_values: vec![raw_data],
                                                            raw_decoded_values: vec![raw_data],
                                                            xe_decoded_values: vec![
                                                                decrypt.decrypt_ptr(raw_data),
                                                            ],
                                                            selected_recipe: Some(data_recipe),
                                                            selected_values: vec![data],
                                                        },
                                                        DiscoveryDebugPointerStep {
                                                            label: "LocalPlayers[0]".into(),
                                                            member_offset: None,
                                                            raw_values: raw_local_players.clone(),
                                                            raw_decoded_values: raw_local_players
                                                                .clone(),
                                                            xe_decoded_values: raw_local_players
                                                                .iter()
                                                                .map(|value| {
                                                                    decrypt.decrypt_ptr(*value)
                                                                })
                                                                .collect(),
                                                            selected_recipe: Some(element_recipe),
                                                            selected_values: local_player_addresses
                                                                .clone(),
                                                        },
                                                        DiscoveryDebugPointerStep {
                                                            label: "LocalPlayer::PlayerController"
                                                                .into(),
                                                            member_offset: Some(
                                                                player_controller_offset,
                                                            ),
                                                            raw_values: raw_controllers.clone(),
                                                            raw_decoded_values: raw_controllers
                                                                .clone(),
                                                            xe_decoded_values: raw_controllers
                                                                .iter()
                                                                .map(|value| {
                                                                    decrypt.decrypt_ptr(*value)
                                                                })
                                                                .collect(),
                                                            selected_recipe: Some(
                                                                player_controller_recipe,
                                                            ),
                                                            selected_values:
                                                                player_controller_addresses.clone(),
                                                        },
                                                    ],
                                                    accepted: false,
                                                    rejection_predicates,
                                                });
                                                if accepted_terminal {
                                                    candidates.insert(OwnershipChainCandidate {
                                                        game_instance_offset,
                                                        game_instance_recipe,
                                                        game_instance_address,
                                                        local_players_field_offset,
                                                        data_member_offset,
                                                        data_recipe,
                                                        count_member_offset,
                                                        capacity_member_offset,
                                                        element_recipe,
                                                        local_player_addresses:
                                                            local_player_addresses.clone(),
                                                        player_controller_offset,
                                                        player_controller_recipe,
                                                        player_controller_addresses,
                                                        local_player_count: count,
                                                    });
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
        }
    }

    let candidates = candidates.into_iter().collect::<Vec<_>>();
    let viable = candidates.len().try_into().unwrap_or(u32::MAX);
    let outcome = if let Some(diagnostic) = read_failure {
        DiscoveryOutcome::ReadFailed { diagnostic }
    } else if candidates.is_empty() {
        DiscoveryOutcome::Missing {
            diagnostic: format!(
                "no complete bounded World -> GameInstance -> LocalPlayers -> PlayerController forward-reference chain survived across {examined} terminal field/layout/pointer-recipe candidates"
            ),
        }
    } else if candidates.len() > 1 {
        for candidate in &mut debug_candidates {
            if candidate.rejection_predicates.is_empty() {
                candidate
                    .rejection_predicates
                    .push("another complete ownership-chain candidate also survived".into());
            }
        }
        DiscoveryOutcome::Ambiguous {
            diagnostic: format!(
                "{} complete ownership-chain field/layout/pointer-recipe candidates survived: {}",
                candidates.len(),
                candidates
                    .iter()
                    .map(|candidate| format!(
                        "game_instance=0x{:X}({:?})/local_players=0x{:X}[data=0x{:X}({:?}),count=0x{:X},capacity=0x{:X},elements={:?}]/player_controller=0x{:X}({:?})",
                        candidate.game_instance_offset,
                        candidate.game_instance_recipe,
                        candidate.local_players_field_offset,
                        candidate.data_member_offset,
                        candidate.data_recipe,
                        candidate.count_member_offset,
                        candidate.capacity_member_offset,
                        candidate.element_recipe,
                        candidate.player_controller_offset,
                        candidate.player_controller_recipe,
                    ))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    } else {
        if let Some(candidate) = debug_candidates
            .iter_mut()
            .find(|candidate| candidate.rejection_predicates.is_empty())
        {
            candidate.accepted = true;
        }
        DiscoveryOutcome::Unique {
            value: RuntimeDiscoveryValue::MemberOffset {
                offset: candidates[0].game_instance_offset,
            },
        }
    };
    ownership_discovery(
        &probe,
        outcome,
        candidates,
        examined.max(viable),
        debug_candidates,
    )
}

fn ownership_discovery(
    probe: &WorldOwnershipProbe<'_>,
    outcome: DiscoveryOutcome<RuntimeDiscoveryValue>,
    candidates: Vec<OwnershipChainCandidate>,
    examined: u32,
    debug_candidates: Vec<DiscoveryDebugCandidate>,
) -> WorldOwnershipDiscovery {
    let viable = candidates.len().try_into().unwrap_or(u32::MAX);
    let accepted = u32::from(
        candidates.len() == 1 && outcome.status() == crate::sdk_snapshot::DiscoveryStatus::Unique,
    );
    let accounting = CandidateAccounting {
        examined,
        viable,
        accepted,
    };
    let player_controller_addresses = candidates
        .first()
        .filter(|_| accepted == 1)
        .map(|candidate| candidate.player_controller_addresses.clone())
        .unwrap_or_default();
    let anchors = |exact_class: &str| {
        vec![
            SemanticAnchor::ExactClassName {
                full_name: exact_class.into(),
            },
            SemanticAnchor::RuntimeValueInvariant {
                description: "one complete bounded ownership chain must survive; partial links and equal-valued alternatives are not selected independently".into(),
            },
        ]
    };

    let common_validations = candidates.first().filter(|_| accepted == 1).map_or_else(
        Vec::new,
        |candidate| {
            let local_player_count = candidate.local_player_count;
            let selected_object_count = 4;
            vec![
                ValidationEvidence {
                    predicate: ValidationPredicate::CanonicalPointer,
                    sample_count: selected_object_count,
                    passed_count: selected_object_count,
                    detail: "the selected GameInstance, LocalPlayers storage, element zero, and PlayerController pointers decode through one recipe per semantic role to canonical user addresses; later LocalPlayers elements were not read for selection".into(),
                },
                ValidationEvidence {
                    predicate: ValidationPredicate::BoundedCount,
                    sample_count: 1,
                    passed_count: 1,
                    detail: format!("the selected LocalPlayers count {local_player_count} is at least one, does not exceed capacity, and is within the runtime bound; only element zero participates"),
                },
                ValidationEvidence {
                    predicate: ValidationPredicate::ExactClassMembership,
                    sample_count: selected_object_count,
                    passed_count: selected_object_count,
                    detail: "the selected World, GameInstance, LocalPlayers[0], and PlayerController resolve through the retained GObjects Walk to exact captured class identities".into(),
                },
                ValidationEvidence {
                    predicate: ValidationPredicate::OuterChainAcyclic,
                    sample_count: selected_object_count,
                    passed_count: selected_object_count,
                    detail: "the selected World, GameInstance, LocalPlayers[0], and PlayerController have independently retained bounded acyclic outer chains; forward references do not assume reverse UObject ownership".into(),
                },
            ]
        },
    );
    let outcome_for = |id| match (&outcome, candidates.as_slice(), id) {
        (DiscoveryOutcome::Unique { .. }, [candidate], RuntimeOffsetId::GameInstance) => {
            DiscoveryOutcome::Unique {
                value: RuntimeDiscoveryValue::MemberOffset {
                    offset: candidate.game_instance_offset,
                },
            }
        }
        (DiscoveryOutcome::Unique { .. }, [candidate], RuntimeOffsetId::LocalPlayers) => {
            DiscoveryOutcome::Unique {
                value: RuntimeDiscoveryValue::ArrayField {
                    field_offset: candidate.local_players_field_offset,
                    data_member_offset: candidate.data_member_offset,
                    count_member_offset: candidate.count_member_offset,
                    capacity_member_offset: candidate.capacity_member_offset,
                },
            }
        }
        (DiscoveryOutcome::Unique { .. }, [candidate], RuntimeOffsetId::PlayerController) => {
            DiscoveryOutcome::Unique {
                value: RuntimeDiscoveryValue::MemberOffset {
                    offset: candidate.player_controller_offset,
                },
            }
        }
        (DiscoveryOutcome::Missing { diagnostic }, _, _) => DiscoveryOutcome::Missing {
            diagnostic: diagnostic.clone(),
        },
        (DiscoveryOutcome::Ambiguous { diagnostic }, _, _) => DiscoveryOutcome::Ambiguous {
            diagnostic: diagnostic.clone(),
        },
        (DiscoveryOutcome::Unsupported { diagnostic }, _, _) => DiscoveryOutcome::Unsupported {
            diagnostic: diagnostic.clone(),
        },
        (DiscoveryOutcome::ReadFailed { diagnostic }, _, _) => DiscoveryOutcome::ReadFailed {
            diagnostic: diagnostic.clone(),
        },
        _ => DiscoveryOutcome::Unsupported {
            diagnostic: "ownership discovery produced inconsistent internal candidate state".into(),
        },
    };
    let record = |id| {
        let path = if accepted == 1 {
            let candidate = candidates
                .first()
                .expect("one accepted ownership candidate");
            match id {
                RuntimeOffsetId::GameInstance => Some(RuntimePathRecipe {
                    edges: vec![RuntimePathEdge {
                        source: RuntimePathRole::World,
                        destination: RuntimePathRole::GameInstance,
                        location: RuntimePathLocation::MemberOffset(candidate.game_instance_offset),
                        pointer_recipe: candidate.game_instance_recipe,
                        transition: RuntimeTransitionKind::UObject,
                    }],
                    array: None,
                }),
                RuntimeOffsetId::LocalPlayers => Some(RuntimePathRecipe {
                    edges: vec![RuntimePathEdge {
                        source: RuntimePathRole::GameInstance,
                        destination: RuntimePathRole::LocalPlayers,
                        location: RuntimePathLocation::MemberOffset(
                            candidate.local_players_field_offset,
                        ),
                        pointer_recipe: candidate.data_recipe,
                        transition: RuntimeTransitionKind::Array,
                    }],
                    array: Some(RuntimeArrayGeometry {
                        owner: RuntimeArrayOwner::UObject,
                        field_offset: candidate.local_players_field_offset,
                        data_member_offset: candidate.data_member_offset,
                        count_member_offset: candidate.count_member_offset,
                        capacity_member_offset: candidate.capacity_member_offset,
                        data_recipe: candidate.data_recipe,
                        element_recipe: candidate.element_recipe,
                    }),
                }),
                RuntimeOffsetId::PlayerController => Some(RuntimePathRecipe {
                    edges: vec![RuntimePathEdge {
                        source: RuntimePathRole::LocalPlayer,
                        destination: RuntimePathRole::PlayerController,
                        location: RuntimePathLocation::MemberOffset(
                            candidate.player_controller_offset,
                        ),
                        pointer_recipe: candidate.player_controller_recipe,
                        transition: RuntimeTransitionKind::UObject,
                    }],
                    array: None,
                }),
                _ => None,
            }
        } else {
            None
        };
        RuntimeDiscoveryRecord {
            id,
            outcome: outcome_for(id),
            build: probe.build.clone(),
            capture_id: probe.capture_id.clone(),
            runtime_refresh_id: None,
            accounting,
            anchors: anchors(ownership_class_name(id)),
            validations: common_validations.clone(),
            dependencies: Vec::new(),
            path,
        }
    };
    let debug_candidates = debug_candidates
        .into_iter()
        .flat_map(|candidate| {
            [
                RuntimeOffsetId::GameInstance,
                RuntimeOffsetId::LocalPlayers,
                RuntimeOffsetId::PlayerController,
            ]
            .map(|id| {
                let mut candidate = candidate.clone();
                candidate.discovery = DiscoveryReference::Runtime(id);
                candidate
            })
        })
        .collect();
    WorldOwnershipDiscovery {
        game_instance: record(RuntimeOffsetId::GameInstance),
        local_players: record(RuntimeOffsetId::LocalPlayers),
        player_controller: record(RuntimeOffsetId::PlayerController),
        player_controller_addresses,
        debug_candidates,
    }
}

fn ownership_class_name(id: RuntimeOffsetId) -> &'static str {
    match id {
        RuntimeOffsetId::GameInstance => "/Script/Engine.GameInstance",
        RuntimeOffsetId::LocalPlayers => "/Script/Engine.LocalPlayer",
        RuntimeOffsetId::PlayerController => "/Script/Engine.PlayerController",
        _ => "/Script/Engine.World",
    }
}

fn unresolved_world_ownership(
    snapshot: &SdkSnapshot,
    outcome: DiscoveryOutcome<RuntimeDiscoveryValue>,
) -> WorldOwnershipDiscovery {
    let empty = BTreeSet::new();
    ownership_discovery(
        &WorldOwnershipProbe {
            world_address: 0,
            objects: &ObjectSnapshot::from_entries(Vec::new()),
            world_class_addresses: &empty,
            game_instance_class_addresses: &empty,
            local_player_class_addresses: &empty,
            player_controller_class_addresses: &empty,
            world_window: CandidateWindow {
                start: 0,
                end_exclusive: 0,
                alignment: 8,
            },
            game_instance_window: CandidateWindow {
                start: 0,
                end_exclusive: 0,
                alignment: 8,
            },
            local_player_window: CandidateWindow {
                start: 0,
                end_exclusive: 0,
                alignment: 8,
            },
            array_layout_span: 0,
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
        },
        outcome,
        Vec::new(),
        0,
        Vec::new(),
    )
}

fn runtime_dependency(snapshot: &SdkSnapshot, id: RuntimeOffsetId) -> DiscoveryDependency {
    DiscoveryDependency {
        discovery: DiscoveryReference::Runtime(id),
        build: snapshot.provenance.build.clone(),
        capture_id: snapshot.provenance.capture_id.clone(),
    }
}

fn exact_declaration_dependency(
    snapshot: &SdkSnapshot,
    selector: SdkSelector,
) -> DiscoveryDependency {
    DiscoveryDependency {
        discovery: DiscoveryReference::ExactDeclaration(selector),
        build: snapshot.provenance.build.clone(),
        capture_id: snapshot.provenance.capture_id.clone(),
    }
}

fn supported_pointer_window(window: CandidateWindow) -> bool {
    window.start < window.end_exclusive
        && window.alignment.is_power_of_two()
        && window.alignment >= 8
        && window.end_exclusive - window.start >= 8
}

fn pointer_offsets(window: CandidateWindow) -> impl Iterator<Item = u32> {
    let first = align_up(window.start, window.alignment);
    let end = window.end_exclusive.saturating_sub(8).saturating_add(1);
    (first..end).step_by(window.alignment as usize)
}

fn is_exact_instance(
    objects: &ObjectSnapshot,
    address: u64,
    class_addresses: &BTreeSet<u64>,
) -> bool {
    is_canonical_user_address(address)
        && objects
            .get(address)
            .is_some_and(|object| class_addresses.contains(&object.class_ptr))
}

fn retained_outer_chain_reaches(
    objects: &ObjectSnapshot,
    address: u64,
    expected_outer: u64,
) -> bool {
    let mut current = address;
    let mut seen = BTreeSet::new();
    for _ in 0..128 {
        if current == expected_outer {
            return true;
        }
        if current == 0 || !seen.insert(current) {
            return false;
        }
        let Some(object) = objects.get(current) else {
            return false;
        };
        current = object.outer_ptr;
    }
    false
}

fn retained_outer_chain_is_acyclic(objects: &ObjectSnapshot, address: u64) -> bool {
    let mut current = address;
    let mut seen = BTreeSet::new();
    for _ in 0..128 {
        if current == 0 {
            return true;
        }
        if !seen.insert(current) {
            return false;
        }
        let Some(object) = objects.get(current) else {
            return false;
        };
        current = object.outer_ptr;
    }
    false
}

fn read_member_window(
    memory: &impl MemoryReader,
    base: u64,
    window: CandidateWindow,
    label: &str,
) -> Result<Vec<u8>, String> {
    let address = base
        .checked_add(window.start as u64)
        .ok_or_else(|| format!("{label} address overflowed"))?;
    read_exact(
        memory,
        address,
        (window.end_exclusive - window.start) as usize,
        label,
    )
}

fn read_exact(
    memory: &impl MemoryReader,
    address: u64,
    size: usize,
    label: &str,
) -> Result<Vec<u8>, String> {
    match memory.read_bytes(address, size) {
        Ok(bytes) if bytes.len() == size => Ok(bytes),
        Ok(bytes) => Err(format!(
            "{label} at 0x{address:016X} returned {} of {size} bytes",
            bytes.len()
        )),
        Err(error) => Err(format!("read {label} at 0x{address:016X}: {error:#}")),
    }
}

fn read_candidate_exact(
    memory: &impl MemoryReader,
    address: u64,
    size: usize,
    label: &str,
) -> Result<Option<Vec<u8>>, String> {
    let result = memory.read_outcome(address, size);
    if result.is_full_success() {
        return Ok(Some(result.bytes));
    }
    match result.outcome {
        crate::memory::MemoryReadOutcome::Invalid
        | crate::memory::MemoryReadOutcome::NonResident
        | crate::memory::MemoryReadOutcome::Partial
        | crate::memory::MemoryReadOutcome::MappingChanged
        | crate::memory::MemoryReadOutcome::Failed => Ok(None),
        crate::memory::MemoryReadOutcome::PageTableReadFailed
        | crate::memory::MemoryReadOutcome::ProcessUnavailable
        | crate::memory::MemoryReadOutcome::TransportFailed => {
            Err(format!("read {label}: {}", result.diagnostic()))
        }
        crate::memory::MemoryReadOutcome::Success => Err(format!(
            "{label} at 0x{address:016X} returned {} of {size} bytes",
            result.bytes.len()
        )),
    }
}

pub fn captured_class_addresses(
    snapshot: &SdkSnapshot,
    objects: &ObjectSnapshot,
    base_package: &str,
    base_class: &str,
) -> anyhow::Result<BTreeSet<u64>> {
    let base = snapshot
        .aggregate(&AggregateIdentity {
            package: base_package.into(),
            owner_kind: AggregateKind::Class,
            owner: base_class.into(),
        })
        .ok_or_else(|| {
            anyhow::anyhow!("SDK Snapshot does not contain exact class {base_package}.{base_class}")
        })?;
    let classes = snapshot
        .aggregates()
        .filter(|aggregate| aggregate.kind == AggregateKind::Class)
        .collect::<Vec<_>>();
    let mut classes_by_cpp_name = BTreeMap::<&str, Vec<_>>::new();
    for &aggregate in &classes {
        classes_by_cpp_name
            .entry(aggregate.cpp_name.as_str())
            .or_default()
            .push(aggregate);
    }

    let mut identities = BTreeSet::new();
    for &aggregate in &classes {
        let mut current = Some(aggregate);
        let mut seen = BTreeSet::new();
        while let Some(candidate) = current {
            if !seen.insert((candidate.package.as_str(), candidate.name.as_str())) {
                anyhow::bail!(
                    "captured class inheritance contains a cycle while resolving {}.{}",
                    aggregate.package,
                    aggregate.name
                );
            }
            if candidate.package == base.package && candidate.name == base.name {
                identities.insert(captured_class_full_name(aggregate));
                break;
            }
            let Some(super_cpp) = candidate.super_cpp_name.as_deref() else {
                current = None;
                continue;
            };
            match classes_by_cpp_name.get(super_cpp).map(Vec::as_slice) {
                None | Some([]) => current = None,
                Some([super_candidate]) => current = Some(super_candidate),
                Some(super_candidates) => anyhow::bail!(
                    "captured superclass C++ identity {super_cpp} is ambiguous across {} aggregates",
                    super_candidates.len()
                ),
            }
        }
    }

    let addresses = retained_class_addresses(&objects.objects, &identities, |object| {
        objects.full_name(object)
    })?;
    if addresses.is_empty() {
        anyhow::bail!(
            "retained GObjects Walk contains no class objects for {base_package}.{base_class} or its captured subclasses"
        );
    }
    Ok(addresses)
}

fn captured_class_full_name(aggregate: &crate::sdk_snapshot::SdkAggregate) -> String {
    if aggregate.package.starts_with('/') {
        format!("{}.{}", aggregate.package, aggregate.name)
    } else {
        format!("/Script/{}.{}", aggregate.package, aggregate.name)
    }
}

pub fn captured_instance_addresses(
    snapshot: &SdkSnapshot,
    objects: &ObjectSnapshot,
    base_package: &str,
    base_class: &str,
) -> anyhow::Result<Vec<u64>> {
    let class_addresses = captured_class_addresses(snapshot, objects, base_package, base_class)?;
    let addresses = objects
        .objects
        .iter()
        .filter(|object| {
            class_addresses.contains(&object.class_ptr)
                && is_canonical_user_address(object.addr)
                && retained_outer_chain_is_acyclic(objects, object.addr)
        })
        .map(|object| object.addr)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    if addresses.is_empty() {
        anyhow::bail!(
            "retained GObjects Walk contains no exact {base_package}.{base_class} instances"
        );
    }
    Ok(addresses)
}

fn retained_class_addresses<F>(
    objects: &[crate::objects::ObjectInfo],
    identities: &BTreeSet<String>,
    mut exact_identity: F,
) -> anyhow::Result<BTreeSet<u64>>
where
    F: FnMut(&crate::objects::ObjectInfo) -> String,
{
    let mut matches = BTreeMap::<String, (u64, usize)>::new();
    for object in objects {
        let identity = exact_identity(object);
        if identities.contains(&identity) {
            let entry = matches.entry(identity).or_insert((object.addr, 0));
            entry.1 = entry.1.saturating_add(1);
        }
    }

    let mut addresses = BTreeSet::new();
    for identity in identities {
        match matches.get(identity) {
            None => {}
            Some((address, 1)) => {
                addresses.insert(*address);
            }
            Some((_, count)) => anyhow::bail!(
                "retained GObjects Walk contains {count} objects with exact class identity {identity}"
            ),
        }
    }
    Ok(addresses)
}

fn unresolved_actor_array(
    snapshot: &SdkSnapshot,
    outcome: DiscoveryOutcome<RuntimeDiscoveryValue>,
) -> RuntimeDiscoveryRecord {
    RuntimeDiscoveryRecord {
        id: RuntimeOffsetId::ActorsArray,
        outcome,
        build: snapshot.provenance.build.clone(),
        capture_id: snapshot.provenance.capture_id.clone(),
        runtime_refresh_id: None,
        accounting: CandidateAccounting {
            examined: 0,
            viable: 0,
            accepted: 0,
        },
        anchors: vec![SemanticAnchor::ExactClassName {
            full_name: "/Script/Engine.Actor".into(),
        }],
        validations: Vec::new(),
        dependencies: Vec::new(),
        path: None,
    }
}

fn unresolved_actor_array_discovery(
    snapshot: &SdkSnapshot,
    outcome: DiscoveryOutcome<RuntimeDiscoveryValue>,
) -> ActorArrayDiscovery {
    ActorArrayDiscovery {
        record: unresolved_actor_array(snapshot, outcome),
        actor_addresses: Vec::new(),
        debug_candidates: Vec::new(),
    }
}

fn unresolved_actor_gc_array_discovery(
    snapshot: &SdkSnapshot,
    outcome: DiscoveryOutcome<RuntimeDiscoveryValue>,
) -> ActorArrayDiscovery {
    ActorArrayDiscovery {
        record: RuntimeDiscoveryRecord {
            id: RuntimeOffsetId::ActorsForGc,
            outcome,
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
            runtime_refresh_id: None,
            accounting: CandidateAccounting {
                examined: 0,
                viable: 0,
                accepted: 0,
            },
            anchors: vec![SemanticAnchor::ExactClassName {
                full_name: "/Script/Engine.Actor".into(),
            }],
            validations: Vec::new(),
            dependencies: Vec::new(),
            path: None,
        },
        actor_addresses: Vec::new(),
        debug_candidates: Vec::new(),
    }
}

#[cfg(test)]
pub fn discover_actor_array(
    memory: &impl MemoryReader,
    decrypt: &impl PointerDecrypt,
    probe: ActorArrayProbe<'_>,
) -> RuntimeDiscoveryRecord {
    discover_actor_array_candidate(memory, decrypt, probe).0
}

fn discover_actor_array_candidate(
    memory: &impl MemoryReader,
    decrypt: &impl PointerDecrypt,
    probe: ActorArrayProbe<'_>,
) -> (
    RuntimeDiscoveryRecord,
    Vec<u64>,
    Vec<DiscoveryDebugCandidate>,
) {
    let mut examined = 0u32;
    let mut viable_layouts = BTreeSet::new();
    let mut debug_candidates = Vec::new();
    let mut read_failure = None;
    let mut readable_headers = 0u32;
    let mut unreadable_headers = 0u32;
    let window_supported = probe.window.start < probe.window.end_exclusive
        && probe.window.alignment.is_power_of_two()
        && probe.window.alignment >= 8
        && probe.window.end_exclusive - probe.window.start >= 16
        && probe.array_layout_span >= 16
        && probe.array_layout_span <= 64
        && probe.array_layout_span.is_multiple_of(8);

    if window_supported && !probe.actor_class_addresses.is_empty() {
        let first_offset = align_up(probe.window.start, probe.window.alignment);
        let last_start_exclusive = probe
            .window
            .end_exclusive
            .saturating_sub(16)
            .saturating_add(1);
        for offset in (first_offset..last_start_exclusive).step_by(probe.window.alignment as usize)
        {
            let Some(header_address) = probe.level_address.checked_add(offset as u64) else {
                read_failure = Some(format!(
                    "actor-array header address overflowed at member offset 0x{offset:X}"
                ));
                break;
            };
            let layout_span = probe
                .array_layout_span
                .min(probe.window.end_exclusive - offset)
                & !7;
            let header_size = layout_span as usize;
            let header = match read_candidate_exact(
                memory,
                header_address,
                header_size,
                &format!("actor-array header at member offset 0x{offset:X}"),
            ) {
                Ok(Some(header)) => {
                    readable_headers = readable_headers.saturating_add(1);
                    header
                }
                // An unreadable candidate region is not authority and does
                // not poison unrelated bounded native-header candidates.
                Ok(None) => {
                    unreadable_headers = unreadable_headers.saturating_add(1);
                    continue;
                }
                Err(error) => {
                    read_failure = Some(error);
                    break;
                }
            };
            for (data_member_offset, count_member_offset, capacity_member_offset) in
                array_layout_candidates(layout_span)
            {
                let raw_data = read_u64(&header, data_member_offset as usize);
                let count = read_u32(&header, count_member_offset as usize);
                let capacity = read_u32(&header, capacity_member_offset as usize);
                for (data_recipe, data) in pointer_decodings(decrypt, raw_data) {
                    if !is_canonical_user_address(data)
                        || count == 0
                        || count > capacity
                        || capacity > MAX_RUNTIME_ARRAY_ELEMENTS
                    {
                        let mut rejection_predicates = Vec::new();
                        if !is_canonical_user_address(data) {
                            rejection_predicates.push(
                                "array data did not decode to a canonical user address".into(),
                            );
                        }
                        if count == 0 {
                            rejection_predicates.push("array count is zero".into());
                        }
                        if count > capacity {
                            rejection_predicates.push("array count exceeds capacity".into());
                        }
                        if capacity > MAX_RUNTIME_ARRAY_ELEMENTS {
                            rejection_predicates
                                .push("array capacity exceeds the runtime safety bound".into());
                        }
                        debug_candidates.push(DiscoveryDebugCandidate {
                            discovery: DiscoveryReference::Runtime(RuntimeOffsetId::ActorsArray),
                            candidate_index: examined,
                            storage_rva: None,
                            steps: vec![DiscoveryDebugPointerStep {
                                label: "Actor Container::Actor Array data".into(),
                                member_offset: Some(offset.saturating_add(data_member_offset)),
                                raw_values: vec![raw_data],
                                raw_decoded_values: vec![raw_data],
                                xe_decoded_values: vec![decrypt.decrypt_ptr(raw_data)],
                                selected_recipe: Some(data_recipe),
                                selected_values: vec![data],
                            }],
                            accepted: false,
                            rejection_predicates,
                        });
                        examined = examined.saturating_add(1);
                        continue;
                    }
                    let Some(byte_count) = (count as usize).checked_mul(8) else {
                        continue;
                    };
                    let elements = match read_candidate_exact(
                        memory,
                        data,
                        byte_count,
                        &format!(
                            "actor-array elements for field 0x{offset:X} layout data=0x{data_member_offset:X}, count=0x{count_member_offset:X}, capacity=0x{capacity_member_offset:X}"
                        ),
                    ) {
                        Ok(Some(elements)) => elements,
                        Ok(None) => continue,
                        Err(error) => {
                            read_failure = Some(error);
                            break;
                        }
                    };
                    let raw_elements = elements
                        .chunks_exact(8)
                        .map(|bytes| {
                            u64::from_le_bytes(bytes.try_into().expect("exact qword chunk"))
                        })
                        .collect::<Vec<_>>();
                    for (element_recipe, pointers) in
                        pointer_cohort_decodings(decrypt, &raw_elements)
                    {
                        let candidate_index = examined;
                        examined = examined.saturating_add(1);
                        let mut actors = Vec::new();
                        let mut null_count = 0u32;
                        let mut identities = BTreeSet::new();
                        let mut valid = true;
                        for pointer in pointers {
                            if pointer == 0 {
                                null_count = null_count.saturating_add(1);
                                continue;
                            }
                            if !is_canonical_user_address(pointer)
                                || !probe.objects.get(pointer).is_some_and(|object| {
                                    probe.actor_class_addresses.contains(&object.class_ptr)
                                })
                            {
                                valid = false;
                                break;
                            }
                            identities.insert(pointer);
                            actors.push(pointer);
                        }
                        let non_null_count = u32::try_from(actors.len()).unwrap_or(u32::MAX);
                        // Tombstones and duplicated actor pointers are normal
                        // container states.  Keep them visible and bounded,
                        // while every non-null entry still has to close to an
                        // exact retained Actor class identity.
                        let tombstones_are_bounded = null_count <= count.saturating_mul(3) / 4;
                        let mut rejection_predicates = Vec::new();
                        if !valid {
                            rejection_predicates.push(
                                "one or more non-null elements failed canonical exact retained Actor identity"
                                    .into(),
                            );
                        }
                        if non_null_count == 0 {
                            rejection_predicates
                                .push("array contains no non-null Actor element".into());
                        }
                        if !tombstones_are_bounded {
                            rejection_predicates.push(
                                "array tombstones exceed the bounded three-quarter limit".into(),
                            );
                        }
                        debug_candidates.push(DiscoveryDebugCandidate {
                            discovery: DiscoveryReference::Runtime(RuntimeOffsetId::ActorsArray),
                            candidate_index,
                            storage_rva: None,
                            steps: vec![
                                DiscoveryDebugPointerStep {
                                    label: "Actor Container::Actor Array data".into(),
                                    member_offset: Some(offset.saturating_add(data_member_offset)),
                                    raw_values: vec![raw_data],
                                    raw_decoded_values: vec![raw_data],
                                    xe_decoded_values: vec![decrypt.decrypt_ptr(raw_data)],
                                    selected_recipe: Some(data_recipe),
                                    selected_values: vec![data],
                                },
                                DiscoveryDebugPointerStep {
                                    label: "Actor Array elements".into(),
                                    member_offset: None,
                                    raw_values: raw_elements.clone(),
                                    raw_decoded_values: raw_elements.clone(),
                                    xe_decoded_values: raw_elements
                                        .iter()
                                        .map(|value| decrypt.decrypt_ptr(*value))
                                        .collect(),
                                    selected_recipe: Some(element_recipe),
                                    selected_values: actors.clone(),
                                },
                            ],
                            accepted: false,
                            rejection_predicates,
                        });
                        if valid && non_null_count > 0 && tombstones_are_bounded {
                            let duplicate_count = non_null_count.saturating_sub(
                                u32::try_from(identities.len()).unwrap_or(u32::MAX),
                            );
                            viable_layouts.insert(ActorArrayCandidate {
                                field_offset: offset,
                                data_member_offset,
                                data_recipe,
                                count_member_offset,
                                capacity_member_offset,
                                element_recipe,
                                count,
                                actor_addresses: actors,
                                non_null_count,
                                null_count,
                                duplicate_count,
                            });
                        }
                    }
                    if read_failure.is_some() {
                        break;
                    }
                }
                if read_failure.is_some() {
                    break;
                }
            }
            if read_failure.is_some() {
                break;
            }
        }
    }

    let viable = viable_layouts.len().try_into().unwrap_or(u32::MAX);
    if read_failure.is_some() {
        for candidate in &mut debug_candidates {
            if candidate.rejection_predicates.is_empty() {
                candidate.rejection_predicates.push(
                    "a later bounded read failure prevented complete candidate selection".into(),
                );
            }
        }
    } else if viable_layouts.len() > 1 {
        for candidate in &mut debug_candidates {
            if candidate.rejection_predicates.is_empty() {
                candidate
                    .rejection_predicates
                    .push("another complete Actor Array candidate also survived".into());
            }
        }
    } else if viable_layouts.len() == 1 {
        for candidate in &mut debug_candidates {
            if candidate.rejection_predicates.is_empty() {
                candidate.accepted = true;
            }
        }
    }
    let (outcome, accepted, validations) = if !window_supported {
        (
            DiscoveryOutcome::Unsupported {
                diagnostic: "actor-array field window must be nonempty with power-of-two alignment of at least eight bytes, and its array-layout span must be an eight-byte-aligned value from 16 through 64".into(),
            },
            0,
            Vec::new(),
        )
    } else if probe.actor_class_addresses.is_empty() {
        (
            DiscoveryOutcome::Unsupported {
                diagnostic: "actor-array discovery requires at least one exact captured Actor class identity".into(),
            },
            0,
            Vec::new(),
        )
    } else if let Some(diagnostic) = read_failure {
        (DiscoveryOutcome::ReadFailed { diagnostic }, 0, Vec::new())
    } else if viable_layouts.is_empty() && readable_headers == 0 && unreadable_headers > 0 {
        (
            DiscoveryOutcome::ReadFailed {
                diagnostic: format!(
                    "no actor-array header candidate was readable across {unreadable_headers} bounded header reads"
                ),
            },
            0,
            Vec::new(),
        )
    } else if viable_layouts.is_empty() {
        (
            DiscoveryOutcome::Missing {
                diagnostic: format!(
                    "no bounded ULevel field formed a readable TArray of exact captured Actor instances across {examined} candidates"
                ),
            },
            0,
            Vec::new(),
        )
    } else if viable_layouts.len() > 1 {
        (
            DiscoveryOutcome::Ambiguous {
                diagnostic: format!(
                    "{} bounded ULevel field/layout/pointer-recipe candidates formed readable TArrays of exact captured Actor instances: {}",
                    viable_layouts.len(),
                    viable_layouts
                        .iter()
                        .map(|candidate| format!(
                            "field=0x{:X}/data=0x{:X}({:?})/count=0x{:X}/capacity=0x{:X}/elements={:?}",
                            candidate.field_offset,
                            candidate.data_member_offset,
                            candidate.data_recipe,
                            candidate.count_member_offset,
                            candidate.capacity_member_offset,
                            candidate.element_recipe,
                        ))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            },
            0,
            Vec::new(),
        )
    } else {
        let candidate = viable_layouts
            .first()
            .expect("one viable Actor-array candidate")
            .clone();
        (
            DiscoveryOutcome::Unique {
                value: RuntimeDiscoveryValue::ActorArrayPath {
                    level_to_container_offset: 0,
                    array_field_offset: candidate.field_offset,
                    data_member_offset: candidate.data_member_offset,
                    count_member_offset: candidate.count_member_offset,
                    capacity_member_offset: candidate.capacity_member_offset,
                },
            },
            1,
            vec![
                ValidationEvidence {
                    predicate: ValidationPredicate::CanonicalPointer,
                    sample_count: 1,
                    passed_count: 1,
                    detail: format!(
                        "selected TArray data storage at relative member 0x{:X} decoded through one current-invocation recipe to a canonical user pointer",
                        candidate.data_member_offset
                    ),
                },
                ValidationEvidence {
                    predicate: ValidationPredicate::BoundedCount,
                    sample_count: 1,
                    passed_count: 1,
                    detail: format!(
                        "selected TArray count {} at relative member 0x{:X} is positive, does not exceed capacity at relative member 0x{:X}, and is within the runtime bound",
                        candidate.count,
                        candidate.count_member_offset,
                        candidate.capacity_member_offset
                    ),
                },
                ValidationEvidence {
                    predicate: ValidationPredicate::ExactClassMembership,
                    sample_count: candidate.non_null_count,
                    passed_count: candidate.non_null_count,
                    detail: format!(
                        "every non-null selected TArray element decodes through one current-invocation recipe to a retained exact Actor class identity; {} bounded tombstones and {} duplicate non-null entries remain explicit container accounting",
                        candidate.null_count, candidate.duplicate_count,
                    ),
                },
            ],
        )
    };

    let actor_addresses = viable_layouts
        .first()
        .filter(|_| accepted == 1)
        .map(|candidate| {
            candidate
                .actor_addresses
                .iter()
                .copied()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect()
        })
        .unwrap_or_default();
    let path = viable_layouts
        .first()
        .filter(|_| accepted == 1)
        .map(|candidate| RuntimePathRecipe {
            edges: vec![RuntimePathEdge {
                source: RuntimePathRole::NativeActorContainer,
                destination: RuntimePathRole::ActorArray,
                location: RuntimePathLocation::MemberOffset(candidate.field_offset),
                pointer_recipe: candidate.data_recipe,
                transition: RuntimeTransitionKind::Array,
            }],
            array: Some(RuntimeArrayGeometry {
                owner: RuntimeArrayOwner::NativeContainer,
                field_offset: candidate.field_offset,
                data_member_offset: candidate.data_member_offset,
                count_member_offset: candidate.count_member_offset,
                capacity_member_offset: candidate.capacity_member_offset,
                data_recipe: candidate.data_recipe,
                element_recipe: candidate.element_recipe,
            }),
        });
    (
        RuntimeDiscoveryRecord {
            id: RuntimeOffsetId::ActorsArray,
            outcome,
            build: probe.build,
            capture_id: probe.capture_id,
            runtime_refresh_id: None,
            accounting: CandidateAccounting {
                examined,
                viable,
                accepted,
            },
            anchors: vec![
                SemanticAnchor::ExactClassName {
                    full_name: "/Script/Engine.Actor".into(),
                },
                SemanticAnchor::RuntimeValueInvariant {
                    description: "bounded native-container TArray permits explicitly bounded tombstones and duplicates while every non-null element resolves through the retained GObjects Walk to an exact Actor-class identity".into(),
                },
            ],
            validations,
            dependencies: Vec::new(),
            path,
        },
        actor_addresses,
        debug_candidates,
    )
}

fn align_up(value: u32, alignment: u32) -> u32 {
    value
        .checked_add(alignment - 1)
        .map(|value| value & !(alignment - 1))
        .unwrap_or(u32::MAX)
}

fn array_layout_candidates(span: u32) -> Vec<(u32, u32, u32)> {
    let mut candidates = Vec::new();
    for data in (0..=span - 8).step_by(8) {
        for count in (0..=span - 4).step_by(4) {
            for capacity in ((count + 4)..=span - 4).step_by(4) {
                let data_end = data + 8;
                let count_end = count + 4;
                let capacity_end = capacity + 4;
                let overlaps = data < count_end && count < data_end
                    || data < capacity_end && capacity < data_end;
                if overlaps || data.min(count).min(capacity) != 0 {
                    continue;
                }
                candidates.push((data, count, capacity));
            }
        }
    }
    candidates
}

fn is_canonical_user_address(address: u64) -> bool {
    (MIN_CANONICAL_USER_ADDRESS..=MAX_CANONICAL_USER_ADDRESS).contains(&address)
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("bounded u32"))
}

fn read_u64(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(bytes[offset..offset + 8].try_into().expect("bounded u64"))
}

fn read_float3(bytes: &[u8], offset: usize) -> [f32; 3] {
    [
        f32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("bounded float")),
        f32::from_le_bytes(
            bytes[offset + 4..offset + 8]
                .try_into()
                .expect("bounded float"),
        ),
        f32::from_le_bytes(
            bytes[offset + 8..offset + 12]
                .try_into()
                .expect("bounded float"),
        ),
    ]
}

fn read_float4(bytes: &[u8], offset: usize) -> [f32; 4] {
    [
        f32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("bounded float")),
        f32::from_le_bytes(
            bytes[offset + 4..offset + 8]
                .try_into()
                .expect("bounded float"),
        ),
        f32::from_le_bytes(
            bytes[offset + 8..offset + 12]
                .try_into()
                .expect("bounded float"),
        ),
        f32::from_le_bytes(
            bytes[offset + 12..offset + 16]
                .try_into()
                .expect("bounded float"),
        ),
    ]
}

fn vectors_agree(left: [f32; 3], right: [f32; 3]) -> bool {
    left.into_iter()
        .zip(right)
        .all(|(left, right)| left.to_bits() == right.to_bits())
}

fn nondegenerate_quaternion(rotation: [f32; 4]) -> bool {
    rotation.into_iter().map(|value| value * value).sum::<f32>() > f32::EPSILON
}

fn nondegenerate_scale(scale: [f32; 3]) -> bool {
    scale.into_iter().any(|value| value.abs() > f32::EPSILON)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ModuleIdentity;
    use crate::memory::FakeMemory;
    use crate::objects::ObjectInfo;
    use crate::sdk_snapshot::{
        NormalizedType, SDK_INDEX_SCHEMA_VERSION, SdkAggregate, SdkPackage, SdkProperty,
        SdkProvenance,
    };
    use std::collections::BTreeMap;

    struct IdentityDecrypt;

    impl PointerDecrypt for IdentityDecrypt {
        fn decrypt_ptr(&self, value: u64) -> u64 {
            value
        }
    }

    const TEST_POINTER_MASK: u64 = 0xA5A5_A5A5_A5A5_A5A5;

    struct TestPointerDecrypt;

    impl PointerDecrypt for TestPointerDecrypt {
        fn decrypt_ptr(&self, value: u64) -> u64 {
            value ^ TEST_POINTER_MASK
        }
    }

    fn encrypt_test_pointer(value: u64) -> u64 {
        value ^ TEST_POINTER_MASK
    }

    fn object(addr: u64, class_ptr: u64, name: &str) -> ObjectInfo {
        ObjectInfo {
            addr,
            index: (addr >> 4) as i32,
            class_ptr,
            name: name.into(),
            outer_ptr: 0,
            field_next: 0,
        }
    }

    fn provenance() -> (BuildIdentity, CaptureId) {
        (
            BuildIdentity {
                game_version: "fixture".into(),
                module: ModuleIdentity {
                    timestamp: 1,
                    image_size: 0x1000,
                },
            },
            CaptureId::new("capture-actor-array").unwrap(),
        )
    }

    fn actor_fixture(field_offset: u32) -> (FakeMemory, ObjectSnapshot, BTreeSet<u64>, u64) {
        actor_fixture_with_layout(field_offset, 0, 8, 12, 0x1_5000, 0x1_3000, 0x1_4000)
    }

    #[allow(clippy::too_many_arguments)]
    fn actor_fixture_with_layout(
        field_offset: u32,
        data_member_offset: u32,
        count_member_offset: u32,
        capacity_member_offset: u32,
        array_data: u64,
        actor_a: u64,
        actor_b: u64,
    ) -> (FakeMemory, ObjectSnapshot, BTreeSet<u64>, u64) {
        let actor_class = 0x1_1000;
        let level = 0x1_2000;
        let objects = ObjectSnapshot::from_objects(vec![
            object(actor_class, 0, "Actor"),
            object(actor_a, actor_class, "ActorA"),
            object(actor_b, actor_class, "ActorB"),
        ]);
        let actor_classes = BTreeSet::from([actor_class]);
        let mut memory = FakeMemory::new();
        memory.write(level + 0x20, &[0; 0x70]);
        let header = level + u64::from(field_offset);
        memory.write_u64(header + u64::from(data_member_offset), array_data);
        memory.write_u32(header + u64::from(count_member_offset), 2);
        memory.write_u32(header + u64::from(capacity_member_offset), 2);
        memory.write_u64(array_data, actor_a);
        memory.write_u64(array_data + 8, actor_b);
        (memory, objects, actor_classes, level)
    }

    fn aggregate(
        name: &str,
        cpp_name: &str,
        super_cpp_name: Option<&str>,
        super_size: u32,
        size: u32,
        properties: Vec<SdkProperty>,
    ) -> SdkAggregate {
        SdkAggregate {
            kind: AggregateKind::Class,
            metaclass: "Class".into(),
            package: "Engine".into(),
            name: name.into(),
            cpp_name: cpp_name.into(),
            super_cpp_name: super_cpp_name.map(str::to_owned),
            super_size,
            size,
            alignment: 8,
            properties,
            functions: Vec::new(),
        }
    }

    fn property(name: &str, offset: u32) -> SdkProperty {
        SdkProperty {
            name: name.into(),
            property_class: "ObjectProperty".into(),
            cpp_type: "class ULevel*".into(),
            offset,
            element_size: 8,
            array_dim: 1,
            size: 8,
            flags: 0,
            bool_mask: None,
            normalized_type: NormalizedType::default(),
        }
    }

    fn typed_property(
        name: &str,
        cpp_type: &str,
        offset: u32,
        size: u32,
        boundary: BoundaryKind,
        target: Option<AggregateIdentity>,
    ) -> SdkProperty {
        SdkProperty {
            name: name.into(),
            property_class: "FixtureProperty".into(),
            cpp_type: cpp_type.into(),
            offset,
            element_size: size,
            array_dim: 1,
            size,
            flags: 0,
            bool_mask: None,
            normalized_type: NormalizedType { boundary, target },
        }
    }

    fn projectile_snapshot(time_till_explosion: u32) -> SdkSnapshot {
        let (build, capture_id) = provenance();
        SdkSnapshot {
            provenance: SdkProvenance { build, capture_id },
            packages: BTreeMap::from([(
                "TslGame".into(),
                SdkPackage {
                    classes: vec![aggregate(
                        "TslProjectile",
                        "ATslProjectile",
                        None,
                        0,
                        0x900,
                        vec![property("TimeTillExplosion", time_till_explosion)],
                    )],
                    ..SdkPackage::default()
                },
            )]),
            ..SdkSnapshot::default()
        }
    }

    fn projectile_module(text: Vec<u8>) -> crate::bootstrap::CapturedModule {
        crate::bootstrap::CapturedModule {
            identity: ModuleIdentity {
                timestamp: 0x6A8C_1594,
                image_size: 0x1A00_0000,
            },
            sections: vec![crate::bootstrap::ExecutableSection {
                name: ".text".into(),
                rva: 0x1000,
                bytes: text,
            }],
            writable_sections: Vec::new(),
        }
    }

    /// `cmp byte [rdi+expl],0 ; jne ; cmp byte [rdi+other],0 ; jne ; movss xmm2,[rdi+ttx]`
    fn projectile_cluster(explode_state: u32, other: u32, time_till_explosion: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&[0x80, 0xBF]);
        bytes.extend_from_slice(&explode_state.to_le_bytes());
        bytes.push(0x00);
        bytes.extend_from_slice(&[0x0F, 0x85, 0x00, 0x00, 0x00, 0x00]);
        bytes.extend_from_slice(&[0x80, 0xBF]);
        bytes.extend_from_slice(&other.to_le_bytes());
        bytes.push(0x00);
        bytes.extend_from_slice(&[0x0F, 0x85, 0x00, 0x00, 0x00, 0x00]);
        bytes.extend_from_slice(&[0xF3, 0x0F, 0x10, 0x97]);
        bytes.extend_from_slice(&time_till_explosion.to_le_bytes());
        bytes
    }

    #[test]
    fn projectile_explode_state_is_code_anchored_by_reflected_time_till_explosion() {
        let snapshot = projectile_snapshot(0x834);
        let module = projectile_module(projectile_cluster(0x638, 0x86E, 0x834));
        let record = discover_projectile_explode_state(&module, &snapshot);
        assert_eq!(record.id, RuntimeOffsetId::ProjectileExplodeState);
        assert_eq!(
            record.outcome.value(),
            Some(&RuntimeDiscoveryValue::MemberOffset { offset: 0x638 })
        );
        assert_eq!(record.accounting.accepted, 1);
        // A unique runtime record must carry a detached path recipe; for a
        // code-anchored class-relative field it is a single inline member edge
        // from the Actor base to the ExplodeState field at the discovered offset.
        let path = record
            .path
            .as_ref()
            .expect("unique record carries a detached path recipe");
        assert_eq!(path.edges.len(), 1);
        assert_eq!(path.edges[0].source, RuntimePathRole::Actor);
        assert_eq!(
            path.edges[0].destination,
            RuntimePathRole::ProjectileExplodeState
        );
        assert_eq!(
            path.edges[0].location,
            RuntimePathLocation::MemberOffset(0x638)
        );
        assert_eq!(path.edges[0].transition, RuntimeTransitionKind::Inline);
        assert!(path.array.is_none());
    }

    #[test]
    fn projectile_explode_state_evidence_is_all_pass_across_multiple_clusters() {
        // Several reflected-anchored `movss [proj + TimeTillExplosion]` sites that
        // all resolve to the same single ExplodeState displacement must still yield
        // all-pass validation evidence (passed_count == sample_count > 0). A live
        // capture found five such sites; an earlier bookkeeping bug stamped the
        // validations as `examined`/1 (e.g. 1/5), which the closed evidence schema
        // rejects as "incomplete or failing validation evidence".
        let snapshot = projectile_snapshot(0x834);
        let mut text = projectile_cluster(0x638, 0x86E, 0x834);
        text.extend_from_slice(&[0x90; 8]);
        text.extend(projectile_cluster(0x638, 0x86E, 0x834));
        let module = projectile_module(text);
        let record = discover_projectile_explode_state(&module, &snapshot);
        assert_eq!(
            record.outcome.value(),
            Some(&RuntimeDiscoveryValue::MemberOffset { offset: 0x638 })
        );
        assert!(
            record.accounting.examined >= 2,
            "fixture must exercise more than one examined cluster"
        );
        assert_eq!(record.accounting.accepted, 1);
        assert!(!record.validations.is_empty());
        for validation in &record.validations {
            assert!(
                validation.sample_count > 0,
                "validation {:?} must sample at least one candidate",
                validation.predicate
            );
            assert_eq!(
                validation.passed_count, validation.sample_count,
                "validation {:?} must be all-pass",
                validation.predicate
            );
            assert!(
                !validation.detail.trim().is_empty(),
                "validation {:?} must carry a non-empty detail",
                validation.predicate
            );
        }
    }

    #[test]
    fn projectile_explode_state_is_missing_without_a_reflected_sibling() {
        // A snapshot whose projectile lacks the reflected TimeTillExplosion offers
        // no exact owner anchor, so the native offset is a typed omission.
        let (build, capture_id) = provenance();
        let snapshot = SdkSnapshot {
            packages: BTreeMap::from([(
                "TslGame".into(),
                SdkPackage {
                    classes: vec![aggregate(
                        "TslProjectile",
                        "ATslProjectile",
                        None,
                        0,
                        0x900,
                        Vec::new(),
                    )],
                    ..SdkPackage::default()
                },
            )]),
            provenance: SdkProvenance { build, capture_id },
            ..SdkSnapshot::default()
        };
        let module = projectile_module(projectile_cluster(0x638, 0x86E, 0x834));
        let record = discover_projectile_explode_state(&module, &snapshot);
        assert!(record.outcome.value().is_none());
    }

    #[test]
    fn projectile_explode_state_rejects_a_missing_code_cluster() {
        let snapshot = projectile_snapshot(0x834);
        // Only the reflected movss, no preceding byte guard: nothing to anchor.
        let mut text = vec![0xF3, 0x0F, 0x10, 0x97];
        text.extend_from_slice(&0x834u32.to_le_bytes());
        let module = projectile_module(text);
        let record = discover_projectile_explode_state(&module, &snapshot);
        assert!(record.outcome.value().is_none());
    }

    fn item_snapshot() -> SdkSnapshot {
        let (build, capture_id) = provenance();
        SdkSnapshot {
            provenance: SdkProvenance { build, capture_id },
            ..SdkSnapshot::default()
        }
    }

    /// Emit one UItem override-float getter/setter prelude: the 18-byte
    /// `mov rax,[rcx+disp]; test rax,rax; jz +0xC; cmp byte [rax+0x1F],1; jnz +6`
    /// pattern. Bytes 3-6 carry the wildcarded ItemDefinition displacement.
    fn item_definition_cluster(definition_offset: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&[0x48, 0x8B, 0x81]);
        bytes.extend_from_slice(&definition_offset.to_le_bytes());
        bytes.extend_from_slice(&[
            0x48, 0x85, 0xC0, // test rax, rax
            0x74, 0x0C, // jz +0x0C
            0x80, 0x78, 0x1F, 0x01, // cmp byte [rax+0x1F], 1
            0x75, 0x06, // jnz +0x06
        ]);
        bytes
    }

    #[test]
    fn item_definition_is_code_anchored_by_the_uitem_override_float_cluster() {
        let snapshot = item_snapshot();
        let module = projectile_module(item_definition_cluster(0xB0));
        let record = discover_item_definition(&module, &snapshot);
        assert_eq!(record.id, RuntimeOffsetId::ItemDefinition);
        assert_eq!(
            record.outcome.value(),
            Some(&RuntimeDiscoveryValue::MemberOffset { offset: 0xB0 })
        );
        assert_eq!(record.accounting.examined, 1);
        assert_eq!(record.accounting.viable, 1);
        assert_eq!(record.accounting.accepted, 1);
        let path = record
            .path
            .as_ref()
            .expect("unique record carries a detached path recipe");
        assert_eq!(path.edges.len(), 1);
        assert_eq!(path.edges[0].source, RuntimePathRole::Actor);
        assert_eq!(path.edges[0].destination, RuntimePathRole::ItemDefinition);
        assert_eq!(
            path.edges[0].location,
            RuntimePathLocation::MemberOffset(0xB0)
        );
        assert_eq!(path.edges[0].transition, RuntimeTransitionKind::Pointer);
        assert!(path.array.is_none());
        assert!(!record.validations.is_empty());
        for validation in &record.validations {
            assert!(validation.sample_count > 0);
            assert_eq!(validation.passed_count, validation.sample_count);
            assert!(!validation.detail.trim().is_empty());
        }
    }

    #[test]
    fn item_definition_accepts_multiple_matching_getter_pairs_that_agree_on_offset() {
        // Eight sibling UItem getters share the same displacement on 2608.1.2.7.
        // The detector must accept the cluster as long as every match agrees.
        let snapshot = item_snapshot();
        let mut text = Vec::new();
        for _ in 0..3 {
            text.extend(item_definition_cluster(0xB0));
            text.extend_from_slice(&[0x90; 8]);
        }
        let module = projectile_module(text);
        let record = discover_item_definition(&module, &snapshot);
        assert_eq!(
            record.outcome.value(),
            Some(&RuntimeDiscoveryValue::MemberOffset { offset: 0xB0 })
        );
        assert_eq!(record.accounting.examined, 3);
        assert_eq!(record.accounting.accepted, 1);
    }

    #[test]
    fn item_definition_is_missing_without_a_matching_code_cluster() {
        let snapshot = item_snapshot();
        // Only the opcode prefix, no null-guard tail — the detector must
        // reject as a typed omission and never publish an offset.
        let text = vec![0x48, 0x8B, 0x81, 0xB0, 0x00, 0x00, 0x00, 0x90, 0x90];
        let module = projectile_module(text);
        let record = discover_item_definition(&module, &snapshot);
        assert!(record.outcome.value().is_none());
        assert_eq!(record.accounting.accepted, 0);
    }

    #[test]
    fn item_definition_is_ambiguous_when_two_distinct_displacements_survive() {
        // Two sibling clusters with different disp32 values means the code
        // grammar no longer names a single field. Fail closed — never guess.
        let snapshot = item_snapshot();
        let mut text = item_definition_cluster(0xB0);
        text.extend_from_slice(&[0x90; 8]);
        text.extend(item_definition_cluster(0xA8));
        let module = projectile_module(text);
        let record = discover_item_definition(&module, &snapshot);
        assert!(record.outcome.value().is_none());
        assert_eq!(record.accounting.examined, 2);
        assert_eq!(record.accounting.viable, 2);
        assert_eq!(record.accounting.accepted, 0);
    }

    #[test]
    fn ownership_members_are_nominated_by_exact_typed_sdk_declarations() {
        let identity = |owner: &str| AggregateIdentity {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: owner.into(),
        };
        let (build, capture_id) = provenance();
        let mut snapshot = SdkSnapshot {
            schema_version: SDK_INDEX_SCHEMA_VERSION,
            authority_model: crate::sdk_snapshot::SdkAuthorityModel::CurrentInvocationSemantic,
            provenance: SdkProvenance { build, capture_id },
            runtime_refresh_id: None,
            declaration_relationships: Vec::new(),
            enum_references: Vec::new(),
            registry_walks: SdkSnapshot::default().registry_walks,
            packages: BTreeMap::from([(
                "Engine".into(),
                SdkPackage {
                    classes: vec![
                        aggregate(
                            "World",
                            "UWorld",
                            None,
                            0,
                            0x100,
                            vec![
                                typed_property(
                                    "OwningGameInstance",
                                    "UGameInstance*",
                                    0x20,
                                    8,
                                    BoundaryKind::UObjectReference,
                                    Some(identity("GameInstance")),
                                ),
                                typed_property(
                                    "GameInstance",
                                    "UGameInstance*",
                                    0x20,
                                    8,
                                    BoundaryKind::UObjectReference,
                                    Some(identity("GameInstance")),
                                ),
                            ],
                        ),
                        aggregate(
                            "GameInstance",
                            "UGameInstance",
                            None,
                            0,
                            0x100,
                            vec![typed_property(
                                "LocalPlayers",
                                "TArray<ULocalPlayer*>",
                                0x30,
                                16,
                                BoundaryKind::Array,
                                Some(identity("LocalPlayer")),
                            )],
                        ),
                        aggregate(
                            "LocalPlayer",
                            "ULocalPlayer",
                            None,
                            0,
                            0x100,
                            vec![typed_property(
                                "PlayerController",
                                "APlayerController*",
                                0x40,
                                8,
                                BoundaryKind::UObjectReference,
                                Some(identity("PlayerController")),
                            )],
                        ),
                        aggregate(
                            "PlayerController",
                            "APlayerController",
                            None,
                            0,
                            0x100,
                            Vec::new(),
                        ),
                    ],
                    ..SdkPackage::default()
                },
            )]),
            bootstrap_discoveries: Vec::new(),
            runtime_discoveries: Vec::new(),
            runtime_request: crate::runtime_selection::RuntimeDiscoveryRequest::empty(),
            runtime_target_outcomes: Vec::new(),
        };

        let (window, aliases) = nominate_exact_ownership_member(
            &snapshot,
            "World",
            &["OwningGameInstance", "GameInstance"],
            BoundaryKind::UObjectReference,
            "GameInstance",
            8,
        )
        .unwrap();
        assert_eq!(window.start, 0x20);
        assert_eq!(window.end_exclusive, 0x28);
        assert_eq!(aliases.len(), 2);

        snapshot
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes
            .iter_mut()
            .find(|aggregate| aggregate.name == "World")
            .unwrap()
            .properties[1]
            .offset = 0x28;
        assert!(
            nominate_exact_ownership_member(
                &snapshot,
                "World",
                &["OwningGameInstance", "GameInstance"],
                BoundaryKind::UObjectReference,
                "GameInstance",
                8,
            )
            .unwrap_err()
            .contains("distinct exact declaration candidates")
        );
    }

    struct OwnershipFixture {
        memory: FakeMemory,
        objects: ObjectSnapshot,
        world_classes: BTreeSet<u64>,
        game_instance_classes: BTreeSet<u64>,
        local_player_classes: BTreeSet<u64>,
        player_controller_classes: BTreeSet<u64>,
        world: u64,
        game_instance: u64,
        local_players: [u64; 2],
        array_data: u64,
    }

    fn object_with_outer(addr: u64, class_ptr: u64, name: &str, outer_ptr: u64) -> ObjectInfo {
        ObjectInfo {
            outer_ptr,
            ..object(addr, class_ptr, name)
        }
    }

    struct TransformFixture {
        memory: FakeMemory,
        objects: ObjectSnapshot,
        actor_classes: BTreeSet<u64>,
        scene_component_classes: BTreeSet<u64>,
        samples: Vec<(u64, u64)>,
    }

    fn write_float3(memory: &mut FakeMemory, address: u64, value: [f32; 3]) {
        for (index, value) in value.into_iter().enumerate() {
            memory.write(address + (index * 4) as u64, &value.to_le_bytes());
        }
    }

    fn write_float4(memory: &mut FakeMemory, address: u64, value: [f32; 4]) {
        for (index, value) in value.into_iter().enumerate() {
            memory.write(address + (index * 4) as u64, &value.to_le_bytes());
        }
    }

    fn write_transform(
        memory: &mut FakeMemory,
        component: u64,
        transform_offset: u32,
        rotation_member_offset: u32,
        translation_member_offset: u32,
        scale_member_offset: u32,
        location: [f32; 3],
    ) {
        write_float4(
            memory,
            component + transform_offset as u64 + rotation_member_offset as u64,
            [0.0, 0.0, 0.0, 1.0],
        );
        write_float3(
            memory,
            component + transform_offset as u64 + translation_member_offset as u64,
            location,
        );
        write_float3(
            memory,
            component + transform_offset as u64 + scale_member_offset as u64,
            [1.0, 1.0, 1.0],
        );
    }

    fn transform_fixture(
        transform_offset: u32,
        translation_member_offset: u32,
        reflected_location_offset: u32,
    ) -> TransformFixture {
        let actor_class = 0x1_1000;
        let scene_component_class = 0x1_2000;
        let actors = [0x2_0000, 0x2_1000, 0x2_2000];
        let components = [0x3_0000, 0x3_1000, 0x3_2000];
        let locations = [
            [125.5, -4.25, 1.0],
            [-62.0, 18.75, 44.0],
            [7.5, 90.0, -13.25],
        ];
        let mut retained = vec![
            object(actor_class, 0, "Actor"),
            object(scene_component_class, 0, "SceneComponent"),
        ];
        for index in 0..actors.len() {
            retained.push(object(actors[index], actor_class, "FixtureActor"));
            retained.push(object_with_outer(
                components[index],
                scene_component_class,
                "FixtureRootComponent",
                actors[index],
            ));
        }
        let mut memory = FakeMemory::new();
        for index in 0..components.len() {
            memory.write(components[index], &[0; 0x180]);
            write_transform(
                &mut memory,
                components[index],
                transform_offset,
                0,
                translation_member_offset,
                32,
                locations[index],
            );
            write_float3(
                &mut memory,
                components[index] + reflected_location_offset as u64,
                locations[index],
            );
        }
        TransformFixture {
            memory,
            objects: ObjectSnapshot::from_objects(retained),
            actor_classes: BTreeSet::from([actor_class]),
            scene_component_classes: BTreeSet::from([scene_component_class]),
            samples: actors.into_iter().zip(components).collect(),
        }
    }

    fn discover_fixture_transform(fixture: &TransformFixture) -> ComponentTransformDiscovery {
        let (build, capture_id) = provenance();
        discover_component_transform(
            &fixture.memory,
            ComponentTransformProbe {
                samples: &fixture.samples,
                objects: &fixture.objects,
                actor_class_addresses: &fixture.actor_classes,
                scene_component_class_addresses: &fixture.scene_component_classes,
                component_window: CandidateWindow {
                    start: 0,
                    end_exclusive: 0x180,
                    alignment: 16,
                },
                reflected_location_offsets: &[0x140],
                transform_size: 48,
                transform_alignment: 16,
                transform_rotation_member_offset: 0,
                transform_translation_member_offset: 16,
                transform_scale_member_offset: 32,
                build,
                capture_id,
            },
        )
    }

    struct VelocityFixture {
        first: FakeMemory,
        second: FakeMemory,
        objects: ObjectSnapshot,
        actor_classes: BTreeSet<u64>,
        scene_component_classes: BTreeSet<u64>,
        samples: Vec<ActorComponentPair>,
    }

    fn velocity_fixture(velocity_offset: u32) -> VelocityFixture {
        let actor_class = 0x1_1000;
        let scene_component_class = 0x1_2000;
        let actors = [0x2_0000, 0x2_1000, 0x2_2000];
        let components = [0x3_0000, 0x3_1000, 0x3_2000];
        let first_locations = [[10.0, 20.0, 30.0], [-4.0, 8.0, 12.0], [5.0, 6.0, 7.0]];
        let second_locations = [[20.0, 20.0, 30.0], [-4.0, 28.0, 12.0], [5.0, 6.0, 7.0]];
        let velocities = [[10.0, 0.0, 0.0], [0.0, 20.0, 0.0], [0.0, 0.0, 0.0]];
        let mut retained = vec![
            object(actor_class, 0, "Actor"),
            object(scene_component_class, 0, "SceneComponent"),
        ];
        let mut first = FakeMemory::new();
        let mut second = FakeMemory::new();
        for index in 0..components.len() {
            retained.push(object(actors[index], actor_class, "FixtureActor"));
            retained.push(object_with_outer(
                components[index],
                scene_component_class,
                "FixtureRootComponent",
                actors[index],
            ));
            first.write(components[index], &[0; 0x180]);
            second.write(components[index], &[0; 0x180]);
            first.write_u64(actors[index] + 0x40, components[index]);
            second.write_u64(actors[index] + 0x40, components[index]);
            write_float3(&mut first, components[index] + 0x90, first_locations[index]);
            write_float3(
                &mut second,
                components[index] + 0x90,
                second_locations[index],
            );
            write_float3(
                &mut first,
                components[index] + velocity_offset as u64,
                velocities[index],
            );
            write_float3(
                &mut second,
                components[index] + velocity_offset as u64,
                velocities[index],
            );
        }
        VelocityFixture {
            first,
            second,
            objects: ObjectSnapshot::from_objects(retained),
            actor_classes: BTreeSet::from([actor_class]),
            scene_component_classes: BTreeSet::from([scene_component_class]),
            samples: actors
                .into_iter()
                .zip(components)
                .map(|(actor_address, component_address)| ActorComponentPair {
                    actor_address,
                    component_address,
                })
                .collect(),
        }
    }

    fn discover_fixture_velocity(
        fixture: &VelocityFixture,
        elapsed_nanos: u64,
    ) -> RuntimeDiscoveryRecord {
        let (build, capture_id) = provenance();
        discover_component_velocity(
            &fixture.first,
            &fixture.second,
            ComponentVelocityProbe {
                samples: &fixture.samples,
                objects: &fixture.objects,
                actor_class_addresses: &fixture.actor_classes,
                scene_component_class_addresses: &fixture.scene_component_classes,
                root_component_offset: 0x40,
                root_component_storage_size: 8,
                component_window: CandidateWindow {
                    start: 0,
                    end_exclusive: 0x180,
                    alignment: 4,
                },
                transform_offset: 0x80,
                translation_member_offset: 0x10,
                elapsed_nanos,
                build,
                capture_id,
            },
        )
    }

    fn ownership_fixture(
        game_instance_offset: u32,
        local_players_offset: u32,
        player_controller_offset: u32,
    ) -> OwnershipFixture {
        let engine_package = object(0x1_0000, 0, "/Script/Engine");
        let world_class = 0x1_1000;
        let game_instance_class = 0x1_2000;
        let local_player_class = 0x1_3000;
        let player_controller_class = 0x1_4000;
        let world = 0x2_0000;
        let game_instance = 0x2_1000;
        let local_players = [0x2_2000, 0x2_3000];
        let controllers = [0x2_4000, 0x2_5000];
        let array_data = 0x3_0000;
        let objects = ObjectSnapshot::from_objects(vec![
            engine_package.clone(),
            object_with_outer(world_class, 0, "World", engine_package.addr),
            object_with_outer(game_instance_class, 0, "GameInstance", engine_package.addr),
            object_with_outer(local_player_class, 0, "LocalPlayer", engine_package.addr),
            object_with_outer(
                player_controller_class,
                0,
                "PlayerController",
                engine_package.addr,
            ),
            object(world, world_class, "FixtureWorld"),
            object_with_outer(
                game_instance,
                game_instance_class,
                "FixtureGameInstance",
                world,
            ),
            object_with_outer(
                local_players[0],
                local_player_class,
                "FixtureLocalPlayerA",
                game_instance,
            ),
            object_with_outer(
                local_players[1],
                local_player_class,
                "FixtureLocalPlayerB",
                game_instance,
            ),
            object_with_outer(
                controllers[0],
                player_controller_class,
                "FixtureControllerA",
                world,
            ),
            object_with_outer(
                controllers[1],
                player_controller_class,
                "FixtureControllerB",
                world,
            ),
        ]);
        let mut memory = FakeMemory::new();
        memory.write(world, &[0; 0x80]);
        memory.write(game_instance, &[0; 0x80]);
        for local_player in local_players {
            memory.write(local_player, &[0; 0x80]);
        }
        memory.write_u64(world + game_instance_offset as u64, game_instance);
        memory.write_u64(game_instance + local_players_offset as u64, array_data);
        memory.write_u32(game_instance + local_players_offset as u64 + 8, 2);
        memory.write_u32(game_instance + local_players_offset as u64 + 12, 2);
        memory.write_u64(array_data, local_players[0]);
        memory.write_u64(array_data + 8, local_players[1]);
        memory.write_u64(
            local_players[0] + player_controller_offset as u64,
            controllers[0],
        );
        memory.write_u64(
            local_players[1] + player_controller_offset as u64,
            controllers[1],
        );
        OwnershipFixture {
            memory,
            objects,
            world_classes: BTreeSet::from([world_class]),
            game_instance_classes: BTreeSet::from([game_instance_class]),
            local_player_classes: BTreeSet::from([local_player_class]),
            player_controller_classes: BTreeSet::from([player_controller_class]),
            world,
            game_instance,
            local_players,
            array_data,
        }
    }

    fn ownership_snapshot_without_reflected_members() -> SdkSnapshot {
        let (build, capture_id) = provenance();
        SdkSnapshot {
            schema_version: SDK_INDEX_SCHEMA_VERSION,
            authority_model: crate::sdk_snapshot::SdkAuthorityModel::CurrentInvocationSemantic,
            provenance: SdkProvenance { build, capture_id },
            runtime_refresh_id: None,
            declaration_relationships: Vec::new(),
            enum_references: Vec::new(),
            registry_walks: SdkSnapshot::default().registry_walks,
            packages: BTreeMap::from([(
                "Engine".into(),
                SdkPackage {
                    classes: vec![
                        aggregate("World", "UWorld", None, 0x20, 0x80, Vec::new()),
                        aggregate(
                            "GameInstance",
                            "UGameInstance",
                            None,
                            0x20,
                            0x80,
                            Vec::new(),
                        ),
                        aggregate("Player", "UPlayer", None, 0x20, 0x50, Vec::new()),
                        aggregate(
                            "LocalPlayer",
                            "ULocalPlayer",
                            Some("UPlayer"),
                            0x50,
                            0x80,
                            Vec::new(),
                        ),
                        aggregate(
                            "PlayerController",
                            "APlayerController",
                            None,
                            0x20,
                            0x80,
                            Vec::new(),
                        ),
                    ],
                    ..SdkPackage::default()
                },
            )]),
            bootstrap_discoveries: Vec::new(),
            runtime_discoveries: Vec::new(),
            runtime_request: crate::runtime_selection::RuntimeDiscoveryRequest::empty(),
            runtime_target_outcomes: Vec::new(),
        }
    }

    fn discover_fixture_ownership(fixture: &OwnershipFixture) -> WorldOwnershipDiscovery {
        let (build, capture_id) = provenance();
        discover_world_ownership(
            &fixture.memory,
            &IdentityDecrypt,
            WorldOwnershipProbe {
                world_address: fixture.world,
                objects: &fixture.objects,
                world_class_addresses: &fixture.world_classes,
                game_instance_class_addresses: &fixture.game_instance_classes,
                local_player_class_addresses: &fixture.local_player_classes,
                player_controller_class_addresses: &fixture.player_controller_classes,
                world_window: CandidateWindow {
                    start: 0,
                    end_exclusive: 0x80,
                    alignment: 8,
                },
                game_instance_window: CandidateWindow {
                    start: 0,
                    end_exclusive: 0x80,
                    alignment: 8,
                },
                local_player_window: CandidateWindow {
                    start: 0,
                    end_exclusive: 0x80,
                    alignment: 8,
                },
                array_layout_span: 32,
                build,
                capture_id,
            },
        )
    }

    #[test]
    fn actor_array_discovers_the_unique_bounded_tarray_of_captured_actor_instances() {
        let (memory, objects, actor_classes, level) = actor_fixture(0x38);
        let (build, capture_id) = provenance();

        let record = discover_actor_array(
            &memory,
            &IdentityDecrypt,
            ActorArrayProbe {
                level_address: level,
                objects: &objects,
                actor_class_addresses: &actor_classes,
                window: CandidateWindow {
                    start: 0x20,
                    end_exclusive: 0x60,
                    alignment: 8,
                },
                array_layout_span: 16,
                build,
                capture_id,
            },
        );

        assert_eq!(
            record.outcome,
            DiscoveryOutcome::Unique {
                value: RuntimeDiscoveryValue::ActorArrayPath {
                    level_to_container_offset: 0,
                    array_field_offset: 0x38,
                    data_member_offset: 0,
                    count_member_offset: 8,
                    capacity_member_offset: 12,
                }
            }
        );
        assert_eq!(record.accounting.viable, 1);
        assert_eq!(record.accounting.accepted, 1);
        assert!(record.accounting.examined > 0);
    }

    #[test]
    fn actor_array_keeps_bounded_tombstones_and_duplicates_visible_without_weakening_identity() {
        let (mut memory, objects, actor_classes, level) = actor_fixture(0x20);
        let array_data = 0x1_5000;
        memory.write_u32(level + 0x28, 4);
        memory.write_u32(level + 0x2c, 4);
        memory.write_u64(array_data, 0x1_3000);
        memory.write_u64(array_data + 8, 0);
        memory.write_u64(array_data + 16, 0x1_3000);
        memory.write_u64(array_data + 24, 0x1_4000);
        let (build, capture_id) = provenance();

        let (record, actors, debug_candidates) = discover_actor_array_candidate(
            &memory,
            &IdentityDecrypt,
            ActorArrayProbe {
                level_address: level,
                objects: &objects,
                actor_class_addresses: &actor_classes,
                window: CandidateWindow {
                    start: 0x20,
                    end_exclusive: 0x30,
                    alignment: 8,
                },
                array_layout_span: 16,
                build,
                capture_id,
            },
        );

        assert!(matches!(record.outcome, DiscoveryOutcome::Unique { .. }));
        assert_eq!(actors, vec![0x1_3000, 0x1_4000]);
        let detail = &record.validations[2].detail;
        assert!(detail.contains("1 bounded tombstones"));
        assert!(detail.contains("1 duplicate"));
        assert_eq!(
            debug_candidates.len(),
            usize::try_from(record.accounting.examined).expect("candidate count fits usize")
        );
        let accepted = debug_candidates
            .iter()
            .filter(|candidate| candidate.accepted)
            .collect::<Vec<_>>();
        assert_eq!(accepted.len(), 1);
        assert_eq!(accepted[0].steps.len(), 2);
        assert!(accepted[0].rejection_predicates.is_empty());
    }

    #[test]
    fn actor_array_discovers_encrypted_data_with_raw_actor_elements() {
        let (mut memory, objects, actor_classes, level) = actor_fixture(0x38);
        memory.write_u64(level + 0x38, encrypt_test_pointer(0x1_5000));
        let (build, capture_id) = provenance();

        let record = discover_actor_array(
            &memory,
            &TestPointerDecrypt,
            ActorArrayProbe {
                level_address: level,
                objects: &objects,
                actor_class_addresses: &actor_classes,
                window: CandidateWindow {
                    start: 0x20,
                    end_exclusive: 0x60,
                    alignment: 8,
                },
                array_layout_span: 16,
                build,
                capture_id,
            },
        );

        assert_eq!(
            record.outcome.value(),
            Some(&RuntimeDiscoveryValue::ActorArrayPath {
                level_to_container_offset: 0,
                array_field_offset: 0x38,
                data_member_offset: 0,
                count_member_offset: 8,
                capacity_member_offset: 12,
            })
        );
        assert_eq!(record.accounting.viable, 1);
        assert_eq!(record.accounting.accepted, 1);
    }

    #[test]
    fn actor_array_discovers_raw_data_with_encrypted_actor_elements() {
        let (mut memory, objects, actor_classes, level) = actor_fixture(0x38);
        memory.write_u64(0x1_5000, encrypt_test_pointer(0x1_3000));
        memory.write_u64(0x1_5008, encrypt_test_pointer(0x1_4000));
        let (build, capture_id) = provenance();

        let record = discover_actor_array(
            &memory,
            &TestPointerDecrypt,
            ActorArrayProbe {
                level_address: level,
                objects: &objects,
                actor_class_addresses: &actor_classes,
                window: CandidateWindow {
                    start: 0x20,
                    end_exclusive: 0x60,
                    alignment: 8,
                },
                array_layout_span: 16,
                build,
                capture_id,
            },
        );

        assert_eq!(
            record.outcome.value(),
            Some(&RuntimeDiscoveryValue::ActorArrayPath {
                level_to_container_offset: 0,
                array_field_offset: 0x38,
                data_member_offset: 0,
                count_member_offset: 8,
                capacity_member_offset: 12,
            })
        );
        assert_eq!(record.accounting.viable, 1);
        assert_eq!(record.accounting.accepted, 1);
    }

    #[test]
    fn actor_array_omits_a_value_when_no_candidate_has_actor_semantics() {
        let actor_class = 0x1_1000;
        let level = 0x1_2000;
        let objects = ObjectSnapshot::from_objects(vec![object(actor_class, 0, "Actor")]);
        let actor_classes = BTreeSet::from([actor_class]);
        let mut memory = FakeMemory::new();
        memory.write(level + 0x20, &[0; 0x40]);
        let (build, capture_id) = provenance();

        let record = discover_actor_array(
            &memory,
            &IdentityDecrypt,
            ActorArrayProbe {
                level_address: level,
                objects: &objects,
                actor_class_addresses: &actor_classes,
                window: CandidateWindow {
                    start: 0x20,
                    end_exclusive: 0x50,
                    alignment: 8,
                },
                array_layout_span: 16,
                build,
                capture_id,
            },
        );

        assert!(matches!(record.outcome, DiscoveryOutcome::Missing { .. }));
        assert_eq!(record.accounting.viable, 0);
        assert_eq!(record.accounting.accepted, 0);
    }

    #[test]
    fn actor_array_keeps_duplicate_semantic_arrays_ambiguous_even_when_they_share_storage() {
        let (mut memory, objects, actor_classes, level) = actor_fixture(0x38);
        memory.write_u64(level + 0x58, 0x1_5000);
        memory.write_u32(level + 0x60, 2);
        memory.write_u32(level + 0x64, 2);
        let (build, capture_id) = provenance();

        let record = discover_actor_array(
            &memory,
            &IdentityDecrypt,
            ActorArrayProbe {
                level_address: level,
                objects: &objects,
                actor_class_addresses: &actor_classes,
                window: CandidateWindow {
                    start: 0x20,
                    end_exclusive: 0x70,
                    alignment: 8,
                },
                array_layout_span: 16,
                build,
                capture_id,
            },
        );

        assert!(matches!(record.outcome, DiscoveryOutcome::Ambiguous { .. }));
        assert_eq!(record.accounting.viable, 2);
        assert_eq!(record.accounting.accepted, 0);
    }

    #[test]
    fn actor_array_reports_read_failed_instead_of_selecting_from_incomplete_memory() {
        let actor_class = 0x1_1000;
        let objects = ObjectSnapshot::from_objects(vec![object(actor_class, 0, "Actor")]);
        let actor_classes = BTreeSet::from([actor_class]);
        let (build, capture_id) = provenance();

        let record = discover_actor_array(
            &FakeMemory::new(),
            &IdentityDecrypt,
            ActorArrayProbe {
                level_address: 0x1_2000,
                objects: &objects,
                actor_class_addresses: &actor_classes,
                window: CandidateWindow {
                    start: 0x20,
                    end_exclusive: 0x30,
                    alignment: 8,
                },
                array_layout_span: 16,
                build,
                capture_id,
            },
        );

        assert!(matches!(
            record.outcome,
            DiscoveryOutcome::ReadFailed { .. }
        ));
        assert_eq!(record.accounting.accepted, 0);
    }

    #[test]
    fn actor_array_discovery_follows_member_relocation_without_an_oracle_input() {
        for expected_offset in [0x30, 0x68] {
            let (memory, objects, actor_classes, level) = actor_fixture(expected_offset);
            let (build, capture_id) = provenance();
            let record = discover_actor_array(
                &memory,
                &IdentityDecrypt,
                ActorArrayProbe {
                    level_address: level,
                    objects: &objects,
                    actor_class_addresses: &actor_classes,
                    window: CandidateWindow {
                        start: 0x20,
                        end_exclusive: 0x80,
                        alignment: 8,
                    },
                    array_layout_span: 16,
                    build,
                    capture_id,
                },
            );

            assert_eq!(
                record.outcome.value(),
                Some(&RuntimeDiscoveryValue::ActorArrayPath {
                    level_to_container_offset: 0,
                    array_field_offset: expected_offset,
                    data_member_offset: 0,
                    count_member_offset: 8,
                    capacity_member_offset: 12,
                })
            );
        }
    }

    #[test]
    fn actor_array_discovery_follows_independently_relocated_geometry_and_addresses() {
        for (
            field_offset,
            data_member_offset,
            count_member_offset,
            capacity_member_offset,
            array_data,
            actor_a,
            actor_b,
        ) in [
            (0x30, 0, 8, 12, 0x1_5000, 0x1_3000, 0x1_4000),
            (0x68, 8, 0, 4, 0x1_A000, 0x1_8000, 0x1_9000),
        ] {
            let (memory, objects, actor_classes, level) = actor_fixture_with_layout(
                field_offset,
                data_member_offset,
                count_member_offset,
                capacity_member_offset,
                array_data,
                actor_a,
                actor_b,
            );
            let (build, capture_id) = provenance();

            let discovery = discover_actor_array_candidate(
                &memory,
                &IdentityDecrypt,
                ActorArrayProbe {
                    level_address: level,
                    objects: &objects,
                    actor_class_addresses: &actor_classes,
                    window: CandidateWindow {
                        start: 0x20,
                        end_exclusive: 0x80,
                        alignment: 8,
                    },
                    array_layout_span: 16,
                    build,
                    capture_id,
                },
            );

            assert_eq!(
                discovery.0.outcome.value(),
                Some(&RuntimeDiscoveryValue::ActorArrayPath {
                    level_to_container_offset: 0,
                    array_field_offset: field_offset,
                    data_member_offset,
                    count_member_offset,
                    capacity_member_offset,
                })
            );
            assert_eq!(discovery.1, vec![actor_a, actor_b]);
        }
    }

    #[test]
    fn old_direct_level_actor_array_is_rejected_as_an_incompatible_path() {
        let package = object(0x1_0000, 0, "/Script/Engine");
        let world_class = ObjectInfo {
            outer_ptr: package.addr,
            ..object(0x1_1000, 0, "World")
        };
        let level_class = ObjectInfo {
            outer_ptr: package.addr,
            ..object(0x1_2000, 0, "Level")
        };
        let actor_class = ObjectInfo {
            outer_ptr: package.addr,
            ..object(0x1_3000, 0, "Actor")
        };
        let derived_actor_class = ObjectInfo {
            outer_ptr: package.addr,
            ..object(0x1_4000, 0, "FixtureActor")
        };
        let world_settings_class = ObjectInfo {
            outer_ptr: package.addr,
            ..object(0x1_5000, 0, "WorldSettings")
        };
        let world = object(0x2_0000, world_class.addr, "FixtureWorld");
        let level = object(0x2_1000, level_class.addr, "FixtureLevel");
        let actor_a = object(0x2_2000, derived_actor_class.addr, "ActorA");
        let actor_b = object(0x2_3000, derived_actor_class.addr, "ActorB");
        let objects = ObjectSnapshot::from_objects(vec![
            package,
            world_class,
            level_class,
            actor_class,
            derived_actor_class,
            world_settings_class,
            world.clone(),
            level.clone(),
            actor_a.clone(),
            actor_b.clone(),
        ]);
        let (build, capture_id) = provenance();
        let snapshot = SdkSnapshot {
            schema_version: SDK_INDEX_SCHEMA_VERSION,
            authority_model: crate::sdk_snapshot::SdkAuthorityModel::CurrentInvocationSemantic,
            provenance: SdkProvenance { build, capture_id },
            runtime_refresh_id: None,
            declaration_relationships: Vec::new(),
            enum_references: Vec::new(),
            registry_walks: SdkSnapshot::default().registry_walks,
            packages: BTreeMap::from([(
                "Engine".into(),
                SdkPackage {
                    classes: vec![
                        aggregate(
                            "World",
                            "UWorld",
                            None,
                            0x20,
                            0x80,
                            vec![property("CurrentLevel", 0x28)],
                        ),
                        aggregate("Level", "ULevel", None, 0x20, 0xA0, Vec::new()),
                        aggregate("Actor", "AActor", None, 0x20, 0x80, Vec::new()),
                        aggregate(
                            "WorldSettings",
                            "AWorldSettings",
                            Some("AActor"),
                            0x80,
                            0x90,
                            Vec::new(),
                        ),
                        aggregate(
                            "FixtureActor",
                            "AFixtureActor",
                            Some("AActor"),
                            0x80,
                            0x90,
                            Vec::new(),
                        ),
                    ],
                    structs: Vec::new(),
                    enums: Vec::new(),
                },
            )]),
            bootstrap_discoveries: Vec::new(),
            runtime_discoveries: Vec::new(),
            runtime_request: crate::runtime_selection::RuntimeDiscoveryRequest::empty(),
            runtime_target_outcomes: Vec::new(),
        };
        let mut memory = FakeMemory::new();
        memory.write_u64(world.addr + 0x28, level.addr);
        memory.write(level.addr + 0x20, &[0; 0x80]);
        memory.write_u64(level.addr + 0x48, 0x3_0000);
        memory.write_u32(level.addr + 0x50, 2);
        memory.write_u32(level.addr + 0x54, 3);
        memory.write_u64(0x3_0000, actor_a.addr);
        memory.write_u64(0x3_0008, actor_b.addr);

        let record = discover_actor_array_from_world(
            &memory,
            &IdentityDecrypt,
            &objects,
            &snapshot,
            world.addr,
        );

        assert!(matches!(
            record.record.outcome,
            DiscoveryOutcome::Missing { .. }
        ));
        assert!(record.actor_addresses.is_empty());
    }

    #[test]
    fn actor_container_path_uses_reflection_and_returns_the_selected_actor_cohort() {
        let package = object(0x1_0000, 0, "/Script/Engine");
        let asset_package = object(0x1_0100, 0, "/Game/FixtureActor");
        let class_object = |addr, name| ObjectInfo {
            outer_ptr: package.addr,
            ..object(addr, 0, name)
        };
        let world_class = class_object(0x1_1000, "World");
        let level_class = class_object(0x1_2000, "Level");
        let actor_class = class_object(0x1_3000, "Actor");
        let derived_actor_class = ObjectInfo {
            outer_ptr: asset_package.addr,
            ..object(0x1_4000, 0, "FixtureActor_C")
        };
        let cluster_class = class_object(0x1_5000, "ActorCluster");
        let world_settings_class = class_object(0x1_6000, "WorldSettings");
        let world = object(0x2_0000, world_class.addr, "FixtureWorld");
        let level = object(0x2_1000, level_class.addr, "FixtureLevel");
        let other_level = object(0x2_1100, level_class.addr, "OtherFixtureLevel");
        let cluster = ObjectInfo {
            outer_ptr: level.addr,
            ..object(0x2_1800, cluster_class.addr, "RuntimeActorCluster")
        };
        let actor_a = object_with_outer(
            0x2_2000,
            world_settings_class.addr,
            "WorldSettings",
            level.addr,
        );
        let actor_b = object_with_outer(0x2_3000, derived_actor_class.addr, "ActorB", level.addr);
        let objects = ObjectSnapshot::from_objects(vec![
            package,
            asset_package,
            world_class,
            level_class,
            actor_class,
            derived_actor_class,
            cluster_class,
            world_settings_class,
            world.clone(),
            level.clone(),
            other_level.clone(),
            cluster.clone(),
            actor_a.clone(),
            actor_b.clone(),
        ]);
        let identity = |owner: &str| AggregateIdentity {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: owner.into(),
        };
        let (build, capture_id) = provenance();
        let mut generated_actor = aggregate(
            "FixtureActor_C",
            "AFixtureActor_C",
            Some("AActor"),
            0x80,
            0x90,
            Vec::new(),
        );
        generated_actor.package = "/Game/FixtureActor".into();
        generated_actor.metaclass = "BlueprintGeneratedClass".into();
        let snapshot = SdkSnapshot {
            schema_version: SDK_INDEX_SCHEMA_VERSION,
            authority_model: crate::sdk_snapshot::SdkAuthorityModel::CurrentInvocationSemantic,
            provenance: SdkProvenance { build, capture_id },
            runtime_refresh_id: None,
            declaration_relationships: Vec::new(),
            enum_references: Vec::new(),
            registry_walks: SdkSnapshot::default().registry_walks,
            packages: BTreeMap::from([
                (
                    "Engine".into(),
                    SdkPackage {
                        classes: vec![
                            aggregate(
                                "World",
                                "UWorld",
                                None,
                                0x20,
                                0x80,
                                vec![
                                    property("CurrentLevel", 0x28),
                                    property("PersistentLevel", 0x28),
                                ],
                            ),
                            aggregate(
                                "Level",
                                "ULevel",
                                None,
                                0x20,
                                0x80,
                                vec![typed_property(
                                    "RuntimeBucket",
                                    "UActorCluster*",
                                    0x40,
                                    8,
                                    BoundaryKind::UObjectReference,
                                    Some(identity("ActorCluster")),
                                )],
                            ),
                            aggregate(
                                "ActorCluster",
                                "UActorCluster",
                                None,
                                0x20,
                                0x60,
                                vec![typed_property(
                                    "LiveEntries",
                                    "TArray<AActor*>",
                                    0x18,
                                    16,
                                    BoundaryKind::Array,
                                    Some(identity("Actor")),
                                )],
                            ),
                            aggregate("Actor", "AActor", None, 0x20, 0x80, Vec::new()),
                            aggregate(
                                "WorldSettings",
                                "AWorldSettings",
                                Some("AActor"),
                                0x80,
                                0x90,
                                Vec::new(),
                            ),
                        ],
                        structs: Vec::new(),
                        enums: Vec::new(),
                    },
                ),
                (
                    "/Game/FixtureActor".into(),
                    SdkPackage {
                        classes: vec![generated_actor],
                        structs: Vec::new(),
                        enums: Vec::new(),
                    },
                ),
            ]),
            bootstrap_discoveries: Vec::new(),
            runtime_discoveries: Vec::new(),
            runtime_request: crate::runtime_selection::RuntimeDiscoveryRequest::empty(),
            runtime_target_outcomes: Vec::new(),
        };
        let mut memory = FakeMemory::new();
        memory.write_u64(world.addr + 0x28, level.addr);
        memory.write(level.addr + 0x20, &[0; 0x60]);
        memory.write_u64(level.addr + 0x40, cluster.addr);
        memory.write(cluster.addr + 0x18, &[0; 16]);
        memory.write_u64(cluster.addr + 0x18, 0x3_0000);
        memory.write_u32(cluster.addr + 0x20, 2);
        memory.write_u32(cluster.addr + 0x24, 2);
        memory.write_u64(0x3_0000, actor_a.addr);
        memory.write_u64(0x3_0008, actor_b.addr);

        let discovery = discover_actor_array_from_world(
            &memory,
            &IdentityDecrypt,
            &objects,
            &snapshot,
            world.addr,
        );

        assert_eq!(
            discovery.record.outcome.value(),
            Some(&RuntimeDiscoveryValue::ActorArrayPath {
                level_to_container_offset: 0x40,
                array_field_offset: 0x18,
                data_member_offset: 0,
                count_member_offset: 8,
                capacity_member_offset: 12,
            })
        );
        assert_eq!(discovery.actor_addresses, vec![actor_a.addr, actor_b.addr]);
        assert_eq!(discovery.record.dependencies.len(), 5);
        let level_aliases = discovery
            .record
            .dependencies
            .iter()
            .filter_map(|dependency| match &dependency.discovery {
                DiscoveryReference::ExactDeclaration(selector) if selector.owner == "World" => {
                    Some(selector.property.as_str())
                }
                _ => None,
            })
            .collect::<BTreeSet<_>>();
        assert_eq!(
            level_aliases,
            BTreeSet::from(["CurrentLevel", "PersistentLevel"])
        );
        let accepted_debug = discovery
            .debug_candidates
            .iter()
            .filter(|candidate| candidate.accepted)
            .collect::<Vec<_>>();
        assert_eq!(accepted_debug.len(), 1);
        assert_eq!(
            accepted_debug[0]
                .steps
                .iter()
                .map(|step| step.label.as_str())
                .collect::<Vec<_>>(),
            [
                "UWorld::ActorLevel",
                "ActorLevel::ActorContainer",
                "Actor Container::Actor Array data",
                "Actor Array elements",
            ]
        );
        assert!(accepted_debug[0].steps.iter().all(|step| {
            !step.raw_values.is_empty()
                && !step.raw_decoded_values.is_empty()
                && !step.xe_decoded_values.is_empty()
                && step.selected_recipe.is_some()
                && !step.selected_values.is_empty()
        }));

        let mut ambiguous_snapshot = snapshot.clone();
        ambiguous_snapshot
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes
            .iter_mut()
            .find(|aggregate| aggregate.name == "World")
            .unwrap()
            .properties
            .iter_mut()
            .find(|property| property.name == "PersistentLevel")
            .unwrap()
            .offset = 0x30;
        memory.write_u64(world.addr + 0x30, other_level.addr);
        let ambiguous = discover_actor_array_from_world(
            &memory,
            &IdentityDecrypt,
            &objects,
            &ambiguous_snapshot,
            world.addr,
        );
        assert!(matches!(
            ambiguous.record.outcome,
            DiscoveryOutcome::Ambiguous { .. }
        ));
    }

    #[test]
    fn native_actor_container_path_does_not_require_gobjects_membership() {
        let package = object(0x1_0000, 0, "/Script/Engine");
        let class_object = |addr, name| ObjectInfo {
            outer_ptr: package.addr,
            ..object(addr, 0, name)
        };
        let world_class = class_object(0x1_1000, "World");
        let level_class = class_object(0x1_2000, "Level");
        let actor_class = class_object(0x1_3000, "Actor");
        let derived_actor_class = class_object(0x1_4000, "FixtureActor");
        let world_settings_class = class_object(0x1_5000, "WorldSettings");
        let world = object(0x2_0000, world_class.addr, "FixtureWorld");
        let level = object(0x2_1000, level_class.addr, "FixtureLevel");
        let actor_a = object_with_outer(
            0x2_2000,
            world_settings_class.addr,
            "WorldSettings",
            level.addr,
        );
        let actor_b = object_with_outer(0x2_3000, derived_actor_class.addr, "ActorB", level.addr);
        let objects = ObjectSnapshot::from_objects(vec![
            package,
            world_class,
            level_class,
            actor_class,
            derived_actor_class,
            world_settings_class,
            world.clone(),
            level.clone(),
            actor_a.clone(),
            actor_b.clone(),
        ]);
        let (build, capture_id) = provenance();
        let snapshot = SdkSnapshot {
            schema_version: SDK_INDEX_SCHEMA_VERSION,
            authority_model: crate::sdk_snapshot::SdkAuthorityModel::CurrentInvocationSemantic,
            provenance: SdkProvenance { build, capture_id },
            runtime_refresh_id: None,
            declaration_relationships: Vec::new(),
            enum_references: Vec::new(),
            registry_walks: SdkSnapshot::default().registry_walks,
            packages: BTreeMap::from([(
                "Engine".into(),
                SdkPackage {
                    classes: vec![
                        aggregate(
                            "World",
                            "UWorld",
                            None,
                            0x20,
                            0x80,
                            vec![property("CurrentLevel", 0x28)],
                        ),
                        aggregate(
                            "Level",
                            "ULevel",
                            None,
                            0x20,
                            0x80,
                            vec![typed_property(
                                "NativeActorContainer",
                                "void*",
                                0x40,
                                8,
                                BoundaryKind::Pointer,
                                None,
                            )],
                        ),
                        aggregate("Actor", "AActor", None, 0x20, 0x80, Vec::new()),
                        aggregate(
                            "WorldSettings",
                            "AWorldSettings",
                            Some("AActor"),
                            0x80,
                            0x90,
                            Vec::new(),
                        ),
                        aggregate(
                            "FixtureActor",
                            "AFixtureActor",
                            Some("AActor"),
                            0x80,
                            0x90,
                            Vec::new(),
                        ),
                    ],
                    structs: Vec::new(),
                    enums: Vec::new(),
                },
            )]),
            bootstrap_discoveries: Vec::new(),
            runtime_discoveries: Vec::new(),
            runtime_request: crate::runtime_selection::RuntimeDiscoveryRequest::empty(),
            runtime_target_outcomes: Vec::new(),
        };
        let native_container = 0x3_8000;
        assert!(objects.get(native_container).is_none());
        let mut memory = FakeMemory::new();
        memory.write_u64(world.addr + 0x28, level.addr);
        memory.write(level.addr + 0x20, &[0; 0x60]);
        memory.write_u64(level.addr + 0x40, native_container);
        memory.write(native_container, &[0; 16]);
        memory.write_u64(native_container, 0x4_0000);
        memory.write_u32(native_container + 8, 2);
        memory.write_u32(native_container + 0xc, 2);
        memory.write_u64(0x4_0000, actor_a.addr);
        memory.write_u64(0x4_0008, actor_b.addr);

        let discovery = discover_actor_array_from_world(
            &memory,
            &IdentityDecrypt,
            &objects,
            &snapshot,
            world.addr,
        );

        assert_eq!(
            discovery.record.outcome.value(),
            Some(&RuntimeDiscoveryValue::ActorArrayPath {
                level_to_container_offset: 0x40,
                array_field_offset: 0,
                data_member_offset: 0,
                count_member_offset: 8,
                capacity_member_offset: 12,
            })
        );
        assert_eq!(discovery.actor_addresses, vec![actor_a.addr, actor_b.addr]);
        let path = discovery.record.path.as_ref().unwrap();
        assert_eq!(path.edges.len(), 3);
        assert_eq!(
            path.edges[1].transition,
            RuntimeTransitionKind::NativeContainer
        );
        assert_eq!(
            path.array.as_ref().unwrap().owner,
            RuntimeArrayOwner::NativeContainer
        );
        assert_eq!(discovery.record.dependencies.len(), 3);
    }

    #[test]
    fn actor_gc_array_discovers_a_relocated_inline_native_tail_at_properties_size_boundary() {
        let package = object(0x1_0000, 0, "/Script/Engine");
        let class_object = |addr, name| ObjectInfo {
            outer_ptr: package.addr,
            ..object(addr, 0, name)
        };
        let world_class = class_object(0x1_1000, "World");
        let level_class = class_object(0x1_2000, "Level");
        let actor_class = class_object(0x1_3000, "Actor");
        let derived_actor_class = class_object(0x1_4000, "FixtureActor");
        let world_settings_class = class_object(0x1_5000, "WorldSettings");
        let world = object(0x2_0000, world_class.addr, "FixtureWorld");
        let level = object(0x2_1000, level_class.addr, "FixtureLevel");
        let world_settings = object_with_outer(
            0x2_2000,
            world_settings_class.addr,
            "WorldSettings",
            level.addr,
        );
        let actor = object_with_outer(0x2_3000, derived_actor_class.addr, "ActorB", level.addr);
        let gc_only_actor = object_with_outer(
            0x2_4000,
            derived_actor_class.addr,
            "ActorGcOnly",
            level.addr,
        );
        let objects = ObjectSnapshot::from_objects(vec![
            package,
            world_class,
            level_class,
            actor_class,
            derived_actor_class,
            world_settings_class,
            world.clone(),
            level.clone(),
            world_settings.clone(),
            actor.clone(),
            gc_only_actor.clone(),
        ]);
        let (build, capture_id) = provenance();
        let snapshot = SdkSnapshot {
            schema_version: SDK_INDEX_SCHEMA_VERSION,
            authority_model: crate::sdk_snapshot::SdkAuthorityModel::CurrentInvocationSemantic,
            provenance: SdkProvenance { build, capture_id },
            runtime_refresh_id: None,
            declaration_relationships: Vec::new(),
            enum_references: Vec::new(),
            registry_walks: SdkSnapshot::default().registry_walks,
            packages: BTreeMap::from([(
                "Engine".into(),
                SdkPackage {
                    classes: vec![
                        aggregate(
                            "World",
                            "UWorld",
                            None,
                            0x20,
                            0x80,
                            vec![property("CurrentLevel", 0x28)],
                        ),
                        aggregate("Level", "ULevel", None, 0x20, 0x2F0, Vec::new()),
                        aggregate("Actor", "AActor", None, 0x20, 0x80, Vec::new()),
                        aggregate(
                            "WorldSettings",
                            "AWorldSettings",
                            Some("AActor"),
                            0x80,
                            0x90,
                            Vec::new(),
                        ),
                        aggregate(
                            "FixtureActor",
                            "AFixtureActor",
                            Some("AActor"),
                            0x80,
                            0x90,
                            Vec::new(),
                        ),
                    ],
                    structs: Vec::new(),
                    enums: Vec::new(),
                },
            )]),
            bootstrap_discoveries: Vec::new(),
            runtime_discoveries: Vec::new(),
            runtime_request: crate::runtime_selection::RuntimeDiscoveryRequest::empty(),
            runtime_target_outcomes: Vec::new(),
        };

        let native_container = 0x3_8000;
        let primary_data = 0x4_0000;
        let gc_data = 0x4_1000;
        let mut memory = FakeMemory::new();
        memory.write_u64(world.addr + 0x28, level.addr);
        memory.write(level.addr + 0x20, &[0; 0x310]);
        memory.write_u64(level.addr + 0x160, native_container);
        memory.write(native_container, &[0; 16]);
        memory.write_u64(native_container, primary_data);
        memory.write_u32(native_container + 8, 2);
        memory.write_u32(native_container + 0xC, 2);
        memory.write_u64(primary_data, world_settings.addr);
        memory.write_u64(primary_data + 8, actor.addr);
        memory.write_u64(level.addr + 0x2F8, gc_data);
        memory.write_u32(level.addr + 0x300, 1);
        memory.write_u32(level.addr + 0x304, 1);
        memory.write_u64(gc_data, gc_only_actor.addr);

        let primary = discover_actor_array_from_world(
            &memory,
            &IdentityDecrypt,
            &objects,
            &snapshot,
            world.addr,
        );
        assert_eq!(
            primary.record.outcome.value(),
            Some(&RuntimeDiscoveryValue::ActorArrayPath {
                level_to_container_offset: 0x160,
                array_field_offset: 0,
                data_member_offset: 0,
                count_member_offset: 8,
                capacity_member_offset: 12,
            })
        );

        let discovery = discover_actor_gc_array_from_world(
            &memory,
            &IdentityDecrypt,
            &objects,
            &snapshot,
            world.addr,
            &primary,
            crate::capture_profile::RuntimeSampling::default(),
        );

        assert_eq!(discovery.record.id, RuntimeOffsetId::ActorsForGc);
        assert_eq!(
            discovery.record.outcome.value(),
            Some(&RuntimeDiscoveryValue::ArrayField {
                field_offset: 0x2F8,
                data_member_offset: 0,
                count_member_offset: 8,
                capacity_member_offset: 12,
            })
        );
        assert_eq!(discovery.actor_addresses, vec![gc_only_actor.addr]);
        assert_eq!(discovery.record.build, snapshot.provenance.build);
        assert_eq!(discovery.record.capture_id, snapshot.provenance.capture_id);
        assert!(discovery.record.validations.iter().any(|validation| {
            validation.predicate == ValidationPredicate::TemporalAgreement
                && validation.sample_count == 2
                && validation.passed_count == 2
        }));
        assert!(discovery.record.validations.iter().any(|validation| {
            validation.predicate == ValidationPredicate::CrossCandidateConsistency
                && validation.detail.contains("disjoint")
        }));
        assert_eq!(
            actor_cohort_relation(&[1, 2], &[1, 2]),
            "has the same identities in the same order"
        );
        assert_eq!(
            actor_cohort_relation(&[2, 1], &[1, 2]),
            "has the same identities in a different order"
        );
        assert_eq!(actor_cohort_relation(&[1], &[1, 2]), "is a strict subset");
        assert_eq!(actor_cohort_relation(&[1, 2], &[1]), "is a strict superset");
        assert_eq!(actor_cohort_relation(&[3], &[1, 2]), "is disjoint");
        assert_eq!(
            actor_cohort_relation(&[1, 3], &[1, 2]),
            "partially overlaps"
        );

        let mut reordered_epoch_one = discovery.clone();
        reordered_epoch_one.actor_addresses = vec![actor.addr, gc_only_actor.addr];
        let mut reordered_epoch_two = discovery.clone();
        reordered_epoch_two.actor_addresses = vec![gc_only_actor.addr, actor.addr];
        let reordered = reconcile_actor_gc_epochs(
            &snapshot,
            &primary,
            &primary,
            reordered_epoch_one,
            reordered_epoch_two,
        );
        assert!(reordered.record.outcome.value().is_some());
        assert_eq!(reordered.record.accounting.accepted, 1);

        let mut stale_epoch_two = discovery.clone();
        stale_epoch_two.actor_addresses = vec![actor.addr];
        let stale = reconcile_actor_gc_epochs(
            &snapshot,
            &primary,
            &primary,
            discovery.clone(),
            stale_epoch_two,
        );
        assert!(matches!(
            &stale.record.outcome,
            DiscoveryOutcome::Ambiguous { .. }
        ));
        assert_eq!(stale.record.accounting.accepted, 0);
        assert!(stale.actor_addresses.is_empty());
        let path = discovery.record.path.as_ref().unwrap();
        assert_eq!(path.edges.len(), 2);
        assert_eq!(path.edges[0].destination, RuntimePathRole::Level);
        assert_eq!(path.edges[1].source, RuntimePathRole::Level);
        assert_eq!(path.edges[1].destination, RuntimePathRole::ActorGcArray);
        assert_eq!(path.edges[1].transition, RuntimeTransitionKind::Array);
        assert_eq!(
            path.array.as_ref().unwrap().owner,
            RuntimeArrayOwner::UObject
        );
        assert!(discovery.record.dependencies.iter().any(|dependency| {
            dependency.discovery == DiscoveryReference::Runtime(RuntimeOffsetId::ActorsArray)
        }));

        memory.write_u64(level.addr + 0x2F8, 0);
        memory.write_u32(level.addr + 0x300, 0);
        memory.write_u32(level.addr + 0x304, 0);
        memory.write_u64(level.addr + 0x2E8, gc_data);
        memory.write_u32(level.addr + 0x2F0, 1);
        memory.write_u32(level.addr + 0x2F4, 1);
        let boundary_straddling = discover_actor_gc_array_from_world(
            &memory,
            &IdentityDecrypt,
            &objects,
            &snapshot,
            world.addr,
            &primary,
            crate::capture_profile::RuntimeSampling::default(),
        );
        assert_eq!(
            boundary_straddling.record.outcome.value(),
            Some(&RuntimeDiscoveryValue::ArrayField {
                field_offset: 0x2E8,
                data_member_offset: 0,
                count_member_offset: 8,
                capacity_member_offset: 12,
            }),
            "{:?}",
            boundary_straddling.record.outcome
        );

        memory.write_u64(level.addr + 0x2E8, 0);
        memory.write_u32(level.addr + 0x2F0, 0);
        memory.write_u32(level.addr + 0x2F4, 0);
        memory.write_u64(level.addr + 0x2F8, gc_data);
        memory.write_u32(level.addr + 0x300, 1);
        memory.write_u32(level.addr + 0x304, 1);

        memory.write_u64(level.addr + 0x308, gc_data);
        memory.write_u32(level.addr + 0x310, 1);
        memory.write_u32(level.addr + 0x314, 1);
        let ambiguous = discover_actor_gc_array_from_world(
            &memory,
            &IdentityDecrypt,
            &objects,
            &snapshot,
            world.addr,
            &primary,
            crate::capture_profile::RuntimeSampling::default(),
        );
        assert!(matches!(
            ambiguous.record.outcome,
            DiscoveryOutcome::Ambiguous { .. }
        ));
        assert_eq!(ambiguous.record.accounting.viable, 2);
        assert_eq!(ambiguous.record.accounting.accepted, 0);
        assert!(ambiguous.actor_addresses.is_empty());

        memory.write_u64(level.addr + 0x2F8, 0);
        memory.write_u32(level.addr + 0x300, 0);
        memory.write_u32(level.addr + 0x304, 0);
        memory.write_u64(level.addr + 0x308, 0);
        memory.write_u32(level.addr + 0x310, 0);
        memory.write_u32(level.addr + 0x314, 0);
        let missing = discover_actor_gc_array_from_world(
            &memory,
            &IdentityDecrypt,
            &objects,
            &snapshot,
            world.addr,
            &primary,
            crate::capture_profile::RuntimeSampling::default(),
        );
        assert!(matches!(
            &missing.record.outcome,
            DiscoveryOutcome::Missing { .. }
        ));
        assert_eq!(missing.record.accounting.viable, 0);
        assert_eq!(missing.record.accounting.accepted, 0);
        assert!(missing.record.outcome.value().is_none());

        let level_aggregate = snapshot
            .aggregate(&AggregateIdentity {
                package: "Engine".into(),
                owner_kind: AggregateKind::Class,
                owner: "Level".into(),
            })
            .unwrap();
        assert!(
            unreflected_qword_offsets(level_aggregate)
                .into_iter()
                .all(|offset| offset < level_aggregate.size)
        );
        assert!(
            snapshot
                .exact_matches(&SdkSelector {
                    package: "Engine".into(),
                    owner_kind: AggregateKind::Class,
                    owner: "Level".into(),
                    property: "ActorsForGC".into(),
                })
                .is_empty()
        );

        let mut unreadable_memory = FakeMemory::new();
        unreadable_memory.write_u64(world.addr + 0x28, level.addr);
        unreadable_memory.write(level.addr + 0x20, &[0; 0x2E0]);
        unreadable_memory.write_u64(level.addr + 0x160, native_container);
        unreadable_memory.write(native_container, &[0; 16]);
        unreadable_memory.write_u64(native_container, primary_data);
        unreadable_memory.write_u32(native_container + 8, 2);
        unreadable_memory.write_u32(native_container + 0xC, 2);
        unreadable_memory.write_u64(primary_data, world_settings.addr);
        unreadable_memory.write_u64(primary_data + 8, actor.addr);
        unreadable_memory.write_u64(level.addr + 0x2F8, gc_data);
        unreadable_memory.write_u32(level.addr + 0x300, 1);
        unreadable_memory.write_u32(level.addr + 0x304, 1);
        unreadable_memory.write_u64(gc_data, gc_only_actor.addr);
        let unreadable = discover_actor_gc_array_from_world(
            &unreadable_memory,
            &IdentityDecrypt,
            &objects,
            &snapshot,
            world.addr,
            &primary,
            crate::capture_profile::RuntimeSampling::default(),
        );
        assert!(matches!(
            &unreadable.record.outcome,
            DiscoveryOutcome::ReadFailed { .. }
        ));
        assert_eq!(unreadable.record.accounting.accepted, 0);
    }

    #[test]
    fn actor_container_path_discovers_a_relocated_unreferenced_field_inside_an_sdk_gap() {
        let package = object(0x1_0000, 0, "/Script/Engine");
        let class_object = |addr, name| ObjectInfo {
            outer_ptr: package.addr,
            ..object(addr, 0, name)
        };
        let world_class = class_object(0x1_1000, "World");
        let level_class = class_object(0x1_2000, "Level");
        let actor_class = class_object(0x1_3000, "Actor");
        let derived_actor_class = class_object(0x1_4000, "FixtureActor");
        let world_settings_class = class_object(0x1_5000, "WorldSettings");
        let world = object(0x2_0000, world_class.addr, "FixtureWorld");
        let level = object(0x2_1000, level_class.addr, "FixtureLevel");
        let actor_a = object_with_outer(
            0x2_2000,
            world_settings_class.addr,
            "WorldSettings",
            level.addr,
        );
        let actor_b = object_with_outer(0x2_3000, derived_actor_class.addr, "ActorB", level.addr);
        let objects = ObjectSnapshot::from_objects(vec![
            package,
            world_class,
            level_class,
            actor_class,
            derived_actor_class,
            world_settings_class,
            world.clone(),
            level.clone(),
            actor_a.clone(),
            actor_b.clone(),
        ]);
        let (build, capture_id) = provenance();
        let snapshot = SdkSnapshot {
            schema_version: SDK_INDEX_SCHEMA_VERSION,
            authority_model: crate::sdk_snapshot::SdkAuthorityModel::CurrentInvocationSemantic,
            provenance: SdkProvenance { build, capture_id },
            runtime_refresh_id: None,
            declaration_relationships: Vec::new(),
            enum_references: Vec::new(),
            registry_walks: SdkSnapshot::default().registry_walks,
            packages: BTreeMap::from([(
                "Engine".into(),
                SdkPackage {
                    classes: vec![
                        aggregate(
                            "World",
                            "UWorld",
                            None,
                            0x20,
                            0x80,
                            vec![property("CurrentLevel", 0x28)],
                        ),
                        aggregate(
                            "Level",
                            "ULevel",
                            None,
                            0x20,
                            0x220,
                            vec![
                                typed_property(
                                    "BeforeGap",
                                    "uint64_t",
                                    0x158,
                                    8,
                                    BoundaryKind::Scalar,
                                    None,
                                ),
                                typed_property(
                                    "AfterGap",
                                    "uint32_t",
                                    0x1A8,
                                    4,
                                    BoundaryKind::Scalar,
                                    None,
                                ),
                            ],
                        ),
                        aggregate("Actor", "AActor", None, 0x20, 0x80, Vec::new()),
                        aggregate(
                            "WorldSettings",
                            "AWorldSettings",
                            Some("AActor"),
                            0x80,
                            0x90,
                            Vec::new(),
                        ),
                        aggregate(
                            "FixtureActor",
                            "AFixtureActor",
                            Some("AActor"),
                            0x80,
                            0x90,
                            Vec::new(),
                        ),
                    ],
                    structs: Vec::new(),
                    enums: Vec::new(),
                },
            )]),
            bootstrap_discoveries: Vec::new(),
            runtime_discoveries: Vec::new(),
            runtime_request: crate::runtime_selection::RuntimeDiscoveryRequest::empty(),
            runtime_target_outcomes: Vec::new(),
        };
        let native_container = 0x3_8000;
        let actor_data = 0x4_0000;
        for relocated_field_offset in [0x160, 0x190] {
            let mut memory = FakeMemory::new();
            memory.write_u64(world.addr + 0x28, level.addr);
            memory.write(level.addr + 0x20, &[0; 0x200]);
            memory.write_u64(
                level.addr + u64::from(relocated_field_offset),
                native_container,
            );
            memory.write(native_container, &[0; 16]);
            memory.write_u64(native_container, actor_data);
            memory.write_u32(native_container + 8, 2);
            memory.write_u32(native_container + 12, 2);
            memory.write_u64(actor_data, actor_a.addr);
            memory.write_u64(actor_data + 8, actor_b.addr);

            let discovery = discover_actor_array_from_world(
                &memory,
                &IdentityDecrypt,
                &objects,
                &snapshot,
                world.addr,
            );

            assert_eq!(
                discovery.record.outcome.value(),
                Some(&RuntimeDiscoveryValue::ActorArrayPath {
                    level_to_container_offset: relocated_field_offset,
                    array_field_offset: 0,
                    data_member_offset: 0,
                    count_member_offset: 8,
                    capacity_member_offset: 12,
                })
            );
            assert_eq!(discovery.actor_addresses, vec![actor_a.addr, actor_b.addr]);
            assert_eq!(
                discovery.record.path.as_ref().unwrap().edges[1].transition,
                RuntimeTransitionKind::NativeContainer
            );
            assert!(discovery.record.dependencies.iter().all(|dependency| {
                !matches!(
                    &dependency.discovery,
                    DiscoveryReference::ExactDeclaration(selector) if selector.owner == "Level"
                )
            }));
            assert!(discovery.record.anchors.iter().any(|anchor| {
                matches!(
                    anchor,
                    SemanticAnchor::RuntimeOwnershipChain { description }
                        if description.contains("SDK-gap-nominated unreflected native actor container")
                )
            }));
        }

        // A pointer to bytes before the primary header must not become an
        // alias merely because a broad interior scan eventually reaches the
        // same array. Only the field pointing directly to the primary header
        // is authoritative.
        let adjacent = 0x3_A000;
        let mut memory = FakeMemory::new();
        memory.write_u64(world.addr + 0x28, level.addr);
        memory.write(level.addr + 0x20, &[0; 0x200]);
        memory.write_u64(level.addr + 0x68, adjacent);
        memory.write_u64(level.addr + 0x160, adjacent + 0x20);
        memory.write(adjacent, &[0; 0x30]);
        memory.write_u64(adjacent + 0x20, actor_data);
        memory.write_u32(adjacent + 0x28, 2);
        memory.write_u32(adjacent + 0x2C, 2);
        memory.write_u64(actor_data, actor_a.addr);
        memory.write_u64(actor_data + 8, actor_b.addr);

        let direct_primary = discover_actor_array_from_world(
            &memory,
            &IdentityDecrypt,
            &objects,
            &snapshot,
            world.addr,
        );
        assert_eq!(
            direct_primary.record.outcome.value(),
            Some(&RuntimeDiscoveryValue::ActorArrayPath {
                level_to_container_offset: 0x160,
                array_field_offset: 0,
                data_member_offset: 0,
                count_member_offset: 8,
                capacity_member_offset: 12,
            })
        );

        // A separate exact Actor collection is still not the primary ULevel
        // actor list when element zero is not the exact WorldSettings owned by
        // this Level.
        let decoy_container = 0x3_B000;
        let decoy_data = 0x4_1000;
        let mut memory = FakeMemory::new();
        memory.write_u64(world.addr + 0x28, level.addr);
        memory.write(level.addr + 0x20, &[0; 0x200]);
        memory.write_u64(level.addr + 0x160, native_container);
        memory.write_u64(level.addr + 0x190, decoy_container);
        memory.write(native_container, &[0; 16]);
        memory.write_u64(native_container, actor_data);
        memory.write_u32(native_container + 8, 2);
        memory.write_u32(native_container + 12, 2);
        memory.write(decoy_container, &[0; 16]);
        memory.write_u64(decoy_container, decoy_data);
        memory.write_u32(decoy_container + 8, 1);
        memory.write_u32(decoy_container + 12, 1);
        memory.write_u64(actor_data, actor_a.addr);
        memory.write_u64(actor_data + 8, actor_b.addr);
        memory.write_u64(decoy_data, actor_b.addr);

        let primary_over_decoy = discover_actor_array_from_world(
            &memory,
            &IdentityDecrypt,
            &objects,
            &snapshot,
            world.addr,
        );
        assert_eq!(
            primary_over_decoy.record.outcome.value(),
            Some(&RuntimeDiscoveryValue::ActorArrayPath {
                level_to_container_offset: 0x160,
                array_field_offset: 0,
                data_member_offset: 0,
                count_member_offset: 8,
                capacity_member_offset: 12,
            })
        );

        let second_container = 0x3_9000;
        let mut memory = FakeMemory::new();
        memory.write_u64(world.addr + 0x28, level.addr);
        memory.write(level.addr + 0x20, &[0; 0x200]);
        memory.write_u64(level.addr + 0x160, native_container);
        memory.write_u64(level.addr + 0x190, second_container);
        for container in [native_container, second_container] {
            memory.write(container, &[0; 16]);
            memory.write_u64(container, actor_data);
            memory.write_u32(container + 8, 2);
            memory.write_u32(container + 12, 2);
        }
        memory.write_u64(actor_data, actor_a.addr);
        memory.write_u64(actor_data + 8, actor_b.addr);

        let ambiguous = discover_actor_array_from_world(
            &memory,
            &IdentityDecrypt,
            &objects,
            &snapshot,
            world.addr,
        );
        assert!(matches!(
            ambiguous.record.outcome,
            DiscoveryOutcome::Ambiguous { .. }
        ));
        assert_eq!(ambiguous.record.accounting.viable, 2);
        assert_eq!(ambiguous.record.accounting.accepted, 0);
        assert!(ambiguous.actor_addresses.is_empty());
    }

    #[test]
    fn ownership_chain_discovers_mixed_pointer_recipes_without_reverse_outer_ownership() {
        let mut fixture = ownership_fixture(0x38, 0x48, 0x58);
        let world = fixture.world;
        let game_instance = fixture.game_instance;
        let local_players = fixture.local_players;
        fixture
            .memory
            .write_u64(world + 0x38, encrypt_test_pointer(game_instance));
        fixture.memory.write_u64(
            fixture.game_instance + 0x48,
            encrypt_test_pointer(fixture.array_data),
        );
        fixture
            .memory
            .write_u64(fixture.array_data, encrypt_test_pointer(local_players[0]));
        fixture.memory.write_u64(
            fixture.array_data + 8,
            encrypt_test_pointer(local_players[1]),
        );
        fixture
            .memory
            .write_u64(local_players[0] + 0x58, encrypt_test_pointer(0x2_4000));
        fixture
            .memory
            .write_u64(local_players[1] + 0x58, encrypt_test_pointer(0x2_5000));
        let mut objects = fixture.objects.objects.clone();
        let transient = object(0x1_5000, 0, "Transient");
        let engine = object(0x1_6000, 0, "Engine");
        for address in [game_instance, local_players[0], local_players[1]] {
            objects
                .iter_mut()
                .find(|object| object.addr == address)
                .unwrap()
                .outer_ptr = transient.addr;
        }
        for address in [0x2_4000, 0x2_5000] {
            objects
                .iter_mut()
                .find(|object| object.addr == address)
                .unwrap()
                .outer_ptr = engine.addr;
        }
        objects.push(transient);
        objects.push(engine);
        fixture.objects = ObjectSnapshot::from_objects(objects);
        let (build, capture_id) = provenance();

        let discovery = discover_world_ownership(
            &fixture.memory,
            &TestPointerDecrypt,
            WorldOwnershipProbe {
                world_address: fixture.world,
                objects: &fixture.objects,
                world_class_addresses: &fixture.world_classes,
                game_instance_class_addresses: &fixture.game_instance_classes,
                local_player_class_addresses: &fixture.local_player_classes,
                player_controller_class_addresses: &fixture.player_controller_classes,
                world_window: CandidateWindow {
                    start: 0,
                    end_exclusive: 0x80,
                    alignment: 8,
                },
                game_instance_window: CandidateWindow {
                    start: 0,
                    end_exclusive: 0x80,
                    alignment: 8,
                },
                local_player_window: CandidateWindow {
                    start: 0,
                    end_exclusive: 0x80,
                    alignment: 8,
                },
                array_layout_span: 32,
                build,
                capture_id,
            },
        );

        let (game_instance_record, local_players_record, player_controller_record) =
            discovery.records();
        assert_eq!(
            game_instance_record.outcome.value(),
            Some(&RuntimeDiscoveryValue::MemberOffset { offset: 0x38 }),
            "{:?}",
            game_instance_record.outcome
        );
        assert_eq!(
            local_players_record.outcome.value(),
            Some(&RuntimeDiscoveryValue::ArrayField {
                field_offset: 0x48,
                data_member_offset: 0,
                count_member_offset: 8,
                capacity_member_offset: 12,
            })
        );
        assert_eq!(
            player_controller_record.outcome.value(),
            Some(&RuntimeDiscoveryValue::MemberOffset { offset: 0x58 })
        );
    }

    #[test]
    fn ownership_chain_discovers_complete_path_from_sdk_proved_unreferenced_gaps() {
        let fixture = ownership_fixture(0x38, 0x50, 0x38);
        let snapshot = ownership_snapshot_without_reflected_members();

        let discovery = discover_world_ownership_from_world(
            &fixture.memory,
            &IdentityDecrypt,
            &fixture.objects,
            &snapshot,
            fixture.world,
        );

        let (game_instance, local_players, player_controller) = discovery.records();
        assert_eq!(
            game_instance.outcome.value(),
            Some(&RuntimeDiscoveryValue::MemberOffset { offset: 0x38 })
        );
        assert_eq!(
            local_players.outcome.value(),
            Some(&RuntimeDiscoveryValue::ArrayField {
                field_offset: 0x50,
                data_member_offset: 0,
                count_member_offset: 8,
                capacity_member_offset: 12,
            })
        );
        assert_eq!(
            player_controller.outcome.value(),
            Some(&RuntimeDiscoveryValue::MemberOffset { offset: 0x38 })
        );
        for record in discovery.into_records() {
            assert!(record.dependencies.iter().all(|dependency| !matches!(
                dependency.discovery,
                DiscoveryReference::ExactDeclaration(_)
            )));
            assert!(record.anchors.iter().any(|anchor| matches!(
                anchor,
                SemanticAnchor::RuntimeOwnershipChain { description }
                    if description.contains("GameInstance, LocalPlayers, PlayerController")
            )));
        }
    }

    #[test]
    fn ownership_chain_does_not_treat_fields_after_tarray_header_as_array_geometry() {
        let mut fixture = ownership_fixture(0x38, 0x50, 0x38);
        let snapshot = ownership_snapshot_without_reflected_members();

        // LocalPlayers is one 16-byte TArray header. Unrelated fields that
        // follow it may contain plausible counts, but they are not alternate
        // Count/Capacity members of the array.
        fixture
            .memory
            .write_u32(fixture.game_instance + 0x50 + 0x14, 3);

        let discovery = discover_world_ownership_from_world(
            &fixture.memory,
            &IdentityDecrypt,
            &fixture.objects,
            &snapshot,
            fixture.world,
        );

        let (_, local_players, _) = discovery.records();
        assert_eq!(
            local_players.outcome.value(),
            Some(&RuntimeDiscoveryValue::ArrayField {
                field_offset: 0x50,
                data_member_offset: 0,
                count_member_offset: 8,
                capacity_member_offset: 12,
            }),
            "{:?}",
            local_players.outcome
        );
    }

    #[test]
    fn ownership_chain_follows_relocated_sdk_gap_members() {
        let fixture = ownership_fixture(0x60, 0x28, 0x30);
        let snapshot = ownership_snapshot_without_reflected_members();

        let discovery = discover_world_ownership_from_world(
            &fixture.memory,
            &IdentityDecrypt,
            &fixture.objects,
            &snapshot,
            fixture.world,
        );

        let (game_instance, local_players, player_controller) = discovery.records();
        assert_eq!(
            game_instance.outcome.value(),
            Some(&RuntimeDiscoveryValue::MemberOffset { offset: 0x60 })
        );
        assert_eq!(
            local_players.outcome.value(),
            Some(&RuntimeDiscoveryValue::ArrayField {
                field_offset: 0x28,
                data_member_offset: 0,
                count_member_offset: 8,
                capacity_member_offset: 12,
            })
        );
        assert_eq!(
            player_controller.outcome.value(),
            Some(&RuntimeDiscoveryValue::MemberOffset { offset: 0x30 })
        );
    }

    #[test]
    fn ownership_chain_ignores_wrong_class_decoys_inside_sdk_gaps() {
        let mut fixture = ownership_fixture(0x38, 0x50, 0x38);
        fixture
            .memory
            .write_u64(fixture.world + 0x60, fixture.local_players[0]);
        let snapshot = ownership_snapshot_without_reflected_members();

        let discovery = discover_world_ownership_from_world(
            &fixture.memory,
            &IdentityDecrypt,
            &fixture.objects,
            &snapshot,
            fixture.world,
        );

        assert!(
            discovery
                .into_records()
                .into_iter()
                .all(|record| matches!(record.outcome, DiscoveryOutcome::Unique { .. }))
        );
    }

    #[test]
    fn ownership_chain_omits_sdk_gap_values_when_two_complete_paths_survive() {
        let mut fixture = ownership_fixture(0x38, 0x50, 0x38);
        fixture
            .memory
            .write_u64(fixture.world + 0x60, fixture.game_instance);
        let snapshot = ownership_snapshot_without_reflected_members();

        let discovery = discover_world_ownership_from_world(
            &fixture.memory,
            &IdentityDecrypt,
            &fixture.objects,
            &snapshot,
            fixture.world,
        );

        for record in discovery.into_records() {
            assert!(matches!(record.outcome, DiscoveryOutcome::Ambiguous { .. }));
            assert_eq!(record.accounting.viable, 2);
            assert_eq!(record.accounting.accepted, 0);
        }
    }

    #[test]
    fn ownership_chain_emits_three_typed_records_from_one_unique_complete_candidate() {
        let fixture = ownership_fixture(0x38, 0x48, 0x58);

        let discovery = discover_fixture_ownership(&fixture);

        let (game_instance, local_players, player_controller) = discovery.records();
        assert_eq!(
            game_instance.outcome.value(),
            Some(&RuntimeDiscoveryValue::MemberOffset { offset: 0x38 })
        );
        assert_eq!(
            local_players.outcome.value(),
            Some(&RuntimeDiscoveryValue::ArrayField {
                field_offset: 0x48,
                data_member_offset: 0,
                count_member_offset: 8,
                capacity_member_offset: 12,
            })
        );
        assert_eq!(
            player_controller.outcome.value(),
            Some(&RuntimeDiscoveryValue::MemberOffset { offset: 0x58 })
        );
        assert_eq!(
            discovery.debug_candidates.len(),
            game_instance.accounting.examined as usize * 3
        );
        assert_eq!(
            discovery
                .debug_candidates
                .iter()
                .filter(|candidate| candidate.accepted)
                .count(),
            3
        );
        assert!(discovery.debug_candidates.iter().all(|candidate| {
            candidate.steps.len() == 4
                && candidate.steps.iter().all(|step| {
                    !step.raw_values.is_empty()
                        && step.raw_values == step.raw_decoded_values
                        && !step.xe_decoded_values.is_empty()
                })
        }));
        for record in discovery.into_records() {
            assert!(record.accounting.examined > 0);
            assert_eq!(record.accounting.viable, 1);
            assert_eq!(record.accounting.accepted, 1);
            assert!(!record.validations.is_empty());
        }
    }

    #[test]
    fn ownership_chain_missing_partial_link_omits_all_three_values() {
        let mut fixture = ownership_fixture(0x38, 0x48, 0x58);
        fixture.memory.write_u64(fixture.local_players[0] + 0x58, 0);

        let discovery = discover_fixture_ownership(&fixture);

        for record in discovery.into_records() {
            assert!(matches!(record.outcome, DiscoveryOutcome::Missing { .. }));
            assert_eq!(record.accounting.viable, 0);
            assert_eq!(record.accounting.accepted, 0);
        }
    }

    #[test]
    fn ownership_chain_equal_valued_alternative_fields_remain_ambiguous() {
        let mut fixture = ownership_fixture(0x38, 0x48, 0x58);
        fixture
            .memory
            .write_u64(fixture.world + 0x68, fixture.game_instance);

        let discovery = discover_fixture_ownership(&fixture);

        for record in discovery.into_records() {
            assert!(matches!(record.outcome, DiscoveryOutcome::Ambiguous { .. }));
            assert_eq!(record.accounting.viable, 2);
            assert_eq!(record.accounting.accepted, 0);
        }
    }

    #[test]
    fn ownership_chain_read_failure_omits_all_three_values() {
        let fixture = ownership_fixture(0x38, 0x48, 0x58);
        let (build, capture_id) = provenance();

        let discovery = discover_world_ownership(
            &FakeMemory::new(),
            &IdentityDecrypt,
            WorldOwnershipProbe {
                world_address: fixture.world,
                objects: &fixture.objects,
                world_class_addresses: &fixture.world_classes,
                game_instance_class_addresses: &fixture.game_instance_classes,
                local_player_class_addresses: &fixture.local_player_classes,
                player_controller_class_addresses: &fixture.player_controller_classes,
                world_window: CandidateWindow {
                    start: 0,
                    end_exclusive: 0x80,
                    alignment: 8,
                },
                game_instance_window: CandidateWindow {
                    start: 0,
                    end_exclusive: 0x80,
                    alignment: 8,
                },
                local_player_window: CandidateWindow {
                    start: 0,
                    end_exclusive: 0x80,
                    alignment: 8,
                },
                array_layout_span: 32,
                build,
                capture_id,
            },
        );

        for record in discovery.into_records() {
            assert!(matches!(
                record.outcome,
                DiscoveryOutcome::ReadFailed { .. }
            ));
            assert_eq!(record.accounting.accepted, 0);
        }
    }

    #[test]
    fn ownership_chain_discovery_follows_every_relocated_member_and_array_component() {
        for (game_instance, local_players, controller) in [(0x08, 0x10, 0x18), (0x60, 0x58, 0x68)] {
            let fixture = ownership_fixture(game_instance, local_players, controller);

            let discovery = discover_fixture_ownership(&fixture);

            let (game_instance_record, local_players_record, player_controller_record) =
                discovery.records();
            assert_eq!(
                game_instance_record.outcome.value(),
                Some(&RuntimeDiscoveryValue::MemberOffset {
                    offset: game_instance
                })
            );
            assert_eq!(
                local_players_record.outcome.value(),
                Some(&RuntimeDiscoveryValue::ArrayField {
                    field_offset: local_players,
                    data_member_offset: 0,
                    count_member_offset: 8,
                    capacity_member_offset: 12,
                })
            );
            assert_eq!(
                player_controller_record.outcome.value(),
                Some(&RuntimeDiscoveryValue::MemberOffset { offset: controller })
            );
        }
    }

    #[test]
    fn ownership_chain_enumerates_relocated_tarray_component_layout() {
        let mut fixture = ownership_fixture(0x38, 0x48, 0x58);
        fixture.memory.write(fixture.game_instance + 0x48, &[0; 32]);
        fixture.memory.write_u32(fixture.game_instance + 0x48, 2);
        fixture.memory.write_u32(fixture.game_instance + 0x4C, 3);
        fixture
            .memory
            .write_u64(fixture.game_instance + 0x50, fixture.array_data);

        let discovery = discover_fixture_ownership(&fixture);

        let (_, local_players, _) = discovery.records();
        assert_eq!(
            local_players.outcome.value(),
            Some(&RuntimeDiscoveryValue::ArrayField {
                field_offset: 0x48,
                data_member_offset: 8,
                count_member_offset: 0,
                capacity_member_offset: 4,
            })
        );
    }

    #[test]
    fn ownership_chain_accepts_unrelated_acyclic_game_instance_outer() {
        let mut fixture = ownership_fixture(0x38, 0x48, 0x58);
        let mut objects = fixture.objects.objects.clone();
        objects
            .iter_mut()
            .find(|object| object.addr == fixture.game_instance)
            .unwrap()
            .outer_ptr = 0;
        fixture.objects = ObjectSnapshot::from_objects(objects);

        let discovery = discover_fixture_ownership(&fixture);

        for record in discovery.into_records() {
            assert!(matches!(record.outcome, DiscoveryOutcome::Unique { .. }));
        }
    }

    #[test]
    fn ownership_chain_accepts_unrelated_acyclic_local_player_outer() {
        let mut fixture = ownership_fixture(0x38, 0x48, 0x58);
        let mut objects = fixture.objects.objects.clone();
        objects
            .iter_mut()
            .find(|object| object.addr == fixture.local_players[1])
            .unwrap()
            .outer_ptr = fixture.world;
        fixture.objects = ObjectSnapshot::from_objects(objects);

        let discovery = discover_fixture_ownership(&fixture);

        for record in discovery.into_records() {
            assert!(matches!(record.outcome, DiscoveryOutcome::Unique { .. }));
        }
    }

    #[test]
    fn ownership_chain_rejects_a_cyclic_retained_outer_chain() {
        let mut fixture = ownership_fixture(0x38, 0x48, 0x58);
        let mut objects = fixture.objects.objects.clone();
        let local_player = fixture.local_players[0];
        objects
            .iter_mut()
            .find(|object| object.addr == local_player)
            .unwrap()
            .outer_ptr = local_player;
        fixture.objects = ObjectSnapshot::from_objects(objects);

        let discovery = discover_fixture_ownership(&fixture);

        for record in discovery.into_records() {
            assert!(matches!(record.outcome, DiscoveryOutcome::Missing { .. }));
        }
    }

    #[test]
    fn ownership_chain_ignores_later_local_players_for_selection() {
        let mut fixture = ownership_fixture(0x38, 0x48, 0x58);
        fixture.memory.write_u64(fixture.local_players[1] + 0x58, 0);
        let mut objects = fixture.objects.objects.clone();
        let later = fixture.local_players[1];
        objects
            .iter_mut()
            .find(|object| object.addr == later)
            .unwrap()
            .outer_ptr = later;
        fixture.objects = ObjectSnapshot::from_objects(objects);

        let discovery = discover_fixture_ownership(&fixture);

        for record in discovery.into_records() {
            assert!(matches!(record.outcome, DiscoveryOutcome::Unique { .. }));
            assert_eq!(record.accounting.accepted, 1);
        }
    }

    #[test]
    fn component_transform_emits_two_typed_records_from_one_common_multi_object_layout() {
        let fixture = transform_fixture(0x80, 0x10, 0x140);

        let discovery = discover_fixture_transform(&fixture);

        let (component_to_world, root_translation) = discovery.records();
        let expected = RuntimeDiscoveryValue::TransformField {
            transform_offset: 0x80,
            translation_member_offset: 0x10,
        };
        assert_eq!(component_to_world.outcome.value(), Some(&expected));
        assert_eq!(root_translation.outcome.value(), Some(&expected));
        for record in discovery.into_records() {
            assert_eq!(record.accounting.viable, 1);
            assert_eq!(record.accounting.accepted, 1);
            assert_eq!(record.validations.len(), 3);
        }
    }

    #[test]
    fn component_transform_requires_diverse_location_samples() {
        let mut fixture = transform_fixture(0x80, 0x10, 0x140);
        for &(_, component) in &fixture.samples {
            write_transform(
                &mut fixture.memory,
                component,
                0x80,
                0,
                0x10,
                0x20,
                [8.0, 8.0, 8.0],
            );
            write_float3(&mut fixture.memory, component + 0x140, [8.0, 8.0, 8.0]);
        }

        let discovery = discover_fixture_transform(&fixture);

        for record in discovery.into_records() {
            assert!(matches!(record.outcome, DiscoveryOutcome::Missing { .. }));
            assert_eq!(record.accounting.viable, 0);
        }
    }

    #[test]
    fn component_transform_omits_both_values_when_no_layout_agrees() {
        let mut fixture = transform_fixture(0x80, 0x10, 0x140);
        for &(_, component) in &fixture.samples {
            write_float3(&mut fixture.memory, component + 0x140, [3.0, 4.0, 5.0]);
        }

        let discovery = discover_fixture_transform(&fixture);

        for record in discovery.into_records() {
            assert!(matches!(record.outcome, DiscoveryOutcome::Missing { .. }));
            assert_eq!(record.accounting.viable, 0);
            assert_eq!(record.accounting.accepted, 0);
        }
    }

    #[test]
    fn component_transform_equal_semantic_regions_remain_ambiguous() {
        let mut fixture = transform_fixture(0x80, 0x10, 0x140);
        let locations = [
            [125.5, -4.25, 1.0],
            [-62.0, 18.75, 44.0],
            [7.5, 90.0, -13.25],
        ];
        for (index, &(_, component)) in fixture.samples.iter().enumerate() {
            write_transform(
                &mut fixture.memory,
                component,
                0xC0,
                0,
                0x10,
                0x20,
                locations[index],
            );
        }

        let discovery = discover_fixture_transform(&fixture);

        for record in discovery.into_records() {
            assert!(matches!(record.outcome, DiscoveryOutcome::Ambiguous { .. }));
            assert_eq!(record.accounting.viable, 2);
            assert_eq!(record.accounting.accepted, 0);
        }
    }

    #[test]
    fn component_transform_reports_read_failed_without_selecting_partial_samples() {
        let fixture = transform_fixture(0x80, 0x10, 0x140);
        let (build, capture_id) = provenance();

        let discovery = discover_component_transform(
            &FakeMemory::new(),
            ComponentTransformProbe {
                samples: &fixture.samples,
                objects: &fixture.objects,
                actor_class_addresses: &fixture.actor_classes,
                scene_component_class_addresses: &fixture.scene_component_classes,
                component_window: CandidateWindow {
                    start: 0,
                    end_exclusive: 0x180,
                    alignment: 16,
                },
                reflected_location_offsets: &[0x140],
                transform_size: 48,
                transform_alignment: 16,
                transform_rotation_member_offset: 0,
                transform_translation_member_offset: 16,
                transform_scale_member_offset: 32,
                build,
                capture_id,
            },
        );

        for record in discovery.into_records() {
            assert!(matches!(
                record.outcome,
                DiscoveryOutcome::ReadFailed { .. }
            ));
            assert_eq!(record.accounting.accepted, 0);
        }
    }

    #[test]
    fn component_transform_requires_one_common_layout_across_all_objects() {
        let mut fixture = transform_fixture(0x80, 0x10, 0x140);
        let (_, component) = fixture.samples[2];
        fixture.memory.write(component + 0x80, &[0; 48]);
        write_transform(
            &mut fixture.memory,
            component,
            0xC0,
            0,
            0x10,
            0x20,
            [7.5, 90.0, -13.25],
        );

        let discovery = discover_fixture_transform(&fixture);

        for record in discovery.into_records() {
            assert!(matches!(record.outcome, DiscoveryOutcome::Missing { .. }));
            assert_eq!(record.accounting.viable, 0);
        }
    }

    #[test]
    fn component_transform_follows_relocated_layout_without_oracle_input() {
        for expected_offset in [0x20, 0x100] {
            let fixture = transform_fixture(expected_offset, 0x10, 0x140);

            let discovery = discover_fixture_transform(&fixture);

            for record in discovery.into_records() {
                assert_eq!(
                    record.outcome.value(),
                    Some(&RuntimeDiscoveryValue::TransformField {
                        transform_offset: expected_offset,
                        translation_member_offset: 0x10,
                    })
                );
            }
        }
    }

    #[test]
    fn component_transform_follows_relocated_translation_member_grammar() {
        let mut fixture = transform_fixture(0x80, 0x20, 0x140);
        let locations = [
            [125.5, -4.25, 1.0],
            [-62.0, 18.75, 44.0],
            [7.5, 90.0, -13.25],
        ];
        for (index, &(_, component)) in fixture.samples.iter().enumerate() {
            fixture.memory.write(component + 0x80, &[0; 48]);
            write_transform(
                &mut fixture.memory,
                component,
                0x80,
                0,
                0x20,
                0x10,
                locations[index],
            );
        }
        let (build, capture_id) = provenance();

        let discovery = discover_component_transform(
            &fixture.memory,
            ComponentTransformProbe {
                samples: &fixture.samples,
                objects: &fixture.objects,
                actor_class_addresses: &fixture.actor_classes,
                scene_component_class_addresses: &fixture.scene_component_classes,
                component_window: CandidateWindow {
                    start: 0,
                    end_exclusive: 0x180,
                    alignment: 16,
                },
                reflected_location_offsets: &[0x140],
                transform_size: 48,
                transform_alignment: 16,
                transform_rotation_member_offset: 0,
                transform_translation_member_offset: 32,
                transform_scale_member_offset: 16,
                build,
                capture_id,
            },
        );

        for record in discovery.into_records() {
            assert_eq!(
                record.outcome.value(),
                Some(&RuntimeDiscoveryValue::TransformField {
                    transform_offset: 0x80,
                    translation_member_offset: 0x20,
                })
            );
        }
    }

    #[test]
    fn component_transform_requires_exact_owned_scene_component_samples() {
        let mut fixture = transform_fixture(0x80, 0x10, 0x140);
        let component = fixture.samples[1].1;
        let mut objects = fixture.objects.objects.clone();
        objects
            .iter_mut()
            .find(|object| object.addr == component)
            .unwrap()
            .outer_ptr = 0;
        fixture.objects = ObjectSnapshot::from_objects(objects);

        let discovery = discover_fixture_transform(&fixture);

        for record in discovery.into_records() {
            assert!(matches!(record.outcome, DiscoveryOutcome::Missing { .. }));
        }
    }

    #[test]
    fn component_velocity_discovers_one_common_two_epoch_member_with_moving_and_stationary_samples()
    {
        let fixture = velocity_fixture(0x120);

        let record = discover_fixture_velocity(&fixture, 1_000_000_000);

        assert_eq!(
            record.outcome.value(),
            Some(&RuntimeDiscoveryValue::MemberOffset { offset: 0x120 })
        );
        assert_eq!(record.accounting.viable, 1);
        assert_eq!(record.accounting.accepted, 1);
        assert_eq!(record.validations.len(), 3);
        assert!(
            record
                .validations
                .iter()
                .any(|validation| validation.predicate == ValidationPredicate::TemporalAgreement)
        );
    }

    #[test]
    fn component_velocity_omits_when_no_vector_agrees_with_temporal_displacement() {
        let mut fixture = velocity_fixture(0x120);
        for sample in &fixture.samples {
            write_float3(
                &mut fixture.second,
                sample.component_address + 0x120,
                [99.0, 99.0, 99.0],
            );
        }

        let record = discover_fixture_velocity(&fixture, 1_000_000_000);

        assert!(matches!(record.outcome, DiscoveryOutcome::Missing { .. }));
        assert_eq!(record.accounting.viable, 0);
        assert_eq!(record.accounting.accepted, 0);
    }

    #[test]
    fn component_velocity_equal_semantic_members_remain_ambiguous() {
        let mut fixture = velocity_fixture(0x120);
        for (index, sample) in fixture.samples.iter().enumerate() {
            let velocities = [[10.0, 0.0, 0.0], [0.0, 20.0, 0.0], [0.0, 0.0, 0.0]];
            write_float3(
                &mut fixture.first,
                sample.component_address + 0x140,
                velocities[index],
            );
            write_float3(
                &mut fixture.second,
                sample.component_address + 0x140,
                velocities[index],
            );
        }

        let record = discover_fixture_velocity(&fixture, 1_000_000_000);

        assert!(matches!(record.outcome, DiscoveryOutcome::Ambiguous { .. }));
        assert_eq!(record.accounting.viable, 2);
        assert_eq!(record.accounting.accepted, 0);
    }

    #[test]
    fn component_velocity_reports_read_failed_for_an_incomplete_epoch() {
        let fixture = velocity_fixture(0x120);
        let (build, capture_id) = provenance();

        let record = discover_component_velocity(
            &fixture.first,
            &FakeMemory::new(),
            ComponentVelocityProbe {
                samples: &fixture.samples,
                objects: &fixture.objects,
                actor_class_addresses: &fixture.actor_classes,
                scene_component_class_addresses: &fixture.scene_component_classes,
                root_component_offset: 0x40,
                root_component_storage_size: 8,
                component_window: CandidateWindow {
                    start: 0,
                    end_exclusive: 0x180,
                    alignment: 4,
                },
                transform_offset: 0x80,
                translation_member_offset: 0x10,
                elapsed_nanos: 1_000_000_000,
                build,
                capture_id,
            },
        );

        assert!(matches!(
            record.outcome,
            DiscoveryOutcome::ReadFailed { .. }
        ));
        assert_eq!(record.accounting.accepted, 0);
    }

    #[test]
    fn component_velocity_rejects_a_stale_actor_component_identity() {
        let mut fixture = velocity_fixture(0x120);
        fixture.samples[1].actor_address = fixture.samples[0].actor_address;

        let record = discover_fixture_velocity(&fixture, 1_000_000_000);

        assert!(matches!(record.outcome, DiscoveryOutcome::Missing { .. }));
        assert_eq!(record.accounting.accepted, 0);
    }

    #[test]
    fn component_velocity_rejects_root_component_identity_change_between_epochs() {
        let mut fixture = velocity_fixture(0x120);
        let sample = fixture.samples[1];
        fixture.second.write_u64(
            sample.actor_address + 0x40,
            fixture.samples[0].component_address,
        );

        let record = discover_fixture_velocity(&fixture, 1_000_000_000);

        assert!(matches!(record.outcome, DiscoveryOutcome::Missing { .. }));
        assert_eq!(record.accounting.accepted, 0);
    }

    #[test]
    fn component_velocity_follows_member_relocation_without_oracle_input() {
        for expected_offset in [0x20, 0x15C] {
            let fixture = velocity_fixture(expected_offset);

            let record = discover_fixture_velocity(&fixture, 1_000_000_000);

            assert_eq!(
                record.outcome.value(),
                Some(&RuntimeDiscoveryValue::MemberOffset {
                    offset: expected_offset
                })
            );
        }
    }

    #[test]
    fn component_velocity_rejects_insufficient_or_unbounded_elapsed_time() {
        let fixture = velocity_fixture(0x120);

        for elapsed_nanos in [
            0,
            MIN_COMPONENT_VELOCITY_ELAPSED_NANOS - 1,
            MAX_COMPONENT_VELOCITY_ELAPSED_NANOS + 1,
        ] {
            let record = discover_fixture_velocity(&fixture, elapsed_nanos);
            assert!(matches!(
                record.outcome,
                DiscoveryOutcome::Unsupported { .. }
            ));
            assert_eq!(record.accounting.accepted, 0);
        }
    }

    #[test]
    fn component_velocity_requires_at_least_one_moving_sample() {
        let mut fixture = velocity_fixture(0x120);
        for sample in &fixture.samples {
            write_float3(
                &mut fixture.second,
                sample.component_address + 0x90,
                read_float3(
                    &fixture
                        .first
                        .read_bytes(sample.component_address, 0x180)
                        .unwrap(),
                    0x90,
                ),
            );
            write_float3(
                &mut fixture.first,
                sample.component_address + 0x120,
                [0.0, 0.0, 0.0],
            );
            write_float3(
                &mut fixture.second,
                sample.component_address + 0x120,
                [0.0, 0.0, 0.0],
            );
        }

        let record = discover_fixture_velocity(&fixture, 1_000_000_000);

        assert!(matches!(record.outcome, DiscoveryOutcome::Missing { .. }));
        assert_eq!(record.accounting.viable, 0);
    }

    #[test]
    fn component_velocity_requires_one_common_member_across_all_components() {
        let mut fixture = velocity_fixture(0x120);
        let sample = fixture.samples[1];
        write_float3(
            &mut fixture.second,
            sample.component_address + 0x120,
            [0.0, 99.0, 0.0],
        );

        let record = discover_fixture_velocity(&fixture, 1_000_000_000);

        assert!(matches!(record.outcome, DiscoveryOutcome::Missing { .. }));
        assert_eq!(record.accounting.viable, 0);
    }

    #[test]
    fn retained_class_identity_resolution_visits_each_object_once() {
        let objects = (0..128)
            .map(|index| object(0x1_0000 + index * 0x100, 0, &format!("Class{index}")))
            .collect::<Vec<_>>();
        let identities = (0..96)
            .map(|index| format!("/Script/Engine.Class{index}"))
            .collect::<BTreeSet<_>>();
        let visits = std::cell::Cell::new(0usize);

        let addresses = retained_class_addresses(&objects, &identities, |object| {
            visits.set(visits.get() + 1);
            format!("/Script/Engine.{}", object.name)
        })
        .unwrap();

        assert_eq!(visits.get(), objects.len());
        assert_eq!(addresses.len(), identities.len());
    }

    #[test]
    fn captured_class_addresses_include_exact_subclasses_and_exclude_unrelated_classes() {
        let package = object(0x1_0000, 0, "/Script/Engine");
        let actor_class = ObjectInfo {
            outer_ptr: package.addr,
            ..object(0x1_1000, 0, "Actor")
        };
        let pawn_class = ObjectInfo {
            outer_ptr: package.addr,
            ..object(0x1_2000, 0, "Pawn")
        };
        let component_class = ObjectInfo {
            outer_ptr: package.addr,
            ..object(0x1_3000, 0, "ActorComponent")
        };
        let actor_instance = object(0x2_1000, actor_class.addr, "ActorInstance");
        let pawn_instance = object(0x2_2000, pawn_class.addr, "PawnInstance");
        let component_instance = object(0x2_3000, component_class.addr, "ComponentInstance");
        let objects = ObjectSnapshot::from_objects(vec![
            package,
            actor_class.clone(),
            pawn_class.clone(),
            component_class,
            actor_instance.clone(),
            pawn_instance.clone(),
            component_instance,
        ]);
        let (build, capture_id) = provenance();
        let snapshot = SdkSnapshot {
            schema_version: SDK_INDEX_SCHEMA_VERSION,
            authority_model: crate::sdk_snapshot::SdkAuthorityModel::CurrentInvocationSemantic,
            provenance: SdkProvenance { build, capture_id },
            runtime_refresh_id: None,
            declaration_relationships: Vec::new(),
            enum_references: Vec::new(),
            registry_walks: SdkSnapshot::default().registry_walks,
            packages: BTreeMap::from([(
                "Engine".into(),
                SdkPackage {
                    classes: vec![
                        aggregate("Actor", "AActor", None, 0x20, 0x80, Vec::new()),
                        aggregate("Pawn", "APawn", Some("AActor"), 0x80, 0x90, Vec::new()),
                        aggregate(
                            "ActorComponent",
                            "UActorComponent",
                            None,
                            0x20,
                            0x60,
                            Vec::new(),
                        ),
                    ],
                    structs: Vec::new(),
                    enums: Vec::new(),
                },
            )]),
            bootstrap_discoveries: Vec::new(),
            runtime_discoveries: Vec::new(),
            runtime_request: crate::runtime_selection::RuntimeDiscoveryRequest::empty(),
            runtime_target_outcomes: Vec::new(),
        };

        let addresses = captured_class_addresses(&snapshot, &objects, "Engine", "Actor").unwrap();

        assert_eq!(
            addresses,
            BTreeSet::from([actor_class.addr, pawn_class.addr])
        );
        assert_eq!(
            captured_instance_addresses(&snapshot, &objects, "Engine", "Actor").unwrap(),
            vec![actor_instance.addr, pawn_instance.addr]
        );
    }

    #[test]
    fn captured_class_addresses_include_generated_asset_package_subclasses() {
        let engine_package = object(0x1_0000, 0, "/Script/Engine");
        let asset_package = object(0x1_0100, 0, "/Game/Blueprints/Lobby/BP_LobbyCharacterPivot");
        let actor_class = ObjectInfo {
            outer_ptr: engine_package.addr,
            ..object(0x1_1000, 0, "Actor")
        };
        let generated_class = ObjectInfo {
            outer_ptr: asset_package.addr,
            ..object(0x1_2000, 0, "BP_LobbyCharacterPivot_C")
        };
        let objects = ObjectSnapshot::from_objects(vec![
            engine_package,
            asset_package,
            actor_class.clone(),
            generated_class.clone(),
        ]);
        let mut generated = aggregate(
            "BP_LobbyCharacterPivot_C",
            "ABP_LobbyCharacterPivot_C",
            Some("AActor"),
            0x80,
            0x90,
            Vec::new(),
        );
        generated.package = "/Game/Blueprints/Lobby/BP_LobbyCharacterPivot".into();
        generated.metaclass = "BlueprintGeneratedClass".into();
        let (build, capture_id) = provenance();
        let snapshot = SdkSnapshot {
            schema_version: SDK_INDEX_SCHEMA_VERSION,
            authority_model: crate::sdk_snapshot::SdkAuthorityModel::CurrentInvocationSemantic,
            provenance: SdkProvenance { build, capture_id },
            runtime_refresh_id: None,
            declaration_relationships: Vec::new(),
            enum_references: Vec::new(),
            registry_walks: SdkSnapshot::default().registry_walks,
            packages: BTreeMap::from([
                (
                    "Engine".into(),
                    SdkPackage {
                        classes: vec![aggregate("Actor", "AActor", None, 0x20, 0x80, Vec::new())],
                        structs: Vec::new(),
                        enums: Vec::new(),
                    },
                ),
                (
                    "/Game/Blueprints/Lobby/BP_LobbyCharacterPivot".into(),
                    SdkPackage {
                        classes: vec![generated],
                        structs: Vec::new(),
                        enums: Vec::new(),
                    },
                ),
            ]),
            bootstrap_discoveries: Vec::new(),
            runtime_discoveries: Vec::new(),
            runtime_request: crate::runtime_selection::RuntimeDiscoveryRequest::empty(),
            runtime_target_outcomes: Vec::new(),
        };

        assert_eq!(
            captured_class_addresses(&snapshot, &objects, "Engine", "Actor").unwrap(),
            BTreeSet::from([actor_class.addr, generated_class.addr])
        );
    }

    #[test]
    fn duplicate_captured_class_identity_is_not_selected_by_object_order() {
        let package = object(0x1_0000, 0, "/Script/Engine");
        let actor_a = ObjectInfo {
            outer_ptr: package.addr,
            ..object(0x1_1000, 0, "Actor")
        };
        let actor_b = ObjectInfo {
            outer_ptr: package.addr,
            ..object(0x1_2000, 0, "Actor")
        };
        let objects = ObjectSnapshot::from_objects(vec![package, actor_a, actor_b]);
        let (build, capture_id) = provenance();
        let snapshot = SdkSnapshot {
            schema_version: SDK_INDEX_SCHEMA_VERSION,
            authority_model: crate::sdk_snapshot::SdkAuthorityModel::CurrentInvocationSemantic,
            provenance: SdkProvenance { build, capture_id },
            runtime_refresh_id: None,
            declaration_relationships: Vec::new(),
            enum_references: Vec::new(),
            registry_walks: SdkSnapshot::default().registry_walks,
            packages: BTreeMap::from([(
                "Engine".into(),
                SdkPackage {
                    classes: vec![aggregate("Actor", "AActor", None, 0x20, 0x80, Vec::new())],
                    structs: Vec::new(),
                    enums: Vec::new(),
                },
            )]),
            bootstrap_discoveries: Vec::new(),
            runtime_discoveries: Vec::new(),
            runtime_request: crate::runtime_selection::RuntimeDiscoveryRequest::empty(),
            runtime_target_outcomes: Vec::new(),
        };

        let error = captured_class_addresses(&snapshot, &objects, "Engine", "Actor")
            .unwrap_err()
            .to_string();

        assert!(error.contains("2 objects with exact class identity"));
    }

    fn selected_pointer_fixture(
        offset: u32,
    ) -> (FakeMemory, ObjectSnapshot, SdkSnapshot, Vec<u64>, Vec<u64>) {
        let package = object(0x1_0000, 0, "/Script/Engine");
        let controller_class = ObjectInfo {
            outer_ptr: package.addr,
            ..object(0x1_1000, 0, "PlayerController")
        };
        let pawn_class = ObjectInfo {
            outer_ptr: package.addr,
            ..object(0x1_2000, 0, "Pawn")
        };
        let controllers = vec![0x2_0000, 0x2_1000];
        let pawns = vec![0x2_4000, 0x2_5000];
        let objects = ObjectSnapshot::from_objects(vec![
            package,
            controller_class.clone(),
            pawn_class.clone(),
            object(controllers[0], controller_class.addr, "ControllerA"),
            object(controllers[1], controller_class.addr, "ControllerB"),
            object(pawns[0], pawn_class.addr, "PawnA"),
            object(pawns[1], pawn_class.addr, "PawnB"),
        ]);
        let mut memory = FakeMemory::new();
        for (controller, pawn) in controllers.iter().zip(&pawns) {
            memory.write_u64(*controller + u64::from(offset), *pawn);
        }
        let (build, capture_id) = provenance();
        let pawn_identity = AggregateIdentity {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: "Pawn".into(),
        };
        let snapshot = SdkSnapshot {
            schema_version: SDK_INDEX_SCHEMA_VERSION,
            authority_model: crate::sdk_snapshot::SdkAuthorityModel::CurrentInvocationSemantic,
            provenance: SdkProvenance { build, capture_id },
            runtime_refresh_id: None,
            declaration_relationships: Vec::new(),
            enum_references: Vec::new(),
            registry_walks: SdkSnapshot::default().registry_walks,
            packages: BTreeMap::from([(
                "Engine".into(),
                SdkPackage {
                    classes: vec![
                        aggregate(
                            "PlayerController",
                            "APlayerController",
                            None,
                            0x20,
                            0x100,
                            vec![typed_property(
                                "AcknowledgedPawn",
                                "APawn*",
                                offset,
                                8,
                                BoundaryKind::UObjectReference,
                                Some(pawn_identity),
                            )],
                        ),
                        aggregate("Pawn", "APawn", None, 0x20, 0x80, vec![]),
                    ],
                    ..SdkPackage::default()
                },
            )]),
            bootstrap_discoveries: vec![],
            runtime_discoveries: vec![],
            runtime_request: crate::runtime_selection::RuntimeDiscoveryRequest::empty(),
            runtime_target_outcomes: vec![],
        };
        (memory, objects, snapshot, controllers, pawns)
    }

    fn acknowledged_pawn_spec() -> SelectedPointerMemberSpec<'static> {
        SelectedPointerMemberSpec {
            id: RuntimeOffsetId::AcknowledgedPawn,
            declaration_owner: "PlayerController",
            property: "AcknowledgedPawn",
            source_class: "PlayerController",
            target_class: "Pawn",
            source_role: RuntimePathRole::PlayerController,
            destination_role: RuntimePathRole::AcknowledgedPawn,
            minimum_non_null_samples: 1,
            require_terminal_outer_reaches_source: false,
        }
    }

    fn controller_pawn_spec() -> SelectedPointerMemberSpec<'static> {
        SelectedPointerMemberSpec {
            id: RuntimeOffsetId::ControllerPawn,
            declaration_owner: "Controller",
            property: "Pawn",
            source_class: "PlayerController",
            target_class: "Pawn",
            source_role: RuntimePathRole::PlayerController,
            destination_role: RuntimePathRole::ControllerPawn,
            minimum_non_null_samples: 1,
            require_terminal_outer_reaches_source: false,
        }
    }

    #[test]
    fn reflected_pawn_member_offsets_do_not_require_live_terminal_samples() {
        let (_, _, mut snapshot, _, _) = selected_pointer_fixture(0x40);
        let engine = snapshot.packages.get_mut("Engine").unwrap();
        let acknowledged = &mut engine.classes[0].properties[0];
        acknowledged.name = "*f354dd8dab".into();
        acknowledged.property_class = "EncryptedObjectProperty".into();
        acknowledged.cpp_type = "TEncryptedObjectPtr<APawn>".into();
        acknowledged.element_size = 16;
        acknowledged.size = 16;

        let mut controller = engine.classes[0].clone();
        controller.name = "Controller".into();
        controller.cpp_name = "AController".into();
        controller.properties[0].name = "Pawn".into();
        controller.properties[0].offset = 0x58;
        engine.classes.push(controller);

        for (spec, expected_offset) in [
            (acknowledged_pawn_spec(), 0x40),
            (controller_pawn_spec(), 0x58),
        ] {
            let discovery = discover_reflected_pointer_member(&snapshot, spec);
            assert_eq!(
                discovery.record.outcome.value(),
                Some(&RuntimeDiscoveryValue::MemberOffset {
                    offset: expected_offset,
                })
            );
            assert!(discovery.terminal_addresses.is_empty());
            assert!(discovery.debug_candidates.is_empty());
            assert_eq!(
                discovery.record.path.as_ref().unwrap().edges[0].pointer_recipe,
                RuntimePointerRecipe::CurrentInvocationXe
            );
            assert!(
                discovery
                    .record
                    .dependencies
                    .iter()
                    .any(|dependency| matches!(
                        &dependency.discovery,
                        DiscoveryReference::ExactDeclaration(selector)
                            if selector.owner == spec.declaration_owner
                                && (selector.property == spec.property
                                    || (spec.id == RuntimeOffsetId::AcknowledgedPawn
                                        && selector.property == "*f354dd8dab"))
                    ))
            );
            assert!(
                discovery
                    .record
                    .dependencies
                    .iter()
                    .all(|dependency| !matches!(
                        dependency.discovery,
                        DiscoveryReference::Runtime(RuntimeOffsetId::PlayerController)
                    ))
            );
        }
    }

    #[test]
    fn selected_pointer_member_follows_relocated_exact_declaration() {
        for offset in [0x20, 0x68] {
            let (memory, objects, snapshot, controllers, pawns) = selected_pointer_fixture(offset);
            let discovery = discover_selected_pointer_member(
                &memory,
                &IdentityDecrypt,
                &objects,
                &snapshot,
                &controllers,
                acknowledged_pawn_spec(),
            );
            assert_eq!(
                discovery.record.outcome.value(),
                Some(&RuntimeDiscoveryValue::MemberOffset { offset })
            );
            assert_eq!(discovery.terminal_addresses, pawns);
            assert_eq!(
                discovery.record.path.as_ref().unwrap().edges[0].pointer_recipe,
                RuntimePointerRecipe::Raw
            );
        }
    }

    #[test]
    fn acknowledged_pawn_uses_unique_encrypted_pawn_fingerprint_when_name_is_raw() {
        let (memory, objects, mut snapshot, controllers, pawns) = selected_pointer_fixture(0x40);
        let property = &mut snapshot.packages.get_mut("Engine").unwrap().classes[0].properties[0];
        property.name = "*f354dd8dab".into();
        property.property_class = "EncryptedObjectProperty".into();
        property.cpp_type = "TEncryptedObjectPtr<APawn>".into();
        property.element_size = 16;
        property.size = 16;

        let discovery = discover_selected_pointer_member(
            &memory,
            &IdentityDecrypt,
            &objects,
            &snapshot,
            &controllers,
            acknowledged_pawn_spec(),
        );

        assert!(matches!(
            discovery.record.outcome,
            DiscoveryOutcome::Unique { .. }
        ));
        assert_eq!(discovery.terminal_addresses, pawns);
        assert!(matches!(
            &discovery.record.dependencies[0].discovery,
            DiscoveryReference::ExactDeclaration(selector)
                if selector.property == "*f354dd8dab"
        ));
    }

    #[test]
    fn duplicate_encrypted_pawn_fingerprints_remain_ambiguous() {
        let (memory, objects, mut snapshot, controllers, _) = selected_pointer_fixture(0x40);
        let properties = &mut snapshot.packages.get_mut("Engine").unwrap().classes[0].properties;
        properties[0].name = "*f354dd8dab".into();
        properties[0].property_class = "EncryptedObjectProperty".into();
        properties[0].cpp_type = "TEncryptedObjectPtr<APawn>".into();
        properties[0].element_size = 16;
        properties[0].size = 16;
        let mut duplicate = properties[0].clone();
        duplicate.name = "*anotherraw".into();
        properties.push(duplicate);

        let discovery = discover_selected_pointer_member(
            &memory,
            &IdentityDecrypt,
            &objects,
            &snapshot,
            &controllers,
            acknowledged_pawn_spec(),
        );

        assert!(matches!(
            discovery.record.outcome,
            DiscoveryOutcome::Ambiguous { .. }
        ));
        assert_eq!(discovery.record.accounting.viable, 2);
        assert!(discovery.record.dependencies.is_empty());
    }

    #[test]
    fn selected_pointer_member_accepts_xe_and_rejects_null_only_state() {
        let offset = 0x40;
        let (mut memory, objects, snapshot, controllers, pawns) = selected_pointer_fixture(offset);
        for (controller, pawn) in controllers.iter().zip(&pawns) {
            memory.write_u64(*controller + u64::from(offset), encrypt_test_pointer(*pawn));
        }
        let discovery = discover_selected_pointer_member(
            &memory,
            &TestPointerDecrypt,
            &objects,
            &snapshot,
            &controllers,
            acknowledged_pawn_spec(),
        );
        assert_eq!(
            discovery.record.path.as_ref().unwrap().edges[0].pointer_recipe,
            RuntimePointerRecipe::CurrentInvocationXe
        );

        memory.write_u64(controllers[0] + u64::from(offset), 0);
        let sparse = discover_selected_pointer_member(
            &memory,
            &TestPointerDecrypt,
            &objects,
            &snapshot,
            &controllers,
            acknowledged_pawn_spec(),
        );
        assert!(matches!(
            sparse.record.outcome,
            DiscoveryOutcome::Unique { .. }
        ));
        assert_eq!(sparse.terminal_addresses, vec![pawns[1]]);

        for controller in &controllers {
            memory.write_u64(*controller + u64::from(offset), 0);
        }
        let missing = discover_selected_pointer_member(
            &memory,
            &TestPointerDecrypt,
            &objects,
            &snapshot,
            &controllers,
            acknowledged_pawn_spec(),
        );
        assert!(matches!(
            missing.record.outcome,
            DiscoveryOutcome::Missing { .. }
        ));
        assert!(missing.record.path.is_none());
    }

    #[test]
    fn selected_pointer_member_keeps_duplicate_exact_declarations_ambiguous_and_serializable() {
        let (memory, objects, mut snapshot, controllers, _) = selected_pointer_fixture(0x40);
        let duplicate = snapshot.packages["Engine"].classes[0].properties[0].clone();
        snapshot.packages.get_mut("Engine").unwrap().classes[0]
            .properties
            .push(duplicate);
        let discovery = discover_selected_pointer_member(
            &memory,
            &IdentityDecrypt,
            &objects,
            &snapshot,
            &controllers,
            acknowledged_pawn_spec(),
        );
        assert!(matches!(
            discovery.record.outcome,
            DiscoveryOutcome::Ambiguous { .. }
        ));
        assert_eq!(discovery.record.accounting.viable, 2);
        let refresh_id =
            crate::sdk_snapshot::RuntimeRefreshId::new("runtime-refresh-offset-test-v1").unwrap();
        snapshot.runtime_discoveries.push(discovery.record);
        snapshot.bind_runtime_refresh_epoch(refresh_id);
        snapshot.populate_test_declaration_relationships();
        snapshot.verify().unwrap();
    }

    #[test]
    fn selected_root_member_requires_distinct_actors_and_matching_outer_ownership() {
        let fixture = |wrong_outer: bool| {
            let package = object(0x1_0000, 0, "/Script/Engine");
            let actor_class = ObjectInfo {
                outer_ptr: package.addr,
                ..object(0x1_1000, 0, "Actor")
            };
            let scene_class = ObjectInfo {
                outer_ptr: package.addr,
                ..object(0x1_2000, 0, "SceneComponent")
            };
            let actors = vec![0x2_0000, 0x2_1000];
            let roots = vec![0x2_4000, 0x2_5000];
            let root_a = ObjectInfo {
                outer_ptr: actors[0],
                ..object(roots[0], scene_class.addr, "RootA")
            };
            let root_b = ObjectInfo {
                outer_ptr: if wrong_outer { actors[0] } else { actors[1] },
                ..object(roots[1], scene_class.addr, "RootB")
            };
            let objects = ObjectSnapshot::from_objects(vec![
                package,
                actor_class.clone(),
                scene_class.clone(),
                object(actors[0], actor_class.addr, "ActorA"),
                object(actors[1], actor_class.addr, "ActorB"),
                root_a,
                root_b,
            ]);
            let mut memory = FakeMemory::new();
            for (actor, root) in actors.iter().zip(&roots) {
                memory.write_u64(*actor + 0x40, *root);
            }
            let (build, capture_id) = provenance();
            let snapshot = SdkSnapshot {
                schema_version: SDK_INDEX_SCHEMA_VERSION,
                authority_model: crate::sdk_snapshot::SdkAuthorityModel::CurrentInvocationSemantic,
                provenance: SdkProvenance { build, capture_id },
                runtime_refresh_id: None,
                declaration_relationships: Vec::new(),
                enum_references: Vec::new(),
                registry_walks: SdkSnapshot::default().registry_walks,
                packages: BTreeMap::from([(
                    "Engine".into(),
                    SdkPackage {
                        classes: vec![
                            aggregate(
                                "Actor",
                                "AActor",
                                None,
                                0x20,
                                0x100,
                                vec![typed_property(
                                    "RootComponent",
                                    "USceneComponent*",
                                    0x40,
                                    8,
                                    BoundaryKind::UObjectReference,
                                    Some(AggregateIdentity {
                                        package: "Engine".into(),
                                        owner_kind: AggregateKind::Class,
                                        owner: "SceneComponent".into(),
                                    }),
                                )],
                            ),
                            aggregate(
                                "SceneComponent",
                                "USceneComponent",
                                None,
                                0x20,
                                0x80,
                                vec![],
                            ),
                        ],
                        ..SdkPackage::default()
                    },
                )]),
                bootstrap_discoveries: vec![],
                runtime_discoveries: vec![],
                runtime_request: crate::runtime_selection::RuntimeDiscoveryRequest::empty(),
                runtime_target_outcomes: vec![],
            };
            (memory, objects, snapshot, actors)
        };
        let spec = || SelectedPointerMemberSpec {
            id: RuntimeOffsetId::RootComponent,
            declaration_owner: "Actor",
            property: "RootComponent",
            source_class: "Actor",
            target_class: "SceneComponent",
            source_role: RuntimePathRole::Actor,
            destination_role: RuntimePathRole::RootComponent,
            minimum_non_null_samples: 2,
            require_terminal_outer_reaches_source: true,
        };

        let (memory, objects, snapshot, actors) = fixture(false);
        let accepted = discover_selected_pointer_member(
            &memory,
            &IdentityDecrypt,
            &objects,
            &snapshot,
            &actors,
            spec(),
        );
        assert!(matches!(
            accepted.record.outcome,
            DiscoveryOutcome::Unique { .. }
        ));
        let duplicate = discover_selected_pointer_member(
            &memory,
            &IdentityDecrypt,
            &objects,
            &snapshot,
            &[actors[0], actors[0]],
            spec(),
        );
        assert!(matches!(
            duplicate.record.outcome,
            DiscoveryOutcome::Missing { .. }
        ));

        let (memory, objects, snapshot, actors) = fixture(true);
        let wrong_owner = discover_selected_pointer_member(
            &memory,
            &IdentityDecrypt,
            &objects,
            &snapshot,
            &actors,
            spec(),
        );
        assert!(matches!(
            wrong_owner.record.outcome,
            DiscoveryOutcome::Missing { .. }
        ));
    }

    #[test]
    fn selected_pointer_member_keeps_two_valid_decodings_ambiguous() {
        struct AlternateDecrypt;
        impl PointerDecrypt for AlternateDecrypt {
            fn decrypt_ptr(&self, value: u64) -> u64 {
                value ^ 0x1_0000
            }
        }
        let offset = 0x40;
        let (mut memory, mut objects, snapshot, controllers, pawns) =
            selected_pointer_fixture(offset);
        let alternate_pawns = pawns.iter().map(|pawn| pawn ^ 0x1_0000).collect::<Vec<_>>();
        let pawn_class = objects.get(pawns[0]).unwrap().class_ptr;
        let mut retained = objects.objects.clone();
        retained.extend(
            alternate_pawns
                .iter()
                .enumerate()
                .map(|(index, address)| object(*address, pawn_class, &format!("AltPawn{index}"))),
        );
        objects = ObjectSnapshot::from_objects(retained);
        for (controller, pawn) in controllers.iter().zip(&pawns) {
            memory.write_u64(*controller + u64::from(offset), *pawn);
        }
        let discovery = discover_selected_pointer_member(
            &memory,
            &AlternateDecrypt,
            &objects,
            &snapshot,
            &controllers,
            acknowledged_pawn_spec(),
        );
        assert!(matches!(
            discovery.record.outcome,
            DiscoveryOutcome::Ambiguous { .. }
        ));
        assert!(discovery.record.path.is_none());
    }
}
