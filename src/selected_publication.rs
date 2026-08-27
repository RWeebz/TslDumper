//! Transactional publication for the Combined Selected Offset Catalog.
//!
//! One physical artifact contains mandatory Core and Core Supporting output
//! alongside accepted caller-selected items. Property aliases retain exact SDK
//! authority; native runtime aliases exist only when their complete selected
//! target recipe was accepted.

use crate::offset_generator::{
    ExternalConsumerAuthorityClass, ExternalConsumerCompatibility,
    ExternalConsumerCoverageContract, ExternalConsumerCoverageMapping,
    ExternalConsumerMissingAuthority, FNameDecoderRole, GeneratedDecoderFunction,
    ReflectionSelector, SelectionManifest, TArrayMember, classify_manifest,
    external_coverage_placeholder_items, external_coverage_required_items,
    external_suspicious_candidate_path, resolve_fname_decoders,
    validate_external_consumer_coverage, validate_generated_decoder_function,
    validate_manifest_for_generation,
};
use crate::runtime_publication::{
    AuthorityEvidence, AuthorityKind, GNamesRootRecipe, GObjectsRegistryRecipe, HexU8, HexU32,
    HexU64, OFFSETS_PROVENANCE_SCHEMA_VERSION, OffsetsProvenance, PointerDecoding, Published,
    PublishedBuildIdentity, RootOperation,
};
use crate::runtime_selection::{
    RuntimeDiscoveryRequest, RuntimeDiscoveryTargetId, RuntimeTargetBlocker,
};
use crate::sdk_snapshot::{
    BootstrapDiscoveryId, BootstrapDiscoveryRecord, BoundaryKind, BuildIdentity, CaptureId,
    CoordinateKind, DiscoveryStatus, ReviewedBuildPinnedAuthority, RuntimeArrayOwner,
    RuntimeDiscoveryValue, RuntimeOffsetId, RuntimePathLocation, RuntimePathRecipe,
    RuntimePathRole, RuntimePointerRecipe, RuntimeRefreshId, RuntimeTargetRecipe,
    RuntimeTransitionKind, SdkAuthorityModel, SdkProvenance, SdkSelector, SdkSnapshot,
    SemanticAnchor, UObjectLayoutEvidence, UObjectLayoutValue, ValidationEvidence,
};
use crate::selected_layout::{
    CORE_ITEMS, DECRYPT_NAME_INDEX, DECRYPT_NAME_NUMBER, SelectedOffsetLayout,
};
use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub const SELECTED_PROVENANCE_SCHEMA_VERSION: u32 = 17;
pub const SELECTED_DISCOVERY_REPORT_SCHEMA_VERSION: u32 = 7;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectedOffsetCatalog {
    pub schema_version: u32,
    pub artifact_kind: SelectedArtifactKind,
    pub authority_model: SdkAuthorityModel,
    pub build: PublishedBuildIdentity,
    pub capture_id: CaptureId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime_refresh_id: Option<RuntimeRefreshId>,
    pub request: RuntimeDiscoveryRequest,
    pub availability: Vec<SelectedTargetAvailability>,
    pub layout: SelectedOffsetLayout,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_consumer_coverage: Option<ExternalConsumerCoverageContract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub core: Option<CombinedCoreSection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub core_supporting: Option<CombinedCoreSupportingSection>,
    #[serde(rename = "selected")]
    pub items: Vec<SelectedCatalogItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectedArtifactKind {
    CombinedSelectedOffsetCatalog,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CombinedCoreSection {
    #[serde(rename = "XENUINE_DECRYPT")]
    pub xenuine_decrypt: Published<HexU32>,
    #[serde(rename = "UWORLD")]
    pub uworld: Published<HexU32>,
    #[serde(rename = "GNAMES")]
    pub gnames: Published<GNamesRootRecipe>,
    #[serde(rename = "CHUNK_SIZE")]
    pub chunk_size: Published<HexU32>,
    #[serde(rename = "GOBJECTS")]
    pub gobjects: Published<GObjectsRegistryRecipe>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CombinedCoreSupportingSection {
    #[serde(rename = "GNAMES_INNER_STORAGE")]
    pub gnames_inner_storage: CoreSupportingProjection,
    #[serde(rename = "GNAMES_PTR_READ")]
    pub gnames_ptr_read: CoreSupportingProjection,
    #[serde(rename = "GOBJECTS_ARRAY_STORAGE")]
    pub gobjects_array_storage: CoreSupportingProjection,
    #[serde(rename = "GOBJECTS_COUNT_STORAGE")]
    pub gobjects_count_storage: CoreSupportingProjection,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoreSupportingProjection {
    pub coordinate: CoordinateKind,
    pub authority: AuthorityKind,
    pub value: HexU32,
    pub derived_from: String,
    pub role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume_operation: Option<u32>,
    pub provenance: AuthorityEvidence,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectedTargetAvailability {
    pub target: RuntimeDiscoveryTargetId,
    pub status: DiscoveryStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SelectedCatalogItem {
    Alias {
        name: String,
        value: HexU64,
        coordinate: CoordinateKind,
        offset_kind: SelectedOffsetKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bool_mask: Option<PublishedPropertyBoolMask>,
        authority: SelectedAliasAuthority,
    },
    Recipe {
        name: String,
        target: RuntimeDiscoveryTargetId,
        dependencies: Vec<RuntimeDiscoveryTargetId>,
        recipe: PublishedTargetRecipe,
    },
    Projection {
        name: String,
        value: HexU32,
        source: SelectedProjectionSource,
    },
    Decoder {
        function: GeneratedDecoderFunction,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectedOffsetKind {
    PropertyOffset,
    NativeOffset,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublishedPropertyBoolMask {
    pub name: String,
    pub value: HexU8,
}

impl SelectedCatalogItem {
    fn name(&self) -> &str {
        match self {
            Self::Alias { name, .. }
            | Self::Recipe { name, .. }
            | Self::Projection { name, .. } => name,
            Self::Decoder { function } => &function.name,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SelectedProjectionSource {
    UObjectLayout {
        member: UObjectLayoutMember,
        evidence: Box<UObjectLayoutEvidence>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UObjectLayoutMember {
    NameIndex,
    Outer,
    Class,
    NameNumber,
}

impl UObjectLayoutMember {
    fn from_output_name(name: &str) -> Option<Self> {
        match name {
            "OBJECT_ID" => Some(Self::NameIndex),
            "OBJECT_OUTER" => Some(Self::Outer),
            "OBJECT_CLASS" => Some(Self::Class),
            "OBJECT_NAME_NUMBER" => Some(Self::NameNumber),
            _ => None,
        }
    }

    fn output_name(self) -> &'static str {
        match self {
            Self::NameIndex => "OBJECT_ID",
            Self::Outer => "OBJECT_OUTER",
            Self::Class => "OBJECT_CLASS",
            Self::NameNumber => "OBJECT_NAME_NUMBER",
        }
    }

    fn offset(self, layout: &UObjectLayoutValue) -> u32 {
        match self {
            Self::NameIndex => layout.name_index_offset,
            Self::Outer => layout.outer_offset,
            Self::Class => layout.class_offset,
            Self::NameNumber => layout.name_number_offset,
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::NameIndex => "name-index input",
            Self::Outer => "outer pointer",
            Self::Class => "class pointer",
            Self::NameNumber => "name-number input",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "authority", rename_all = "snake_case", deny_unknown_fields)]
pub enum SelectedAliasAuthority {
    PropertyOffsetAlias {
        source: SelectedPropertyAliasSource,
        path: Vec<SdkSelector>,
        component_offsets: Vec<HexU32>,
        #[serde(default)]
        deprecated: bool,
    },
    TArrayMemberAlias {
        source: SelectedPropertyAliasSource,
        path: Vec<SdkSelector>,
        component_offsets: Vec<HexU32>,
        member: TArrayMember,
    },
    RuntimeOffsetAlias {
        target: RuntimeDiscoveryTargetId,
        discovery: RuntimeOffsetId,
        edge_index: u32,
    },
    RuntimeOffsetCompositionAlias {
        target: RuntimeDiscoveryTargetId,
        discovery: RuntimeOffsetId,
        edge_indices: Vec<u32>,
    },
    ReviewedBuildPinned {
        binding: ReviewedBuildPinnedAuthority,
        capture_id: CaptureId,
        path: Vec<SdkSelector>,
        component_offsets: Vec<HexU32>,
    },
    ReviewedBuildPinnedTArrayMember {
        binding: ReviewedBuildPinnedAuthority,
        capture_id: CaptureId,
        path: Vec<SdkSelector>,
        component_offsets: Vec<HexU32>,
        member: TArrayMember,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SelectedPropertyAliasSource {
    #[serde(rename = "gobjects_reflection")]
    GObjectsReflection,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum PublishedPathLocation {
    ModuleRva(HexU32),
    StorageRva(HexU32),
    MemberOffset(HexU32),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublishedPathEdge {
    pub source: RuntimePathRole,
    pub destination: RuntimePathRole,
    pub location: PublishedPathLocation,
    #[serde(rename = "pointer_decoding")]
    pub pointer_recipe: RuntimePointerRecipe,
    pub transition: RuntimeTransitionKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublishedArrayGeometry {
    pub owner: RuntimeArrayOwner,
    pub field_offset: HexU32,
    pub data_member_offset: HexU32,
    pub count_member_offset: HexU32,
    pub capacity_member_offset: HexU32,
    #[serde(rename = "data_decoding")]
    pub data_recipe: RuntimePointerRecipe,
    #[serde(rename = "element_decoding")]
    pub element_recipe: RuntimePointerRecipe,
    pub element_index: Option<HexU32>,
    pub element_destination: RuntimePathRole,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublishedPathRecipe {
    pub edges: Vec<PublishedPathEdge>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub array: Option<PublishedArrayGeometry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublishedPathAlternative {
    pub discovery: RuntimeOffsetId,
    pub consumption_order: u8,
    pub path: PublishedPathRecipe,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "target", rename_all = "snake_case", deny_unknown_fields)]
pub enum PublishedTargetRecipe {
    ActorList {
        path: PublishedPathRecipe,
    },
    ActorGcList {
        path: PublishedPathRecipe,
    },
    PlayerController {
        game_instance: PublishedPathRecipe,
        local_players: PublishedPathRecipe,
        player_controller: PublishedPathRecipe,
    },
    LocalPawn {
        alternatives: Vec<PublishedPathAlternative>,
    },
    CameraManager {
        path: PublishedPathRecipe,
    },
    RootComponent {
        path: PublishedPathRecipe,
    },
    ComponentTransform {
        component_to_world: PublishedPathRecipe,
        root_component_translation: PublishedPathRecipe,
    },
    ProjectileExplodeState {
        path: PublishedPathRecipe,
    },
    ItemDefinition {
        path: PublishedPathRecipe,
    },
}

impl From<&RuntimePathRecipe> for PublishedPathRecipe {
    fn from(path: &RuntimePathRecipe) -> Self {
        Self {
            edges: path
                .edges
                .iter()
                .map(|edge| PublishedPathEdge {
                    source: edge.source,
                    destination: edge.destination,
                    location: match edge.location {
                        RuntimePathLocation::ModuleRva(value) => {
                            PublishedPathLocation::ModuleRva(HexU32(value))
                        }
                        RuntimePathLocation::StorageRva(value) => {
                            PublishedPathLocation::StorageRva(HexU32(value))
                        }
                        RuntimePathLocation::MemberOffset(value) => {
                            PublishedPathLocation::MemberOffset(HexU32(value))
                        }
                    },
                    pointer_recipe: edge.pointer_recipe,
                    transition: edge.transition,
                })
                .collect(),
            array: path.array.as_ref().map(|array| {
                let array_destination = path
                    .edges
                    .iter()
                    .find(|edge| edge.transition == RuntimeTransitionKind::Array)
                    .map(|edge| edge.destination);
                PublishedArrayGeometry {
                    owner: array.owner,
                    field_offset: HexU32(array.field_offset),
                    data_member_offset: HexU32(array.data_member_offset),
                    count_member_offset: HexU32(array.count_member_offset),
                    capacity_member_offset: HexU32(array.capacity_member_offset),
                    data_recipe: array.data_recipe,
                    element_recipe: array.element_recipe,
                    element_index: (array_destination == Some(RuntimePathRole::LocalPlayers))
                        .then_some(HexU32(0)),
                    element_destination: match array_destination {
                        Some(RuntimePathRole::LocalPlayers) => RuntimePathRole::LocalPlayer,
                        Some(RuntimePathRole::ActorArray | RuntimePathRole::ActorGcArray) => {
                            RuntimePathRole::Actor
                        }
                        _ => unreachable!(
                            "verified selected recipes contain only LocalPlayers and Actor arrays"
                        ),
                    },
                }
            }),
        }
    }
}

impl PublishedTargetRecipe {
    fn from_target(
        target: RuntimeDiscoveryTargetId,
        recipe: &RuntimeTargetRecipe,
    ) -> anyhow::Result<Self> {
        let published = match recipe {
            RuntimeTargetRecipe::ActorList { path } => Self::ActorList { path: path.into() },
            RuntimeTargetRecipe::ActorGcList { path, .. } => {
                Self::ActorGcList { path: path.into() }
            }
            RuntimeTargetRecipe::PlayerController {
                game_instance,
                local_players,
                player_controller,
            } => Self::PlayerController {
                game_instance: game_instance.into(),
                local_players: local_players.into(),
                player_controller: player_controller.into(),
            },
            RuntimeTargetRecipe::LocalPawn { alternatives, .. } => Self::LocalPawn {
                alternatives: alternatives
                    .iter()
                    .map(|alternative| PublishedPathAlternative {
                        discovery: alternative.discovery,
                        consumption_order: alternative.consumption_order,
                        path: (&alternative.path).into(),
                    })
                    .collect(),
            },
            RuntimeTargetRecipe::CameraManager { path, .. } => {
                Self::CameraManager { path: path.into() }
            }
            RuntimeTargetRecipe::RootComponent { path, .. } => {
                Self::RootComponent { path: path.into() }
            }
            RuntimeTargetRecipe::ComponentTransform {
                component_to_world,
                root_component_translation,
                ..
            } => Self::ComponentTransform {
                component_to_world: component_to_world.into(),
                root_component_translation: root_component_translation.into(),
            },
            RuntimeTargetRecipe::ProjectileExplodeState { path } => {
                Self::ProjectileExplodeState { path: path.into() }
            }
            RuntimeTargetRecipe::ItemDefinition { path } => {
                Self::ItemDefinition { path: path.into() }
            }
        };
        if !published_recipe_matches_target(&published, target) {
            anyhow::bail!("runtime target outcome recipe does not match target {target:?}");
        }
        Ok(published)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectedDiscoveryReport {
    pub schema_version: u32,
    pub build: PublishedBuildIdentity,
    pub capture_id: CaptureId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime_refresh_id: Option<RuntimeRefreshId>,
    pub core_complete: bool,
    pub core_detectors: Vec<SelectedCoreDetectorReport>,
    pub capture_request: RuntimeDiscoveryRequest,
    pub publication_selection: RuntimeDiscoveryRequest,
    pub live_runtime_capture_catalog: LiveRuntimeCaptureCatalog,
    pub target_outcomes: Vec<SelectedTargetReport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_consumer_coverage: Option<ExternalConsumerCoverageReport>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LiveRuntimeCaptureCatalog {
    pub eager_targets: Vec<LiveRuntimeCaptureTargetCatalogEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LiveRuntimeCaptureTargetCatalogEntry {
    pub target: RuntimeDiscoveryTargetId,
    pub target_status: DiscoveryStatus,
    pub selected_for_publication: bool,
    pub required_discoveries: Vec<LiveRuntimeCaptureDiscoveryCatalogEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LiveRuntimeCaptureDiscoveryCatalogEntry {
    pub discovery: RuntimeOffsetId,
    pub status: DiscoveryStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalConsumerCoverageReport {
    pub contract_version: u32,
    pub entries: Vec<ExternalConsumerCoverageResult>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalConsumerCoverageResult {
    pub external_name: String,
    #[serde(flatten)]
    pub mapping: ExternalConsumerCoverageMapping,
    pub outcome: ExternalConsumerCoverageOutcome,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub enum ExternalConsumerCoverageOutcome {
    Accepted {
        emitted_items: Vec<String>,
    },
    Unresolved {
        discovery_status: DiscoveryStatus,
        missing_authority: ExternalConsumerMissingAuthority,
        diagnostic: String,
    },
    Suspicious {
        emitted_candidate_items: Vec<String>,
        discovery_status: DiscoveryStatus,
        missing_authority: ExternalConsumerMissingAuthority,
        diagnostic: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectedCoreDetectorReport {
    pub discovery: String,
    pub status: DiscoveryStatus,
    pub accounting: crate::sdk_snapshot::CandidateAccounting,
    pub accepted_evidence: Vec<SemanticAnchor>,
    pub predicates: Vec<ValidationEvidence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rejection_summary: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectedTargetReport {
    pub target: RuntimeDiscoveryTargetId,
    pub status: DiscoveryStatus,
    pub accounting: crate::sdk_snapshot::CandidateAccounting,
    pub dependencies: Vec<RuntimeDiscoveryTargetId>,
    pub dependency_status: Vec<SelectedTargetAvailability>,
    pub blocked_by: Vec<RuntimeTargetBlocker>,
    pub accepted_evidence: Vec<SemanticAnchor>,
    pub predicates: Vec<ValidationEvidence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rejection_summary: Option<String>,
}

pub fn generate_artifacts(
    snapshot: &SdkSnapshot,
    manifest: &SelectionManifest,
    rust_path: &Path,
) -> anyhow::Result<(PathBuf, PathBuf)> {
    snapshot.verify()?;
    let catalog = resolve_catalog(snapshot, manifest)?;
    let report_path = report_path_for(rust_path);
    let fixed_report = crate::runtime_publication::discovery_report(snapshot, false);
    let core_detector_names = [
        "bootstrap::Decrypt",
        "bootstrap::GNames",
        "bootstrap::GObjects",
        "runtime::GWorld",
    ];
    let report = SelectedDiscoveryReport {
        schema_version: SELECTED_DISCOVERY_REPORT_SCHEMA_VERSION,
        build: selected_build(snapshot),
        capture_id: snapshot.provenance.capture_id.clone(),
        runtime_refresh_id: snapshot.runtime_refresh_id.clone(),
        core_complete: catalog.core.is_some(),
        core_detectors: fixed_report
            .detectors
            .into_iter()
            .filter(|detector| core_detector_names.contains(&detector.discovery.as_str()))
            .map(|detector| SelectedCoreDetectorReport {
                discovery: detector.discovery,
                status: detector.status,
                accounting: detector.accounting,
                accepted_evidence: detector.accepted_evidence,
                predicates: detector.predicates,
                rejection_summary: detector.rejection_summary,
            })
            .collect(),
        capture_request: snapshot.runtime_request.clone(),
        publication_selection: catalog.request.clone(),
        live_runtime_capture_catalog: build_live_runtime_capture_catalog(snapshot, &catalog)?,
        target_outcomes: snapshot
            .runtime_target_outcomes
            .iter()
            .map(|outcome| SelectedTargetReport {
                target: outcome.target,
                status: outcome.outcome.status(),
                accounting: outcome.accounting,
                dependencies: outcome.dependencies.clone(),
                dependency_status: outcome
                    .dependencies
                    .iter()
                    .copied()
                    .map(|target| SelectedTargetAvailability {
                        target,
                        status: prerequisite_status(snapshot, target),
                    })
                    .collect(),
                blocked_by: outcome.blocked_by.clone(),
                accepted_evidence: outcome
                    .anchors
                    .iter()
                    .map(crate::runtime_publication::redacted_anchor)
                    .collect(),
                predicates: outcome
                    .validations
                    .iter()
                    .map(crate::runtime_publication::redacted_validation)
                    .collect(),
                rejection_summary: match &outcome.outcome {
                    crate::sdk_snapshot::DiscoveryOutcome::Unique { .. } => None,
                    crate::sdk_snapshot::DiscoveryOutcome::Missing { diagnostic }
                    | crate::sdk_snapshot::DiscoveryOutcome::Ambiguous { diagnostic }
                    | crate::sdk_snapshot::DiscoveryOutcome::Unsupported { diagnostic }
                    | crate::sdk_snapshot::DiscoveryOutcome::ReadFailed { diagnostic } => {
                        Some(crate::runtime_publication::redact_hex_values(diagnostic))
                    }
                },
            })
            .collect(),
        external_consumer_coverage: catalog
            .external_consumer_coverage
            .as_ref()
            .map(|coverage| resolve_external_consumer_coverage(snapshot, &catalog, coverage))
            .transpose()?,
    };
    validate_report(&report)?;
    let report_bytes =
        serde_json::to_vec_pretty(&report).context("serialize selected Discovery Report")?;
    let rust = render_rust(&catalog)?;
    let rust = crate::generated_format::format_rust(&rust)
        .context("format generated selected-offset Rust")?;
    let runtime_sdk = render_runtime_sdk(snapshot, &catalog)?;
    let provenance = serde_json::to_vec_pretty(&catalog)
        .context("serialize selected Offset Catalog provenance")?;
    let provenance_path = provenance_path_for(rust_path);
    let runtime_sdk_path = runtime_sdk_path_for(rust_path);
    crate::sdk_snapshot::atomic_write_bundle(
        &[
            (rust_path, rust.as_slice()),
            (&provenance_path, provenance.as_slice()),
            (&report_path, report_bytes.as_slice()),
            (&runtime_sdk_path, runtime_sdk.as_slice()),
        ],
        "selected artifact bundle",
    )?;
    Ok((provenance_path, report_path))
}

fn build_live_runtime_capture_catalog(
    snapshot: &SdkSnapshot,
    catalog: &SelectedOffsetCatalog,
) -> anyhow::Result<LiveRuntimeCaptureCatalog> {
    Ok(LiveRuntimeCaptureCatalog {
        eager_targets: snapshot
            .runtime_request
            .selected_targets
            .iter()
            .copied()
            .map(|target| {
                let target_status = snapshot
                    .runtime_target_outcomes
                    .iter()
                    .find(|outcome| outcome.target == target)
                    .with_context(|| {
                        format!(
                            "eager live runtime target {target:?} has no retained target outcome"
                        )
                    })?
                    .outcome
                    .status();
                let required_discoveries = target
                    .required_discoveries()
                    .iter()
                    .copied()
                    .map(|discovery| {
                        let status = snapshot
                            .runtime_discoveries
                            .iter()
                            .find(|record| record.id == discovery)
                            .with_context(|| {
                                format!(
                                    "eager live runtime target {target:?} has no retained {discovery:?} discovery record"
                                )
                            })?
                            .outcome
                            .status();
                        Ok(LiveRuntimeCaptureDiscoveryCatalogEntry { discovery, status })
                    })
                    .collect::<anyhow::Result<Vec<_>>>()?;
                Ok(LiveRuntimeCaptureTargetCatalogEntry {
                    target,
                    target_status,
                    selected_for_publication: catalog.request.includes(target),
                    required_discoveries,
                })
            })
            .collect::<anyhow::Result<Vec<_>>>()?,
    })
}

fn prerequisite_status(
    snapshot: &SdkSnapshot,
    target: RuntimeDiscoveryTargetId,
) -> DiscoveryStatus {
    let ids = target.required_discoveries();
    let statuses = ids
        .iter()
        .filter_map(|id| {
            snapshot
                .runtime_discoveries
                .iter()
                .find(|record| record.id == *id)
                .map(|record| record.outcome.status())
        })
        .collect::<Vec<_>>();
    if statuses.len() == ids.len()
        && statuses
            .iter()
            .all(|status| *status == DiscoveryStatus::Unique)
    {
        return DiscoveryStatus::Unique;
    }
    [
        DiscoveryStatus::ReadFailed,
        DiscoveryStatus::Ambiguous,
        DiscoveryStatus::Unsupported,
        DiscoveryStatus::Missing,
    ]
    .into_iter()
    .find(|status| statuses.contains(status))
    .unwrap_or(DiscoveryStatus::Missing)
}

pub fn resolve_catalog(
    snapshot: &SdkSnapshot,
    manifest: &SelectionManifest,
) -> anyhow::Result<SelectedOffsetCatalog> {
    snapshot.verify()?;
    if let SdkAuthorityModel::ReviewedBuildPinned { binding } = &snapshot.authority_model {
        return resolve_pinned_catalog(snapshot, manifest, binding);
    }
    snapshot.verify_eager_runtime_accounting()?;
    validate_manifest_for_generation(manifest)?;
    let (core, core_supporting) = resolve_combined_core(snapshot)?;
    let request = manifest.runtime_request()?;
    if !request
        .selected_targets
        .is_subset(&snapshot.runtime_request.selected_targets)
    {
        anyhow::bail!(
            "Runtime Publication Selection contains targets that were not attempted by the enriched SDK capture"
        );
    }
    let completed_targets = snapshot
        .runtime_target_outcomes
        .iter()
        .map(|outcome| outcome.target)
        .collect::<BTreeSet<_>>();
    if completed_targets != snapshot.runtime_request.selected_targets {
        anyhow::bail!(
            "SDK index does not contain one outcome for every eagerly attempted Runtime Discovery Target"
        );
    }

    let mut items = BTreeMap::<String, SelectedCatalogItem>::new();
    let decoder_functions = resolve_fname_decoders(snapshot)?;
    for function in decoder_functions.iter().cloned() {
        insert_item(&mut items, SelectedCatalogItem::Decoder { function })?;
    }
    if let Some(coverage) = &manifest.external_consumer_coverage {
        let projection_items = coverage.uobject_layout_projection_items();
        if !projection_items.is_empty() {
            let evidence = resolve_uobject_layout_evidence(snapshot)?;
            let layout = evidence
                .outcome
                .value()
                .context("External Consumer Coverage requires a unique UObject layout")?;
            for name in projection_items {
                let member = UObjectLayoutMember::from_output_name(&name)
                    .context("External Consumer Coverage has an unknown UObject projection")?;
                insert_item(
                    &mut items,
                    SelectedCatalogItem::Projection {
                        name,
                        value: HexU32(member.offset(layout)),
                        source: SelectedProjectionSource::UObjectLayout {
                            member,
                            evidence: Box::new(evidence.clone()),
                        },
                    },
                )?;
            }
        }
    }
    let resolutions = classify_manifest(snapshot, manifest);
    for (selection, resolution) in manifest.reflection.iter().zip(resolutions) {
        if !manifest.layout.is_enabled(&selection.name) {
            continue;
        }
        if !resolution.can_generate() {
            anyhow::bail!(
                "selected Property Offset Alias {} is {}: {}",
                selection.name,
                resolution.status,
                resolution.reason.as_deref().unwrap_or("unresolved")
            );
        }
        let (bool_mask, authority, offset_kind) = match &selection.selector {
            ReflectionSelector::ExactPath { path } => (
                resolve_selected_bool_mask(snapshot, selection, path)?,
                SelectedAliasAuthority::PropertyOffsetAlias {
                    source: SelectedPropertyAliasSource::GObjectsReflection,
                    path: path.clone(),
                    component_offsets: resolution
                        .component_offsets
                        .iter()
                        .copied()
                        .map(HexU32)
                        .collect(),
                    deprecated: false,
                },
                SelectedOffsetKind::PropertyOffset,
            ),
            ReflectionSelector::TArrayMember { path, member } => (
                None,
                SelectedAliasAuthority::TArrayMemberAlias {
                    source: SelectedPropertyAliasSource::GObjectsReflection,
                    path: path.clone(),
                    component_offsets: resolution
                        .component_offsets
                        .iter()
                        .copied()
                        .map(HexU32)
                        .collect(),
                    member: *member,
                },
                SelectedOffsetKind::NativeOffset,
            ),
            ReflectionSelector::SemanticAlias { .. } => {
                anyhow::bail!(
                    "selected Property Offset Alias {} requires a currently supported exact SDK path",
                    selection.name
                );
            }
        };
        insert_item(
            &mut items,
            SelectedCatalogItem::Alias {
                name: selection.name.clone(),
                value: HexU64(
                    resolution
                        .current_offset
                        .context("resolved Property Offset Alias has no value")?,
                ),
                coordinate: CoordinateKind::MemberOffset,
                offset_kind,
                bool_mask,
                authority,
            },
        )?;
    }

    add_canonical_property_aliases(snapshot, &request, &mut items)?;
    add_runtime_aliases(
        snapshot,
        &request,
        manifest.external_consumer_coverage.is_some(),
        &mut items,
    )?;
    for outcome in snapshot
        .runtime_target_outcomes
        .iter()
        .filter(|outcome| request.includes(outcome.target))
    {
        if let Some(recipe) = outcome.outcome.value() {
            insert_item(
                &mut items,
                SelectedCatalogItem::Recipe {
                    name: recipe_name(outcome.target).into(),
                    target: outcome.target,
                    dependencies: outcome.target.direct_dependencies().to_vec(),
                    recipe: PublishedTargetRecipe::from_target(outcome.target, recipe)?,
                },
            )?;
        }
    }
    let availability = request
        .selected_targets
        .iter()
        .copied()
        .map(|target| SelectedTargetAvailability {
            target,
            status: snapshot
                .runtime_target_outcomes
                .iter()
                .find(|outcome| outcome.target == target)
                .map_or(DiscoveryStatus::Missing, |outcome| outcome.outcome.status()),
        })
        .collect();
    let planned = manifest.planned_output_symbols()?;
    let layout = manifest.layout.enabled_projection(&planned);
    let enabled = layout.item_keys();
    items.retain(|name, _| enabled.contains(name));
    let items = order_selected_items(&layout, &enabled, items)?;
    let catalog = SelectedOffsetCatalog {
        schema_version: SELECTED_PROVENANCE_SCHEMA_VERSION,
        artifact_kind: SelectedArtifactKind::CombinedSelectedOffsetCatalog,
        authority_model: snapshot.authority_model.clone(),
        build: selected_build(snapshot),
        capture_id: snapshot.provenance.capture_id.clone(),
        runtime_refresh_id: snapshot.runtime_refresh_id.clone(),
        request,
        availability,
        layout,
        external_consumer_coverage: manifest.external_consumer_coverage.clone(),
        core: Some(core),
        core_supporting: Some(core_supporting),
        items,
    };
    validate_catalog(&catalog)?;
    Ok(catalog)
}

fn resolve_uobject_layout_evidence(
    snapshot: &SdkSnapshot,
) -> anyhow::Result<&UObjectLayoutEvidence> {
    snapshot
        .bootstrap_discoveries
        .iter()
        .find_map(|record| match record {
            BootstrapDiscoveryRecord::UObjectLayout(evidence) => Some(evidence),
            _ => None,
        })
        .context("required UObject-layout bootstrap evidence is missing")
}

fn resolve_pinned_catalog(
    snapshot: &SdkSnapshot,
    manifest: &SelectionManifest,
    binding: &ReviewedBuildPinnedAuthority,
) -> anyhow::Result<SelectedOffsetCatalog> {
    crate::offset_generator::validate_manifest(manifest)?;
    let request = manifest.runtime_request()?;
    let resolutions = classify_manifest(snapshot, manifest);
    let mut blockers = BTreeSet::new();
    for target in &request.selected_targets {
        blockers.insert(format!(
            "Runtime Discovery Target {} requires Current-Invocation Semantic Authority / Runtime Semantic Discovery",
            target.label()
        ));
    }
    if request.compatibility.local_player_alias {
        blockers.insert(
            "compatibility alias LOCAL_PLAYER requires Current-Invocation Semantic Authority / an accepted LocalPlayers runtime recipe"
                .to_owned(),
        );
    }
    if manifest.external_consumer_coverage.is_some() {
        blockers.insert(
            "External Consumer Coverage requires Current-Invocation Semantic Authority and complete runtime publication evidence"
                .to_owned(),
        );
    }
    for (selection, resolution) in manifest.reflection.iter().zip(&resolutions) {
        if !manifest.layout.is_enabled(&selection.name) {
            continue;
        }
        if matches!(selection.selector, ReflectionSelector::SemanticAlias { .. }) {
            blockers.insert(format!(
                "Property Offset selector {} requires Current-Invocation Semantic Authority / a live semantic-alias validator",
                selection.name
            ));
        } else if !resolution.can_generate() {
            blockers.insert(format!(
                "Property Offset selector {} is {}: {}",
                selection.name,
                resolution.status,
                resolution.reason.as_deref().unwrap_or("unresolved")
            ));
        }
    }
    if !blockers.is_empty() {
        anyhow::bail!(
            "Reviewed Build-Pinned SDK Authority cannot publish the requested Selected Offset Catalog:\n{}\nNo selected artifact was replaced.",
            blockers
                .into_iter()
                .map(|blocker| format!("- {blocker}"))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }

    let mut items = BTreeMap::<String, SelectedCatalogItem>::new();
    for (selection, resolution) in manifest.reflection.iter().zip(resolutions) {
        if !manifest.layout.is_enabled(&selection.name) {
            continue;
        }
        let (bool_mask, authority, offset_kind) = match &selection.selector {
            ReflectionSelector::ExactPath { path } => (
                resolve_selected_bool_mask(snapshot, selection, path)?,
                SelectedAliasAuthority::ReviewedBuildPinned {
                    binding: binding.clone(),
                    capture_id: snapshot.provenance.capture_id.clone(),
                    path: path.clone(),
                    component_offsets: resolution
                        .component_offsets
                        .iter()
                        .copied()
                        .map(HexU32)
                        .collect(),
                },
                SelectedOffsetKind::PropertyOffset,
            ),
            ReflectionSelector::TArrayMember { path, member } => (
                None,
                SelectedAliasAuthority::ReviewedBuildPinnedTArrayMember {
                    binding: binding.clone(),
                    capture_id: snapshot.provenance.capture_id.clone(),
                    path: path.clone(),
                    component_offsets: resolution
                        .component_offsets
                        .iter()
                        .copied()
                        .map(HexU32)
                        .collect(),
                    member: *member,
                },
                SelectedOffsetKind::NativeOffset,
            ),
            ReflectionSelector::SemanticAlias { .. } => {
                unreachable!("semantic aliases were aggregated as pinned capability blockers")
            }
        };
        insert_item(
            &mut items,
            SelectedCatalogItem::Alias {
                name: selection.name.clone(),
                value: HexU64(
                    resolution
                        .current_offset
                        .context("resolved pinned Property Offset has no value")?,
                ),
                coordinate: CoordinateKind::MemberOffset,
                offset_kind,
                bool_mask,
                authority,
            },
        )?;
    }
    let planned = items.keys().cloned().collect::<BTreeSet<_>>();
    let layout = manifest.layout.enabled_projection(&planned);
    let planned = layout.item_keys();
    let items = layout.order_items(
        &planned,
        items.into_values().collect(),
        SelectedCatalogItem::name,
    )?;
    let catalog = SelectedOffsetCatalog {
        schema_version: SELECTED_PROVENANCE_SCHEMA_VERSION,
        artifact_kind: SelectedArtifactKind::CombinedSelectedOffsetCatalog,
        authority_model: snapshot.authority_model.clone(),
        build: selected_build(snapshot),
        capture_id: snapshot.provenance.capture_id.clone(),
        runtime_refresh_id: None,
        request: RuntimeDiscoveryRequest::empty(),
        availability: Vec::new(),
        layout,
        external_consumer_coverage: None,
        core: None,
        core_supporting: None,
        items,
    };
    validate_catalog(&catalog)?;
    Ok(catalog)
}

fn resolve_selected_bool_mask(
    snapshot: &SdkSnapshot,
    selection: &crate::offset_generator::ReflectionSelection,
    path: &[SdkSelector],
) -> anyhow::Result<Option<PublishedPropertyBoolMask>> {
    let Some(name) = &selection.bool_mask else {
        return Ok(None);
    };
    let terminal = path
        .last()
        .context("bool-mask Property Offset Alias has an empty exact path")?;
    let matches = snapshot.exact_matches(terminal);
    let resolved = matches
        .as_slice()
        .first()
        .filter(|_| matches.len() == 1)
        .with_context(|| {
            format!(
                "bool-mask Property Offset Alias {} does not have one exact terminal declaration",
                selection.name
            )
        })?;
    let value = resolved.property.bool_mask.with_context(|| {
        format!(
            "bool-mask Property Offset Alias {} selected a property without packed-bool mask metadata",
            selection.name
        )
    })?;
    if !value.is_power_of_two() {
        anyhow::bail!(
            "bool-mask Property Offset Alias {} has invalid non-bit mask 0x{value:X}",
            selection.name
        );
    }
    Ok(Some(PublishedPropertyBoolMask {
        name: name.clone(),
        value: HexU8(value),
    }))
}

fn resolve_combined_core(
    snapshot: &SdkSnapshot,
) -> anyhow::Result<(CombinedCoreSection, CombinedCoreSupportingSection)> {
    let resolved = crate::runtime_publication::resolve_catalog(snapshot)
        .context("resolve every mandatory Core output for combined selected publication")?;
    let provenance = resolved.provenance;
    let inner_storage =
        provenance.gnames.value.inner_storage_rva.context(
            "GNAMES did not retain a validated module-resident inner storage checkpoint",
        )?;
    let resume_operation = provenance
        .gnames
        .value
        .inner_resume_operation
        .context("GNAMES inner storage checkpoint has no resume operation")?;
    let core = CombinedCoreSection {
        xenuine_decrypt: provenance.xenuine_decrypt,
        uworld: provenance.uworld,
        gnames: provenance.gnames,
        chunk_size: provenance.chunk_size,
        gobjects: provenance.gobjects,
    };
    let core_supporting = CombinedCoreSupportingSection {
        gnames_inner_storage: CoreSupportingProjection {
            coordinate: CoordinateKind::StorageRva,
            authority: AuthorityKind::BootstrapSemantic,
            value: inner_storage,
            derived_from: "GNAMES".into(),
            role: "inner_storage".into(),
            resume_operation: Some(resume_operation),
            provenance: core.gnames.provenance.clone(),
        },
        // Legacy external readers resume from GNAMES_INNER_STORAGE, decrypt
        // the root, then read the chunks pointer at this member offset.
        // Keep the scalar as a derived projection of the typed recipe.
        gnames_ptr_read: CoreSupportingProjection {
            coordinate: CoordinateKind::MemberOffset,
            authority: AuthorityKind::BootstrapSemantic,
            value: core.gnames.value.chunks_member_offset,
            derived_from: "GNAMES".into(),
            role: "chunks_member_offset".into(),
            resume_operation: None,
            provenance: core.gnames.provenance.clone(),
        },
        gobjects_array_storage: CoreSupportingProjection {
            coordinate: CoordinateKind::StorageRva,
            authority: AuthorityKind::BootstrapSemantic,
            value: core.gobjects.value.array_storage_rva,
            derived_from: "GOBJECTS".into(),
            role: "array_storage".into(),
            resume_operation: None,
            provenance: core.gobjects.provenance.clone(),
        },
        gobjects_count_storage: CoreSupportingProjection {
            coordinate: CoordinateKind::StorageRva,
            authority: AuthorityKind::BootstrapSemantic,
            value: core.gobjects.value.count_storage_rva,
            derived_from: "GOBJECTS".into(),
            role: "count_storage".into(),
            resume_operation: None,
            provenance: core.gobjects.provenance.clone(),
        },
    };
    Ok((core, core_supporting))
}

fn order_selected_items(
    layout: &SelectedOffsetLayout,
    planned: &BTreeSet<String>,
    mut items: BTreeMap<String, SelectedCatalogItem>,
) -> anyhow::Result<Vec<SelectedCatalogItem>> {
    layout.validate_plan(planned)?;
    let mut ordered = Vec::with_capacity(items.len());
    for name in layout.groups.iter().flat_map(|group| &group.items) {
        if let Some(item) = items.remove(name) {
            ordered.push(item);
        }
    }
    if !items.is_empty() {
        anyhow::bail!(
            "Selected Offset Layout did not order emitted selected items: {}",
            items.into_keys().collect::<Vec<_>>().join(", ")
        );
    }
    Ok(ordered)
}

#[allow(dead_code)]
pub fn load_provenance(path: &Path) -> anyhow::Result<SelectedOffsetCatalog> {
    let contents = std::fs::read(path)
        .with_context(|| format!("read selected provenance {}", path.display()))?;
    require_document_schema(
        &contents,
        SELECTED_PROVENANCE_SCHEMA_VERSION,
        "selected provenance",
    )?;
    let catalog: SelectedOffsetCatalog = serde_json::from_slice(&contents)
        .with_context(|| format!("parse selected provenance {}", path.display()))?;
    validate_catalog(&catalog)?;
    Ok(catalog)
}

#[allow(dead_code)]
pub fn load_discovery_report(path: &Path) -> anyhow::Result<SelectedDiscoveryReport> {
    let contents = std::fs::read(path)
        .with_context(|| format!("read selected Discovery Report {}", path.display()))?;
    require_document_schema(
        &contents,
        SELECTED_DISCOVERY_REPORT_SCHEMA_VERSION,
        "selected Discovery Report",
    )?;
    let report: SelectedDiscoveryReport = serde_json::from_slice(&contents)
        .with_context(|| format!("parse selected Discovery Report {}", path.display()))?;
    validate_report(&report)?;
    Ok(report)
}

fn require_document_schema(contents: &[u8], expected: u32, label: &str) -> anyhow::Result<()> {
    let version = serde_json::from_slice::<serde_json::Value>(contents)
        .with_context(|| format!("parse {label} schema"))?
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .with_context(|| format!("{label} has no numeric schema_version"))?;
    if version != u64::from(expected) {
        anyhow::bail!(
            "{label} schema {version} is incompatible (expected {expected}); regenerate it from a matching schema-19 SDK index and reviewed schema-12 manifest"
        );
    }
    Ok(())
}

fn validate_report(report: &SelectedDiscoveryReport) -> anyhow::Result<()> {
    if report.schema_version != SELECTED_DISCOVERY_REPORT_SCHEMA_VERSION {
        anyhow::bail!("selected Discovery Report schema version is invalid");
    }
    if report.build.game_version.trim().is_empty()
        || report.build.timestamp.0 == 0
        || report.build.image_size.0 == 0
    {
        anyhow::bail!("selected Discovery Report build identity is incomplete");
    }
    if report.core_complete || !report.capture_request.selected_targets.is_empty() {
        if report
            .runtime_refresh_id
            .as_ref()
            .is_none_or(|identity| identity.as_str().trim().is_empty())
        {
            anyhow::bail!(
                "current-invocation selected Discovery Report lacks a runtime refresh identity"
            );
        }
    } else if report.runtime_refresh_id.is_some() {
        anyhow::bail!(
            "selected Discovery Report without runtime evidence cannot carry a runtime refresh identity"
        );
    }
    let core_detectors = report
        .core_detectors
        .iter()
        .map(|detector| detector.discovery.as_str())
        .collect::<BTreeSet<_>>();
    let expected_core_detectors = [
        "bootstrap::Decrypt",
        "bootstrap::GNames",
        "bootstrap::GObjects",
        "runtime::GWorld",
    ]
    .into_iter()
    .collect::<BTreeSet<_>>();
    if report.core_complete {
        if core_detectors != expected_core_detectors
            || report.core_detectors.len() != expected_core_detectors.len()
        {
            anyhow::bail!("selected Discovery Report does not contain the exact Core detector set");
        }
        for detector in &report.core_detectors {
            detector
                .accounting
                .validate(detector.status, &detector.discovery)?;
            if detector.status != DiscoveryStatus::Unique
                || detector.accepted_evidence.is_empty()
                || detector.predicates.is_empty()
                || detector.rejection_summary.is_some()
            {
                anyhow::bail!(
                    "selected Discovery Report Core detector {} is not uniquely complete",
                    detector.discovery
                );
            }
        }
    } else if !report.core_detectors.is_empty() {
        anyhow::bail!(
            "selected Discovery Report cannot contain Core detector authority when Core is absent"
        );
    }
    report.capture_request.validate()?;
    report.publication_selection.validate()?;
    if !report
        .publication_selection
        .selected_targets
        .is_subset(&report.capture_request.selected_targets)
    {
        anyhow::bail!(
            "selected Discovery Report publication selection was not fully attempted by its capture request"
        );
    }
    let mut targets = BTreeSet::new();
    for outcome in &report.target_outcomes {
        if !targets.insert(outcome.target)
            || !report.capture_request.requests(outcome.target)
            || outcome.dependencies != outcome.target.direct_dependencies()
        {
            anyhow::bail!(
                "selected Discovery Report contains a noncanonical target outcome {:?}",
                outcome.target
            );
        }
        outcome
            .accounting
            .validate(outcome.status, outcome.target.label())?;
        let dependency_targets = outcome
            .dependency_status
            .iter()
            .map(|dependency| dependency.target)
            .collect::<BTreeSet<_>>();
        if dependency_targets.len() != outcome.dependency_status.len()
            || dependency_targets
                != outcome
                    .dependencies
                    .iter()
                    .copied()
                    .collect::<BTreeSet<_>>()
        {
            anyhow::bail!(
                "selected Discovery Report target {:?} has inconsistent dependency status",
                outcome.target
            );
        }
        if (outcome.status == DiscoveryStatus::Unique) != outcome.rejection_summary.is_none() {
            anyhow::bail!(
                "selected Discovery Report target {:?} has inconsistent rejection summary",
                outcome.target
            );
        }
        if outcome.status == DiscoveryStatus::Unique
            && (outcome.accepted_evidence.is_empty() || outcome.predicates.is_empty())
        {
            anyhow::bail!(
                "selected Discovery Report target {:?} has incomplete accepted evidence",
                outcome.target
            );
        }
        if !outcome.blocked_by.is_empty() && outcome.status != DiscoveryStatus::Unsupported {
            anyhow::bail!(
                "selected Discovery Report target {:?} has blockers without an unsupported outcome",
                outcome.target
            );
        }
        for blocker in &outcome.blocked_by {
            match blocker {
                RuntimeTargetBlocker::Target(target) if outcome.dependencies.contains(target) => {}
                RuntimeTargetBlocker::Discovery(RuntimeOffsetId::GWorld) => {}
                _ => {
                    anyhow::bail!(
                        "selected Discovery Report target {:?} names a non-prerequisite blocker",
                        outcome.target
                    );
                }
            }
        }
    }
    if targets != report.capture_request.selected_targets {
        anyhow::bail!(
            "selected Discovery Report outcomes do not exactly match the eager capture request"
        );
    }
    validate_live_runtime_capture_catalog(report)?;
    if let Some(coverage) = &report.external_consumer_coverage {
        validate_external_consumer_coverage_report(coverage)?;
    }
    Ok(())
}

fn validate_live_runtime_capture_catalog(report: &SelectedDiscoveryReport) -> anyhow::Result<()> {
    let expected_targets = report
        .capture_request
        .selected_targets
        .iter()
        .copied()
        .collect::<Vec<_>>();
    let actual_targets = report
        .live_runtime_capture_catalog
        .eager_targets
        .iter()
        .map(|entry| entry.target)
        .collect::<Vec<_>>();
    if actual_targets != expected_targets {
        anyhow::bail!(
            "live runtime capture catalog does not exactly match the eager capture request"
        );
    }

    let mut discovery_statuses = BTreeMap::new();
    for entry in &report.live_runtime_capture_catalog.eager_targets {
        let outcome = report
            .target_outcomes
            .iter()
            .find(|outcome| outcome.target == entry.target)
            .context("live runtime capture catalog target has no matching target outcome")?;
        if entry.target_status != outcome.status
            || entry.selected_for_publication != report.publication_selection.includes(entry.target)
        {
            anyhow::bail!(
                "live runtime capture catalog metadata disagrees for {:?}",
                entry.target
            );
        }
        let expected_discoveries = entry.target.required_discoveries();
        let actual_discoveries = entry
            .required_discoveries
            .iter()
            .map(|discovery| discovery.discovery)
            .collect::<Vec<_>>();
        if actual_discoveries != expected_discoveries {
            anyhow::bail!(
                "live runtime capture catalog discoveries disagree for {:?}",
                entry.target
            );
        }
        for discovery in &entry.required_discoveries {
            if let Some(previous) = discovery_statuses.insert(discovery.discovery, discovery.status)
                && previous != discovery.status
            {
                anyhow::bail!(
                    "live runtime capture catalog reports inconsistent status for {:?}",
                    discovery.discovery
                );
            }
        }
        let all_required_discoveries_unique = entry
            .required_discoveries
            .iter()
            .all(|discovery| discovery.status == DiscoveryStatus::Unique);
        if (entry.target_status == DiscoveryStatus::Unique) != all_required_discoveries_unique {
            anyhow::bail!(
                "live runtime capture catalog target status disagrees with required discoveries for {:?}",
                entry.target
            );
        }
    }
    Ok(())
}

fn validate_external_consumer_coverage_report(
    report: &ExternalConsumerCoverageReport,
) -> anyhow::Result<()> {
    let contract = ExternalConsumerCoverageContract {
        version: report.contract_version,
        entries: report
            .entries
            .iter()
            .map(
                |entry| crate::offset_generator::ExternalConsumerCoverageEntry {
                    external_name: entry.external_name.clone(),
                    mapping: entry.mapping.clone(),
                },
            )
            .collect(),
    };
    validate_external_consumer_coverage(&contract)?;
    for entry in &report.entries {
        match (&entry.mapping, &entry.outcome) {
            (
                ExternalConsumerCoverageMapping::Unresolved {
                    missing_authority, ..
                },
                ExternalConsumerCoverageOutcome::Unresolved {
                    discovery_status,
                    missing_authority: outcome_authority,
                    diagnostic,
                },
            ) if discovery_status != &DiscoveryStatus::Unique
                && missing_authority == outcome_authority
                && !diagnostic.trim().is_empty() => {}
            (
                ExternalConsumerCoverageMapping::Unresolved { .. },
                ExternalConsumerCoverageOutcome::Unresolved { .. },
            ) => anyhow::bail!(
                "External Consumer Coverage unresolved outcome for {} is incomplete",
                entry.external_name
            ),
            (
                ExternalConsumerCoverageMapping::SuspiciousCandidate {
                    candidate_item,
                    missing_authority,
                    ..
                },
                ExternalConsumerCoverageOutcome::Suspicious {
                    emitted_candidate_items,
                    discovery_status,
                    missing_authority: outcome_authority,
                    diagnostic,
                },
            ) if emitted_candidate_items == std::slice::from_ref(candidate_item)
                && discovery_status != &DiscoveryStatus::Unique
                && missing_authority == outcome_authority
                && !diagnostic.trim().is_empty() => {}
            (
                ExternalConsumerCoverageMapping::CanonicalItem { .. }
                | ExternalConsumerCoverageMapping::Compatibility { .. },
                ExternalConsumerCoverageOutcome::Accepted { emitted_items },
            ) if !emitted_items.is_empty()
                && emitted_items.iter().collect::<BTreeSet<_>>().len() == emitted_items.len() => {}
            _ => anyhow::bail!(
                "External Consumer Coverage outcome for {} disagrees with its mapping",
                entry.external_name
            ),
        }
    }
    Ok(())
}

fn add_canonical_property_aliases(
    snapshot: &SdkSnapshot,
    request: &RuntimeDiscoveryRequest,
    items: &mut BTreeMap<String, SelectedCatalogItem>,
) -> anyhow::Result<()> {
    if request.includes(RuntimeDiscoveryTargetId::ActorList) {
        add_canonical_alias(
            snapshot,
            items,
            "CURRENT_LEVEL",
            &[
                selector("World", "CurrentLevel"),
                selector("World", "PersistentLevel"),
            ],
            BoundaryKind::UObjectReference,
            "Level",
            accepted_member_offset(
                snapshot,
                RuntimeOffsetId::ActorsArray,
                RuntimePathRole::World,
                RuntimePathRole::Level,
            ),
            false,
        )?;
    }
    if request.includes(RuntimeDiscoveryTargetId::PlayerController) {
        add_canonical_alias(
            snapshot,
            items,
            "GAME_INSTANCE",
            &[
                selector("World", "OwningGameInstance"),
                selector("World", "GameInstance"),
            ],
            BoundaryKind::UObjectReference,
            "GameInstance",
            accepted_member_offset(
                snapshot,
                RuntimeOffsetId::GameInstance,
                RuntimePathRole::World,
                RuntimePathRole::GameInstance,
            ),
            false,
        )?;
        let local_players = canonical_selector(
            snapshot,
            &[selector("GameInstance", "LocalPlayers")],
            BoundaryKind::Array,
            "LocalPlayer",
            None,
        );
        if let Some(local_players) = local_players {
            insert_property_alias(snapshot, items, "LOCAL_PLAYERS", &local_players, false)?;
            if request.compatibility.local_player_alias {
                insert_property_alias(snapshot, items, "LOCAL_PLAYER", &local_players, true)?;
            }
        }
        add_canonical_alias(
            snapshot,
            items,
            "PLAYER_CONTROLLER",
            &[selector("LocalPlayer", "PlayerController")],
            BoundaryKind::UObjectReference,
            "PlayerController",
            None,
            false,
        )?;
    }
    if request.includes(RuntimeDiscoveryTargetId::LocalPawn) {
        add_canonical_alias(
            snapshot,
            items,
            "LOCAL_PAWN",
            &[selector("PlayerController", "AcknowledgedPawn")],
            BoundaryKind::UObjectReference,
            "Pawn",
            None,
            false,
        )?;
        if !items.contains_key("LOCAL_PAWN") {
            add_canonical_alias_from_property_alias(items, "LOCAL_PAWN", "ACKNOWLEDGED_PAWN")?;
        }
        add_canonical_alias(
            snapshot,
            items,
            "CONTROLLER_PAWN",
            &[selector("Controller", "Pawn")],
            BoundaryKind::UObjectReference,
            "Pawn",
            None,
            false,
        )?;
    }
    if request.includes(RuntimeDiscoveryTargetId::CameraManager) {
        add_canonical_alias(
            snapshot,
            items,
            "PLAYER_CAMERA_MANAGER",
            &[selector("PlayerController", "PlayerCameraManager")],
            BoundaryKind::UObjectReference,
            "PlayerCameraManager",
            None,
            false,
        )?;
    }
    if request.includes(RuntimeDiscoveryTargetId::RootComponent) {
        add_canonical_alias(
            snapshot,
            items,
            "ROOT_COMPONENT",
            &[selector("Actor", "RootComponent")],
            BoundaryKind::UObjectReference,
            "SceneComponent",
            None,
            false,
        )?;
    }
    Ok(())
}

fn add_canonical_alias_from_property_alias(
    items: &mut BTreeMap<String, SelectedCatalogItem>,
    canonical_name: &str,
    selected_name: &str,
) -> anyhow::Result<()> {
    let Some(SelectedCatalogItem::Alias {
        value,
        coordinate,
        offset_kind,
        authority: authority @ SelectedAliasAuthority::PropertyOffsetAlias { .. },
        ..
    }) = items.get(selected_name)
    else {
        return Ok(());
    };
    let value = *value;
    let coordinate = *coordinate;
    let offset_kind = *offset_kind;
    let authority = authority.clone();
    insert_item(
        items,
        SelectedCatalogItem::Alias {
            name: canonical_name.into(),
            value,
            coordinate,
            offset_kind,
            bool_mask: None,
            authority,
        },
    )
}

#[allow(clippy::too_many_arguments)]
fn add_canonical_alias(
    snapshot: &SdkSnapshot,
    items: &mut BTreeMap<String, SelectedCatalogItem>,
    name: &str,
    candidates: &[SdkSelector],
    boundary: BoundaryKind,
    target: &str,
    accepted_offset: Option<u32>,
    deprecated: bool,
) -> anyhow::Result<()> {
    let Some(selected) =
        canonical_selector(snapshot, candidates, boundary, target, accepted_offset)
    else {
        return Ok(());
    };
    insert_property_alias(snapshot, items, name, &selected, deprecated)
}

fn canonical_selector(
    snapshot: &SdkSnapshot,
    candidates: &[SdkSelector],
    boundary: BoundaryKind,
    target: &str,
    accepted_offset: Option<u32>,
) -> Option<SdkSelector> {
    let mut viable = candidates
        .iter()
        .filter_map(|selector| {
            let matches = snapshot.exact_matches(selector);
            let resolved = matches.as_slice().first().filter(|_| matches.len() == 1)?;
            let property_target = resolved.property.normalized_type.target.as_ref()?;
            (resolved.property.normalized_type.boundary == boundary
                && property_target.package == "Engine"
                && property_target.owner_kind == crate::sdk_snapshot::AggregateKind::Class
                && property_target.owner == target
                && accepted_offset.is_none_or(|offset| offset == resolved.property.offset))
            .then(|| (selector.clone(), resolved.property.offset))
        })
        .collect::<Vec<_>>();
    let offsets = viable
        .iter()
        .map(|(_, offset)| *offset)
        .collect::<BTreeSet<_>>();
    if offsets.len() != 1 {
        return None;
    }
    viable.sort_by_key(|(selector, _)| {
        candidates
            .iter()
            .position(|candidate| candidate == selector)
            .unwrap_or(usize::MAX)
    });
    viable.into_iter().next().map(|(selector, _)| selector)
}

fn insert_property_alias(
    snapshot: &SdkSnapshot,
    items: &mut BTreeMap<String, SelectedCatalogItem>,
    name: &str,
    selector: &SdkSelector,
    deprecated: bool,
) -> anyhow::Result<()> {
    let matches = snapshot.exact_matches(selector);
    let Some(resolved) = matches.as_slice().first().filter(|_| matches.len() == 1) else {
        return Ok(());
    };
    insert_item(
        items,
        SelectedCatalogItem::Alias {
            name: name.into(),
            value: HexU64(u64::from(resolved.property.offset)),
            coordinate: CoordinateKind::MemberOffset,
            offset_kind: SelectedOffsetKind::PropertyOffset,
            bool_mask: None,
            authority: SelectedAliasAuthority::PropertyOffsetAlias {
                source: SelectedPropertyAliasSource::GObjectsReflection,
                path: vec![selector.clone()],
                component_offsets: vec![HexU32(resolved.property.offset)],
                deprecated,
            },
        },
    )
}

fn accepted_member_offset(
    snapshot: &SdkSnapshot,
    id: RuntimeOffsetId,
    source: RuntimePathRole,
    destination: RuntimePathRole,
) -> Option<u32> {
    let record = snapshot
        .runtime_discoveries
        .iter()
        .find(|record| record.id == id && record.outcome.value().is_some())?;
    record.path.as_ref()?.edges.iter().find_map(|edge| {
        (edge.source == source && edge.destination == destination)
            .then_some(edge.location)
            .and_then(|location| match location {
                RuntimePathLocation::MemberOffset(offset) => Some(offset),
                RuntimePathLocation::ModuleRva(_) | RuntimePathLocation::StorageRva(_) => None,
            })
    })
}

fn add_runtime_aliases(
    snapshot: &SdkSnapshot,
    request: &RuntimeDiscoveryRequest,
    external_coverage: bool,
    items: &mut BTreeMap<String, SelectedCatalogItem>,
) -> anyhow::Result<()> {
    if request.includes(RuntimeDiscoveryTargetId::ActorList) {
        add_actor_list_aliases(snapshot, request, items)?;
    }
    if external_coverage && request.includes(RuntimeDiscoveryTargetId::PlayerController) {
        for (name, discovery, source, destination) in [
            (
                "GAME_INSTANCE",
                RuntimeOffsetId::GameInstance,
                RuntimePathRole::World,
                RuntimePathRole::GameInstance,
            ),
            (
                "LOCAL_PLAYERS",
                RuntimeOffsetId::LocalPlayers,
                RuntimePathRole::GameInstance,
                RuntimePathRole::LocalPlayers,
            ),
            (
                "PLAYER_CONTROLLER",
                RuntimeOffsetId::PlayerController,
                RuntimePathRole::LocalPlayer,
                RuntimePathRole::PlayerController,
            ),
        ] {
            items.remove(name);
            add_runtime_edge_alias(
                snapshot,
                request,
                items,
                name,
                RuntimeDiscoveryTargetId::PlayerController,
                discovery,
                source,
                destination,
            )?;
        }
    }
    if request.includes(RuntimeDiscoveryTargetId::ComponentTransform) {
        add_runtime_edge_alias(
            snapshot,
            request,
            items,
            "COMPONENT_TO_WORLD",
            RuntimeDiscoveryTargetId::ComponentTransform,
            RuntimeOffsetId::ComponentToWorld,
            RuntimePathRole::SceneComponent,
            RuntimePathRole::ComponentTransform,
        )?;
        add_runtime_composition_alias(
            snapshot,
            request,
            items,
            "ACTOR_ROOT_COMPONENT_POSITION",
            RuntimeDiscoveryTargetId::ComponentTransform,
            RuntimeOffsetId::RootComponentTranslation,
            &[
                (
                    RuntimePathRole::SceneComponent,
                    RuntimePathRole::ComponentTransform,
                ),
                (
                    RuntimePathRole::ComponentTransform,
                    RuntimePathRole::RootComponentTranslation,
                ),
            ],
        )?;
    }
    if request.includes(RuntimeDiscoveryTargetId::ProjectileExplodeState) {
        add_runtime_edge_alias(
            snapshot,
            request,
            items,
            "EXPLODE_STATE",
            RuntimeDiscoveryTargetId::ProjectileExplodeState,
            RuntimeOffsetId::ProjectileExplodeState,
            RuntimePathRole::Actor,
            RuntimePathRole::ProjectileExplodeState,
        )?;
    }
    if request.includes(RuntimeDiscoveryTargetId::ItemDefinition) {
        add_runtime_edge_alias(
            snapshot,
            request,
            items,
            "ITEM_DEFINITION",
            RuntimeDiscoveryTargetId::ItemDefinition,
            RuntimeOffsetId::ItemDefinition,
            RuntimePathRole::Actor,
            RuntimePathRole::ItemDefinition,
        )?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn add_runtime_edge_alias(
    snapshot: &SdkSnapshot,
    request: &RuntimeDiscoveryRequest,
    items: &mut BTreeMap<String, SelectedCatalogItem>,
    name: &str,
    target: RuntimeDiscoveryTargetId,
    discovery: RuntimeOffsetId,
    source: RuntimePathRole,
    destination: RuntimePathRole,
) -> anyhow::Result<()> {
    let Some(record) = accepted_runtime_record(snapshot, discovery) else {
        return Ok(());
    };
    if runtime_alias_authority(snapshot, request, record, target).is_none() {
        return Ok(());
    }
    let path = record
        .path
        .as_ref()
        .context("accepted Runtime Offset Alias record is missing its path")?;
    let edge_index = runtime_edge_index(path, source, destination).with_context(|| {
        format!("accepted {discovery:?} recipe has no {source:?}-to-{destination:?} edge")
    })?;
    let edge = path
        .edges
        .get(usize::try_from(edge_index).expect("u32 edge index fits usize"))
        .context("accepted Runtime Offset Alias edge index is invalid")?;
    let RuntimePathLocation::MemberOffset(value) = edge.location else {
        anyhow::bail!("accepted Runtime Offset Alias {name} does not cite a member offset");
    };
    insert_item(
        items,
        SelectedCatalogItem::Alias {
            name: name.into(),
            value: HexU64(u64::from(value)),
            coordinate: CoordinateKind::MemberOffset,
            offset_kind: SelectedOffsetKind::NativeOffset,
            bool_mask: None,
            authority: SelectedAliasAuthority::RuntimeOffsetAlias {
                target,
                discovery,
                edge_index,
            },
        },
    )
}

fn add_runtime_composition_alias(
    snapshot: &SdkSnapshot,
    request: &RuntimeDiscoveryRequest,
    items: &mut BTreeMap<String, SelectedCatalogItem>,
    name: &str,
    target: RuntimeDiscoveryTargetId,
    discovery: RuntimeOffsetId,
    roles: &[(RuntimePathRole, RuntimePathRole)],
) -> anyhow::Result<()> {
    let Some(record) = accepted_runtime_record(snapshot, discovery) else {
        return Ok(());
    };
    if runtime_alias_authority(snapshot, request, record, target).is_none() {
        return Ok(());
    }
    let path = record
        .path
        .as_ref()
        .context("accepted composed Runtime Offset Alias record is missing its path")?;
    let edge_indices = roles
        .iter()
        .map(|(source, destination)| {
            runtime_edge_index(path, *source, *destination).with_context(|| {
                format!("accepted {discovery:?} recipe has no {source:?}-to-{destination:?} edge")
            })
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    let value = edge_indices.iter().try_fold(0u64, |total, edge_index| {
        let edge = path
            .edges
            .get(usize::try_from(*edge_index).expect("u32 edge index fits usize"))
            .context("accepted composed Runtime Offset Alias edge index is invalid")?;
        let RuntimePathLocation::MemberOffset(offset) = edge.location else {
            anyhow::bail!("accepted composed Runtime Offset Alias {name} cites a non-member edge");
        };
        total
            .checked_add(u64::from(offset))
            .context("accepted composed Runtime Offset Alias overflowed")
    })?;
    insert_item(
        items,
        SelectedCatalogItem::Alias {
            name: name.into(),
            value: HexU64(value),
            coordinate: CoordinateKind::MemberOffset,
            offset_kind: SelectedOffsetKind::NativeOffset,
            bool_mask: None,
            authority: SelectedAliasAuthority::RuntimeOffsetCompositionAlias {
                target,
                discovery,
                edge_indices,
            },
        },
    )
}

fn add_actor_list_aliases(
    snapshot: &SdkSnapshot,
    request: &RuntimeDiscoveryRequest,
    items: &mut BTreeMap<String, SelectedCatalogItem>,
) -> anyhow::Result<()> {
    let Some(record) = accepted_runtime_record(snapshot, RuntimeOffsetId::ActorsArray) else {
        return Ok(());
    };
    let RuntimeDiscoveryValue::ActorArrayPath {
        level_to_container_offset,
        array_field_offset,
        ..
    } = record.outcome.value().expect("accepted record has a value")
    else {
        return Ok(());
    };
    let Some(authority_target) = runtime_alias_authority(
        snapshot,
        request,
        record,
        RuntimeDiscoveryTargetId::ActorList,
    ) else {
        return Ok(());
    };
    let path = record
        .path
        .as_ref()
        .context("accepted Actor List runtime record is missing its path")?;
    let aliases = [
        (
            "ACTOR_CONTAINER",
            *level_to_container_offset,
            runtime_edge_index(
                path,
                RuntimePathRole::Level,
                RuntimePathRole::NativeActorContainer,
            )
            .context("accepted Actor List recipe has no Level-to-container edge")?,
        ),
        (
            "ACTORS_ARRAY",
            *array_field_offset,
            runtime_edge_index(
                path,
                RuntimePathRole::NativeActorContainer,
                RuntimePathRole::ActorArray,
            )
            .context("accepted Actor List recipe has no container-to-array edge")?,
        ),
    ];
    for (name, value, edge_index) in aliases {
        insert_item(
            items,
            SelectedCatalogItem::Alias {
                name: name.into(),
                value: HexU64(u64::from(value)),
                coordinate: CoordinateKind::MemberOffset,
                offset_kind: SelectedOffsetKind::NativeOffset,
                bool_mask: None,
                authority: SelectedAliasAuthority::RuntimeOffsetAlias {
                    target: authority_target,
                    discovery: RuntimeOffsetId::ActorsArray,
                    edge_index,
                },
            },
        )?;
    }
    Ok(())
}

fn accepted_runtime_record(
    snapshot: &SdkSnapshot,
    id: RuntimeOffsetId,
) -> Option<&crate::sdk_snapshot::RuntimeDiscoveryRecord> {
    snapshot
        .runtime_discoveries
        .iter()
        .find(|record| record.id == id && record.outcome.value().is_some())
}

fn runtime_alias_authority(
    snapshot: &SdkSnapshot,
    request: &RuntimeDiscoveryRequest,
    record: &crate::sdk_snapshot::RuntimeDiscoveryRecord,
    target: RuntimeDiscoveryTargetId,
) -> Option<RuntimeDiscoveryTargetId> {
    if !request.includes(target) {
        return None;
    }
    snapshot
        .runtime_target_outcomes
        .iter()
        .find(|outcome| outcome.target == target)
        .and_then(|outcome| {
            outcome.outcome.value().and_then(|recipe| {
                recipe
                    .discovery_paths()
                    .iter()
                    .any(|(id, path)| *id == record.id && record.path.as_ref() == Some(*path))
                    .then_some(target)
            })
        })
}

fn runtime_edge_index(
    path: &RuntimePathRecipe,
    source: RuntimePathRole,
    destination: RuntimePathRole,
) -> Option<u32> {
    path.edges
        .iter()
        .position(|edge| edge.source == source && edge.destination == destination)
        .and_then(|index| u32::try_from(index).ok())
}

fn selector(owner: &str, property: &str) -> SdkSelector {
    SdkSelector {
        package: "Engine".into(),
        owner_kind: crate::sdk_snapshot::AggregateKind::Class,
        owner: owner.into(),
        property: property.into(),
    }
}

fn insert_item(
    items: &mut BTreeMap<String, SelectedCatalogItem>,
    item: SelectedCatalogItem,
) -> anyhow::Result<()> {
    let name = item.name().to_owned();
    if items.insert(name.clone(), item).is_some() {
        anyhow::bail!("duplicate selected catalog item {name}");
    }
    Ok(())
}

fn validate_catalog(catalog: &SelectedOffsetCatalog) -> anyhow::Result<()> {
    if catalog.schema_version != SELECTED_PROVENANCE_SCHEMA_VERSION {
        anyhow::bail!("selected catalog schema version is invalid");
    }
    let pinned_binding = match &catalog.authority_model {
        SdkAuthorityModel::CurrentInvocationSemantic => {
            if catalog
                .runtime_refresh_id
                .as_ref()
                .is_none_or(|identity| identity.as_str().trim().is_empty())
            {
                anyhow::bail!(
                    "current-invocation selected catalog lacks a runtime refresh identity"
                );
            }
            validate_combined_core(catalog)?;
            None
        }
        SdkAuthorityModel::ReviewedBuildPinned { binding } => {
            if catalog.runtime_refresh_id.is_some() {
                anyhow::bail!(
                    "reviewed_build_pinned selected catalog cannot carry a runtime refresh identity"
                );
            }
            crate::pinned_sdk::validate_index_authority_binding(
                binding,
                &SdkProvenance {
                    build: BuildIdentity {
                        game_version: catalog.build.game_version.clone(),
                        module: crate::engine::ModuleIdentity {
                            timestamp: catalog.build.timestamp.0,
                            image_size: catalog.build.image_size.0,
                        },
                    },
                    capture_id: catalog.capture_id.clone(),
                },
            )?;
            if catalog.request != RuntimeDiscoveryRequest::empty()
                || !catalog.availability.is_empty()
                || catalog.external_consumer_coverage.is_some()
                || catalog.core.is_some()
                || catalog.core_supporting.is_some()
            {
                anyhow::bail!(
                    "reviewed_build_pinned selected catalog crosses into combined current-invocation Core or Runtime Publication authority"
                );
            }
            Some(binding)
        }
    };
    let item_names = catalog
        .items
        .iter()
        .map(|item| item.name().to_owned())
        .collect::<BTreeSet<_>>();
    let assigned = catalog.layout.item_keys();
    let mut allowed = item_names.clone();
    let mut required = BTreeSet::new();
    if pinned_binding.is_none() {
        allowed.extend(CORE_ITEMS.into_iter().map(str::to_owned));
        required.extend(CORE_ITEMS.into_iter().map(str::to_owned));
        required.extend(
            [DECRYPT_NAME_INDEX, DECRYPT_NAME_NUMBER]
                .into_iter()
                .map(str::to_owned),
        );
        for target in &catalog.request.expanded_targets {
            allowed.extend(
                target
                    .canonical_aliases()
                    .iter()
                    .map(|name| (*name).to_owned()),
            );
        }
        let recipes = catalog
            .request
            .expanded_targets
            .iter()
            .map(|target| target.recipe_symbol().to_owned())
            .collect::<BTreeSet<_>>();
        allowed.extend(recipes.iter().cloned());
        required.extend(recipes);
        if catalog.request.compatibility.local_player_alias {
            allowed.insert("LOCAL_PLAYER".to_owned());
        }
        if let Some(coverage) = &catalog.external_consumer_coverage {
            allowed.extend(external_coverage_placeholder_items(coverage));
            required.extend(external_coverage_required_items(coverage));
        }
    }
    let unknown = assigned.difference(&allowed).cloned().collect::<Vec<_>>();
    if !unknown.is_empty() {
        anyhow::bail!(
            "selected catalog layout contains unknown item identities: {}",
            unknown.join(", ")
        );
    }
    let missing_items = item_names
        .difference(&assigned)
        .cloned()
        .collect::<Vec<_>>();
    if !missing_items.is_empty() {
        anyhow::bail!(
            "selected catalog layout is missing emitted item identities: {}",
            missing_items.join(", ")
        );
    }
    let missing_required = required.difference(&assigned).cloned().collect::<Vec<_>>();
    if !missing_required.is_empty() {
        anyhow::bail!(
            "selected catalog layout is missing required publication items: {}",
            missing_required.join(", ")
        );
    }
    catalog.layout.validate_plan(&assigned)?;
    let item_names = catalog
        .items
        .iter()
        .map(|item| item.name())
        .collect::<BTreeSet<_>>();
    let ordered_names = catalog
        .layout
        .groups
        .iter()
        .flat_map(|group| &group.items)
        .filter(|name| item_names.contains(name.as_str()))
        .map(String::as_str)
        .collect::<Vec<_>>();
    if ordered_names
        != catalog
            .items
            .iter()
            .map(SelectedCatalogItem::name)
            .collect::<Vec<_>>()
    {
        anyhow::bail!("selected catalog items do not follow the persisted layout order");
    }
    catalog.request.validate()?;
    let availability = catalog
        .availability
        .iter()
        .map(|entry| entry.target)
        .collect::<BTreeSet<_>>();
    if availability.len() != catalog.availability.len()
        || availability != catalog.request.selected_targets
    {
        anyhow::bail!(
            "selected catalog availability does not exactly match the selected Runtime Discovery Targets"
        );
    }
    let mut names = BTreeSet::new();
    let mut recipes = BTreeMap::<RuntimeDiscoveryTargetId, &PublishedTargetRecipe>::new();
    let mut decoders = BTreeMap::new();
    let mut projections = Vec::new();
    let mut bool_mask_names = BTreeSet::new();
    for item in &catalog.items {
        if !names.insert(item.name()) {
            anyhow::bail!("selected catalog contains duplicate item {}", item.name());
        }
        if let SelectedCatalogItem::Alias {
            coordinate,
            offset_kind,
            bool_mask,
            authority,
            ..
        } = item
        {
            let expected_kind = match authority {
                SelectedAliasAuthority::PropertyOffsetAlias { .. }
                | SelectedAliasAuthority::ReviewedBuildPinned { .. } => {
                    SelectedOffsetKind::PropertyOffset
                }
                SelectedAliasAuthority::RuntimeOffsetAlias { .. }
                | SelectedAliasAuthority::RuntimeOffsetCompositionAlias { .. }
                | SelectedAliasAuthority::TArrayMemberAlias { .. }
                | SelectedAliasAuthority::ReviewedBuildPinnedTArrayMember { .. } => {
                    SelectedOffsetKind::NativeOffset
                }
            };
            if *coordinate != CoordinateKind::MemberOffset || *offset_kind != expected_kind {
                anyhow::bail!(
                    "selected alias {} does not explicitly preserve its Member Offset coordinate and Property/Native authority classification",
                    item.name()
                );
            }
            if let Some(bool_mask) = bool_mask {
                if !matches!(
                    authority,
                    SelectedAliasAuthority::PropertyOffsetAlias { .. }
                        | SelectedAliasAuthority::ReviewedBuildPinned { .. }
                ) {
                    anyhow::bail!(
                        "selected alias {} publishes a packed-bool mask without reflection authority",
                        item.name()
                    );
                }
                crate::offset_generator::validate_alias(&bool_mask.name)?;
                if bool_mask.name != format!("{}_MASK", item.name())
                    || !bool_mask.value.0.is_power_of_two()
                    || item_names.contains(bool_mask.name.as_str())
                    || !bool_mask_names.insert(bool_mask.name.as_str())
                {
                    anyhow::bail!(
                        "selected Property Offset Alias {} has an invalid or duplicate packed-bool mask publication",
                        item.name()
                    );
                }
            }
        }
        match item {
            SelectedCatalogItem::Recipe {
                name,
                target,
                dependencies,
                recipe,
            } => {
                if pinned_binding.is_some() {
                    anyhow::bail!(
                        "reviewed_build_pinned selected catalog contains a semantic Runtime Path Recipe"
                    );
                }
                let paths = published_discovery_paths(recipe);
                let discoveries = paths.iter().map(|(id, _)| *id).collect::<BTreeSet<_>>();
                if name != recipe_name(*target)
                    || !catalog.request.includes(*target)
                    || dependencies.as_slice() != target.direct_dependencies()
                    || !published_recipe_matches_target(recipe, *target)
                    || discoveries.len() != paths.len()
                    || discoveries
                        != target
                            .own_discoveries()
                            .iter()
                            .copied()
                            .collect::<BTreeSet<_>>()
                    || recipes.insert(*target, recipe).is_some()
                {
                    anyhow::bail!(
                        "selected catalog recipe does not uniquely match requested Runtime Discovery Target {target:?}"
                    );
                }
                for (id, path) in paths {
                    validate_published_path(id, path, catalog.build.image_size)?;
                }
            }
            SelectedCatalogItem::Projection {
                name,
                value,
                source,
            } => {
                if pinned_binding.is_some() {
                    anyhow::bail!(
                        "reviewed_build_pinned selected catalog contains a Bootstrap Semantic projection"
                    );
                }
                projections.push((name, value, source));
            }
            SelectedCatalogItem::Alias {
                name,
                value,
                authority:
                    SelectedAliasAuthority::PropertyOffsetAlias {
                        source: _,
                        path,
                        component_offsets,
                        deprecated,
                    },
                ..
            } => {
                if pinned_binding.is_some() {
                    anyhow::bail!(
                        "reviewed_build_pinned selected catalog relabels a Property Offset as GObjects Reflection"
                    );
                }
                let total = component_offsets
                    .iter()
                    .try_fold(0u64, |total, offset| total.checked_add(u64::from(offset.0)));
                if path.is_empty()
                    || path.len() != component_offsets.len()
                    || total != Some(value.0)
                    || (*deprecated && name != "LOCAL_PLAYER")
                    || (name == "LOCAL_PLAYER"
                        && (!*deprecated || !catalog.request.compatibility.local_player_alias))
                {
                    anyhow::bail!(
                        "selected Property Offset Alias {name} has inconsistent exact path authority"
                    );
                }
            }
            SelectedCatalogItem::Alias {
                name,
                value,
                authority:
                    SelectedAliasAuthority::TArrayMemberAlias {
                        source: _,
                        path,
                        component_offsets,
                        member,
                    },
                ..
            } => {
                if pinned_binding.is_some() {
                    anyhow::bail!(
                        "reviewed_build_pinned selected catalog relabels a TArray member as GObjects Reflection"
                    );
                }
                let total = component_offsets
                    .iter()
                    .try_fold(0u64, |total, offset| total.checked_add(u64::from(offset.0)));
                if path.is_empty()
                    || component_offsets.len() != path.len() + 1
                    || component_offsets.last().map(|offset| offset.0)
                        != Some(member.member_offset())
                    || total != Some(value.0)
                {
                    anyhow::bail!(
                        "selected TArray member alias {name} has inconsistent exact array-header authority"
                    );
                }
            }
            SelectedCatalogItem::Alias {
                authority: SelectedAliasAuthority::RuntimeOffsetAlias { .. },
                ..
            }
            | SelectedCatalogItem::Alias {
                authority: SelectedAliasAuthority::RuntimeOffsetCompositionAlias { .. },
                ..
            } => {
                if pinned_binding.is_some() {
                    anyhow::bail!(
                        "reviewed_build_pinned selected catalog contains a Runtime Offset Alias"
                    );
                }
            }
            SelectedCatalogItem::Alias {
                name,
                value,
                authority:
                    SelectedAliasAuthority::ReviewedBuildPinned {
                        binding,
                        capture_id,
                        path,
                        component_offsets,
                    },
                ..
            } => {
                let root_binding = pinned_binding.context(
                    "semantic selected catalog contains reviewed-build-pinned provenance",
                )?;
                let total = component_offsets
                    .iter()
                    .try_fold(0u64, |total, offset| total.checked_add(u64::from(offset.0)));
                if binding != root_binding
                    || capture_id != &catalog.capture_id
                    || path.is_empty()
                    || path.len() != component_offsets.len()
                    || total != Some(value.0)
                {
                    anyhow::bail!(
                        "selected reviewed-build-pinned Property Offset {name} has inconsistent binding, capture, or exact selector provenance"
                    );
                }
            }
            SelectedCatalogItem::Alias {
                name,
                value,
                authority:
                    SelectedAliasAuthority::ReviewedBuildPinnedTArrayMember {
                        binding,
                        capture_id,
                        path,
                        component_offsets,
                        member,
                    },
                ..
            } => {
                let root_binding = pinned_binding.context(
                    "semantic selected catalog contains reviewed-build-pinned provenance",
                )?;
                let total = component_offsets
                    .iter()
                    .try_fold(0u64, |total, offset| total.checked_add(u64::from(offset.0)));
                if binding != root_binding
                    || capture_id != &catalog.capture_id
                    || path.is_empty()
                    || component_offsets.len() != path.len() + 1
                    || component_offsets.last().map(|offset| offset.0)
                        != Some(member.member_offset())
                    || total != Some(value.0)
                {
                    anyhow::bail!(
                        "selected reviewed-build-pinned TArray member {name} has inconsistent binding, capture, or exact selector provenance"
                    );
                }
            }
            SelectedCatalogItem::Decoder { function } => {
                if pinned_binding.is_some() {
                    anyhow::bail!(
                        "reviewed_build_pinned selected catalog contains a Bootstrap Semantic decoder"
                    );
                }
                validate_generated_decoder_function(function)?;
                if decoders.insert(function.input_role, function).is_some() {
                    anyhow::bail!("selected catalog contains a duplicate FName decoder role");
                }
            }
        }
    }
    if pinned_binding.is_none() {
        for role in [
            crate::offset_generator::FNameDecoderRole::Index,
            crate::offset_generator::FNameDecoderRole::Number,
        ] {
            if !decoders.contains_key(&role) {
                anyhow::bail!("selected catalog is missing the FName {role:?} decoder");
            }
        }
    }
    for (name, value, source) in projections {
        match source {
            SelectedProjectionSource::UObjectLayout { member, evidence } => {
                validate_uobject_layout_projection(
                    catalog, &decoders, name, value.0, *member, evidence,
                )?;
            }
        }
    }
    for target in recipes.keys().copied().collect::<Vec<_>>() {
        for dependency in target.direct_dependencies() {
            if !recipes.contains_key(dependency) {
                anyhow::bail!(
                    "selected target recipe {target:?} is missing published dependency recipe {dependency:?}"
                );
            }
        }
    }
    for availability in &catalog.availability {
        let has_recipe = recipes.contains_key(&availability.target);
        if has_recipe != (availability.status == DiscoveryStatus::Unique) {
            anyhow::bail!(
                "selected target {:?} availability and recipe presence disagree",
                availability.target
            );
        }
    }
    for item in &catalog.items {
        let SelectedCatalogItem::Alias {
            name,
            value,
            authority:
                SelectedAliasAuthority::RuntimeOffsetAlias {
                    target,
                    discovery,
                    edge_index,
                },
            ..
        } = item
        else {
            continue;
        };
        let recipe = recipes.get(target).ok_or_else(|| {
            anyhow::anyhow!(
                "Runtime Offset Alias {name} cites unavailable target recipe {target:?}"
            )
        })?;
        let path = published_discovery_paths(recipe)
            .into_iter()
            .find_map(|(id, path)| (id == *discovery).then_some(path))
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "Runtime Offset Alias {name} cites discovery {discovery:?} outside its target recipe"
                )
            })?;
        let edge = usize::try_from(*edge_index)
            .ok()
            .and_then(|index| path.edges.get(index))
            .ok_or_else(|| anyhow::anyhow!("Runtime Offset Alias {name} cites an invalid edge"))?;
        let PublishedPathLocation::MemberOffset(offset) = edge.location else {
            anyhow::bail!("Runtime Offset Alias {name} does not cite a member-offset edge");
        };
        let expected_roles = match (name.as_str(), discovery) {
            ("ACTOR_CONTAINER", RuntimeOffsetId::ActorsArray) => (
                RuntimePathRole::Level,
                RuntimePathRole::NativeActorContainer,
            ),
            ("ACTORS_ARRAY", RuntimeOffsetId::ActorsArray) => (
                RuntimePathRole::NativeActorContainer,
                RuntimePathRole::ActorArray,
            ),
            ("GAME_INSTANCE", RuntimeOffsetId::GameInstance) => {
                (RuntimePathRole::World, RuntimePathRole::GameInstance)
            }
            ("LOCAL_PLAYERS", RuntimeOffsetId::LocalPlayers) => {
                (RuntimePathRole::GameInstance, RuntimePathRole::LocalPlayers)
            }
            ("PLAYER_CONTROLLER", RuntimeOffsetId::PlayerController) => (
                RuntimePathRole::LocalPlayer,
                RuntimePathRole::PlayerController,
            ),
            ("COMPONENT_TO_WORLD", RuntimeOffsetId::ComponentToWorld) => (
                RuntimePathRole::SceneComponent,
                RuntimePathRole::ComponentTransform,
            ),
            ("EXPLODE_STATE", RuntimeOffsetId::ProjectileExplodeState) => (
                RuntimePathRole::Actor,
                RuntimePathRole::ProjectileExplodeState,
            ),
            ("ITEM_DEFINITION", RuntimeOffsetId::ItemDefinition) => {
                (RuntimePathRole::Actor, RuntimePathRole::ItemDefinition)
            }
            _ => anyhow::bail!("selected catalog contains an unknown Runtime Offset Alias {name}"),
        };
        if (edge.source, edge.destination) != expected_roles || u64::from(offset.0) != value.0 {
            anyhow::bail!(
                "Runtime Offset Alias {name} value does not match its authoritative recipe edge"
            );
        }
    }
    for item in &catalog.items {
        let SelectedCatalogItem::Alias {
            name,
            value,
            authority:
                SelectedAliasAuthority::RuntimeOffsetCompositionAlias {
                    target,
                    discovery,
                    edge_indices,
                },
            ..
        } = item
        else {
            continue;
        };
        if name != "ACTOR_ROOT_COMPONENT_POSITION"
            || *target != RuntimeDiscoveryTargetId::ComponentTransform
            || *discovery != RuntimeOffsetId::RootComponentTranslation
            || edge_indices.as_slice() != [0, 1]
        {
            anyhow::bail!(
                "selected catalog contains an unknown Runtime Offset composition alias {name}"
            );
        }
        let recipe = recipes.get(target).ok_or_else(|| {
            anyhow::anyhow!(
                "Runtime Offset composition alias {name} cites unavailable target recipe {target:?}"
            )
        })?;
        let path = published_discovery_paths(recipe)
            .into_iter()
            .find_map(|(id, path)| (id == *discovery).then_some(path))
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "Runtime Offset composition alias {name} cites discovery {discovery:?} outside its target recipe"
                )
            })?;
        let expected_roles = [
            (
                RuntimePathRole::SceneComponent,
                RuntimePathRole::ComponentTransform,
            ),
            (
                RuntimePathRole::ComponentTransform,
                RuntimePathRole::RootComponentTranslation,
            ),
        ];
        let mut total = 0u64;
        for (edge_index, expected_roles) in edge_indices.iter().zip(expected_roles) {
            let edge = usize::try_from(*edge_index)
                .ok()
                .and_then(|index| path.edges.get(index))
                .ok_or_else(|| {
                    anyhow::anyhow!("Runtime Offset composition alias {name} cites an invalid edge")
                })?;
            let PublishedPathLocation::MemberOffset(offset) = edge.location else {
                anyhow::bail!("Runtime Offset composition alias {name} cites a non-member edge");
            };
            if (edge.source, edge.destination) != expected_roles {
                anyhow::bail!(
                    "Runtime Offset composition alias {name} cites the wrong semantic edge"
                );
            }
            total = total
                .checked_add(u64::from(offset.0))
                .context("Runtime Offset composition alias overflowed")?;
        }
        if total != value.0 {
            anyhow::bail!(
                "Runtime Offset composition alias {name} value does not match its authoritative recipe-edge composition"
            );
        }
    }
    if let Some(SelectedCatalogItem::Alias {
        value: local_player,
        ..
    }) = catalog
        .items
        .iter()
        .find(|item| item.name() == "LOCAL_PLAYER")
    {
        let local_players = catalog
            .items
            .iter()
            .find_map(|item| match item {
                SelectedCatalogItem::Alias { name, value, .. } if name == "LOCAL_PLAYERS" => {
                    Some(value)
                }
                _ => None,
            })
            .context("deprecated LOCAL_PLAYER alias exists without LOCAL_PLAYERS")?;
        if local_player != local_players {
            anyhow::bail!("deprecated LOCAL_PLAYER alias does not equal LOCAL_PLAYERS");
        }
    }
    if let Some(coverage) = &catalog.external_consumer_coverage {
        validate_external_consumer_catalog(catalog, coverage)?;
    }
    Ok(())
}

fn validate_external_consumer_catalog(
    catalog: &SelectedOffsetCatalog,
    coverage: &ExternalConsumerCoverageContract,
) -> anyhow::Result<()> {
    validate_external_consumer_coverage(coverage)?;
    let required = external_coverage_required_items(coverage);
    let mut emitted = catalog
        .items
        .iter()
        .map(SelectedCatalogItem::name)
        .map(str::to_owned)
        .collect::<BTreeSet<_>>();
    if catalog.core.is_some() {
        emitted.extend(CORE_ITEMS.into_iter().map(str::to_owned));
    }
    let missing = required.difference(&emitted).cloned().collect::<Vec<_>>();
    if !missing.is_empty() {
        anyhow::bail!(
            "External Consumer Coverage is missing accepted canonical output: {}",
            missing.join(", ")
        );
    }
    if catalog.request.compatibility.local_player_alias
        || catalog
            .items
            .iter()
            .any(|item| item.name() == "LOCAL_PLAYER")
    {
        anyhow::bail!(
            "External Consumer Coverage must map LOCAL_PLAYER to LOCAL_PLAYERS instead of emitting a singular compatibility constant"
        );
    }

    for entry in &coverage.entries {
        match &entry.mapping {
            ExternalConsumerCoverageMapping::CanonicalItem {
                item,
                authority,
                bool_mask,
            } => {
                validate_external_canonical_authority(catalog, item, *authority).with_context(
                    || format!("validate external consumer symbol {}", entry.external_name),
                )?;
                if let Some(required_mask) = bool_mask {
                    let published_mask =
                        catalog.items.iter().find_map(|candidate| match candidate {
                            SelectedCatalogItem::Alias {
                                name,
                                bool_mask: Some(bool_mask),
                                ..
                            } if name == item => Some(bool_mask),
                            _ => None,
                        });
                    if published_mask.is_none_or(|mask| mask.name != *required_mask) {
                        anyhow::bail!(
                            "external consumer symbol {} requires emitted packed-bool mask {required_mask}",
                            entry.external_name
                        );
                    }
                }
            }
            ExternalConsumerCoverageMapping::Compatibility { mapping } => match mapping {
                ExternalConsumerCompatibility::GNamesRootAndInnerCheckpoint => {
                    let core = catalog
                        .core
                        .as_ref()
                        .context("coverage has no GNAMES Core recipe")?;
                    let supporting = catalog
                        .core_supporting
                        .as_ref()
                        .context("coverage has no GNAMES inner checkpoint projection")?;
                    if core.gnames.value.operations.is_empty()
                        || core.gnames.value.inner_storage_rva
                            != Some(supporting.gnames_inner_storage.value)
                    {
                        anyhow::bail!(
                            "GNAMES compatibility mapping does not retain the complete root and inner checkpoint"
                        );
                    }
                }
                ExternalConsumerCompatibility::GNamesPointerRead => {
                    let core = catalog.core.as_ref().context(
                        "GNAMES_PTR_READ compatibility mapping has no typed GNAMES recipe",
                    )?;
                    let supporting = catalog.core_supporting.as_ref().context(
                        "GNAMES_PTR_READ compatibility mapping has no Core supporting projection",
                    )?;
                    if supporting.gnames_ptr_read.value != core.gnames.value.chunks_member_offset {
                        anyhow::bail!(
                            "GNAMES_PTR_READ compatibility mapping does not retain the typed GNAMES chunks member offset"
                        );
                    }
                }
                ExternalConsumerCompatibility::GObjectsArrayPointer => {
                    if !matches!(
                        catalog
                            .core
                            .as_ref()
                            .map(|core| core.gobjects.value.array_pointer),
                        Some(PointerDecoding::Xe {
                            key: Some(_),
                            secondary: false,
                        })
                    ) {
                        anyhow::bail!(
                            "GOBJECTS_ARRAY_KEY compatibility mapping has no typed primary keyed array-pointer recipe"
                        );
                    }
                }
                ExternalConsumerCompatibility::GObjectsItemLayout => {
                    if catalog.core.as_ref().is_none_or(|core| {
                        core.gobjects.value.item_layout.stride.0 == 0
                            || core.gobjects.value.item_layout.member_coordinate
                                != CoordinateKind::MemberOffset
                    }) {
                        anyhow::bail!(
                            "GOBJECT_ITEM_STRIDE compatibility mapping has no typed GObjects item layout"
                        );
                    }
                }
                ExternalConsumerCompatibility::LocalPlayersArray => {
                    validate_external_canonical_authority(
                        catalog,
                        "LOCAL_PLAYERS",
                        ExternalConsumerAuthorityClass::RuntimeSemanticDiscovery,
                    )?;
                    require_recipe(catalog, RuntimeDiscoveryTargetId::PlayerController)?;
                }
                ExternalConsumerCompatibility::ActorListSplit => {
                    require_recipe(catalog, RuntimeDiscoveryTargetId::ActorList)?;
                    for item in ["ACTOR_CONTAINER", "ACTORS_ARRAY"] {
                        validate_external_canonical_authority(
                            catalog,
                            item,
                            ExternalConsumerAuthorityClass::RuntimeSemanticDiscovery,
                        )?;
                    }
                }
                ExternalConsumerCompatibility::CanonicalItem { item } => {
                    validate_external_canonical_authority(
                        catalog,
                        item,
                        ExternalConsumerAuthorityClass::GObjectsReflection,
                    )?;
                }
            },
            ExternalConsumerCoverageMapping::Unresolved { .. } => {
                if catalog.items.iter().any(|item| {
                    item.name() == entry.external_name
                        && !matches!(entry.external_name.as_str(), "ACTORS_ARRAY" | "GNAMES")
                }) {
                    anyhow::bail!(
                        "unresolved external consumer symbol {} unexpectedly has an authority-bearing selected item",
                        entry.external_name
                    );
                }
            }
            ExternalConsumerCoverageMapping::SuspiciousCandidate { candidate_item, .. } => {
                validate_external_canonical_authority(
                    catalog,
                    candidate_item,
                    ExternalConsumerAuthorityClass::GObjectsReflection,
                )?;
                let expected_path = external_suspicious_candidate_path(candidate_item)
                    .context("External Consumer Coverage has an unknown suspicious candidate")?;
                if !matches!(
                    catalog
                        .items
                        .iter()
                        .find(|item| item.name() == candidate_item),
                    Some(SelectedCatalogItem::Alias {
                        authority: SelectedAliasAuthority::PropertyOffsetAlias { path, .. },
                        ..
                    }) if path == &expected_path
                ) {
                    anyhow::bail!(
                        "suspicious candidate {candidate_item} does not retain its reviewed exact reflection path"
                    );
                }
                if catalog
                    .items
                    .iter()
                    .any(|item| item.name() == entry.external_name)
                {
                    anyhow::bail!(
                        "suspicious external consumer symbol {} unexpectedly has an authority-bearing selected item",
                        entry.external_name
                    );
                }
            }
        }
    }
    Ok(())
}

fn validate_external_canonical_authority(
    catalog: &SelectedOffsetCatalog,
    item: &str,
    authority: ExternalConsumerAuthorityClass,
) -> anyhow::Result<()> {
    match authority {
        ExternalConsumerAuthorityClass::Core => {
            if catalog.core.is_none() || !CORE_ITEMS.contains(&item) {
                anyhow::bail!("{item} is not an emitted Core item");
            }
        }
        ExternalConsumerAuthorityClass::CoreSupporting => match catalog
            .core_supporting
            .as_ref()
            .filter(|_| matches!(item, "GOBJECTS_ARRAY_STORAGE" | "GOBJECTS_COUNT_STORAGE"))
        {
            Some(_) => {}
            None => match catalog
                .items
                .iter()
                .find(|candidate| candidate.name() == item)
            {
                Some(SelectedCatalogItem::Projection { .. }) => {}
                _ => anyhow::bail!("{item} is not an emitted typed Core Supporting projection"),
            },
        },
        ExternalConsumerAuthorityClass::GObjectsReflection
        | ExternalConsumerAuthorityClass::DeterministicComposition => {
            let Some(selected_item) = catalog
                .items
                .iter()
                .find(|candidate| candidate.name() == item)
            else {
                anyhow::bail!("{item} is not an emitted GObjects Reflection alias");
            };
            match (&authority, selected_item) {
                (
                    ExternalConsumerAuthorityClass::GObjectsReflection,
                    SelectedCatalogItem::Alias {
                        authority: SelectedAliasAuthority::PropertyOffsetAlias { .. },
                        ..
                    },
                ) => {}
                (
                    ExternalConsumerAuthorityClass::DeterministicComposition,
                    SelectedCatalogItem::Alias {
                        authority: SelectedAliasAuthority::PropertyOffsetAlias { path, .. },
                        ..
                    },
                ) if path.len() >= 2 => {}
                (
                    ExternalConsumerAuthorityClass::DeterministicComposition,
                    SelectedCatalogItem::Alias {
                        authority:
                            SelectedAliasAuthority::TArrayMemberAlias {
                                path,
                                component_offsets,
                                member,
                                ..
                            },
                        ..
                    },
                ) if !path.is_empty()
                    && component_offsets.len() == path.len() + 1
                    && component_offsets.last().map(|offset| offset.0)
                        == Some(member.member_offset()) => {}
                _ => anyhow::bail!(
                    "{item} does not retain the required exact reflection or deterministic-composition authority"
                ),
            }
        }
        ExternalConsumerAuthorityClass::RuntimeSemanticDiscovery => {
            if !matches!(
                catalog
                    .items
                    .iter()
                    .find(|candidate| candidate.name() == item),
                Some(SelectedCatalogItem::Alias {
                    authority: SelectedAliasAuthority::RuntimeOffsetAlias { .. }
                        | SelectedAliasAuthority::RuntimeOffsetCompositionAlias { .. },
                    ..
                })
            ) {
                anyhow::bail!("{item} is not an emitted Runtime Semantic Discovery alias");
            }
        }
    }
    Ok(())
}

fn require_recipe(
    catalog: &SelectedOffsetCatalog,
    target: RuntimeDiscoveryTargetId,
) -> anyhow::Result<()> {
    if catalog.items.iter().any(|item| {
        matches!(
            item,
            SelectedCatalogItem::Recipe {
                target: recipe_target,
                ..
            } if *recipe_target == target
        )
    }) {
        Ok(())
    } else {
        anyhow::bail!(
            "missing dependency-closed recipe {}",
            target.recipe_symbol()
        )
    }
}

fn external_mapping_items(mapping: &ExternalConsumerCoverageMapping) -> Vec<String> {
    match mapping {
        ExternalConsumerCoverageMapping::CanonicalItem {
            item, bool_mask, ..
        } => std::iter::once(item.clone())
            .chain(bool_mask.iter().cloned())
            .collect(),
        ExternalConsumerCoverageMapping::Compatibility { mapping } => match mapping {
            ExternalConsumerCompatibility::GNamesRootAndInnerCheckpoint => {
                vec!["GNAMES".into(), "GNAMES_INNER_STORAGE".into()]
            }
            ExternalConsumerCompatibility::GNamesPointerRead => vec!["GNAMES_PTR_READ".into()],
            ExternalConsumerCompatibility::GObjectsArrayPointer
            | ExternalConsumerCompatibility::GObjectsItemLayout => vec!["GOBJECTS".into()],
            ExternalConsumerCompatibility::LocalPlayersArray => {
                vec!["LOCAL_PLAYERS".into(), "PLAYER_CONTROLLER_RECIPE".into()]
            }
            ExternalConsumerCompatibility::ActorListSplit => vec![
                "ACTOR_LIST_RECIPE".into(),
                "ACTOR_CONTAINER".into(),
                "ACTORS_ARRAY".into(),
            ],
            ExternalConsumerCompatibility::CanonicalItem { item } => vec![item.clone()],
        },
        ExternalConsumerCoverageMapping::SuspiciousCandidate { candidate_item, .. } => {
            vec![candidate_item.clone()]
        }
        ExternalConsumerCoverageMapping::Unresolved { .. } => Vec::new(),
    }
}

fn resolve_external_consumer_coverage(
    snapshot: &SdkSnapshot,
    catalog: &SelectedOffsetCatalog,
    coverage: &ExternalConsumerCoverageContract,
) -> anyhow::Result<ExternalConsumerCoverageReport> {
    validate_external_consumer_catalog(catalog, coverage)?;
    let entries = coverage
        .entries
        .iter()
        .map(|entry| {
            let outcome = match &entry.mapping {
                ExternalConsumerCoverageMapping::Unresolved {
                    discovery,
                    missing_authority,
                } => {
                    let record = snapshot
                        .runtime_discoveries
                        .iter()
                        .find(|record| record.id == *discovery);
                    let (discovery_status, diagnostic) = match record {
                        Some(record) if record.outcome.status() == DiscoveryStatus::Unique => {
                            anyhow::bail!(
                                "External Consumer Coverage still marks {} unresolved even though {discovery:?} is uniquely accepted",
                                entry.external_name
                            );
                        }
                        Some(record) => (
                            record.outcome.status(),
                            discovery_diagnostic(&record.outcome)
                                .unwrap_or_else(|| missing_authority_diagnostic(*discovery)),
                        ),
                        None => (
                            DiscoveryStatus::Unsupported,
                            missing_authority_diagnostic(*discovery),
                        ),
                    };
                    ExternalConsumerCoverageOutcome::Unresolved {
                        discovery_status,
                        missing_authority: *missing_authority,
                        diagnostic: crate::runtime_publication::redact_hex_values(&diagnostic),
                    }
                }
                ExternalConsumerCoverageMapping::SuspiciousCandidate {
                    candidate_item,
                    discovery,
                    missing_authority,
                } => {
                    let record = snapshot
                        .runtime_discoveries
                        .iter()
                        .find(|record| record.id == *discovery);
                    let (discovery_status, diagnostic) = match record {
                        Some(record) if record.outcome.status() == DiscoveryStatus::Unique => {
                            anyhow::bail!(
                                "External Consumer Coverage still marks {} suspicious even though {discovery:?} is uniquely accepted",
                                entry.external_name
                            );
                        }
                        Some(record) => (
                            record.outcome.status(),
                            discovery_diagnostic(&record.outcome)
                                .unwrap_or_else(|| missing_authority_diagnostic(*discovery)),
                        ),
                        None => (
                            DiscoveryStatus::Unsupported,
                            missing_authority_diagnostic(*discovery),
                        ),
                    };
                    ExternalConsumerCoverageOutcome::Suspicious {
                        emitted_candidate_items: vec![candidate_item.clone()],
                        discovery_status,
                        missing_authority: *missing_authority,
                        diagnostic: crate::runtime_publication::redact_hex_values(&diagnostic),
                    }
                }
                _ => ExternalConsumerCoverageOutcome::Accepted {
                    emitted_items: external_mapping_items(&entry.mapping),
                },
            };
            Ok(ExternalConsumerCoverageResult {
                external_name: entry.external_name.clone(),
                mapping: entry.mapping.clone(),
                outcome,
            })
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    let report = ExternalConsumerCoverageReport {
        contract_version: coverage.version,
        entries,
    };
    validate_external_consumer_coverage_report(&report)?;
    Ok(report)
}

fn discovery_diagnostic(outcome: &crate::sdk_snapshot::RuntimeDiscoveryOutcome) -> Option<String> {
    match outcome {
        crate::sdk_snapshot::DiscoveryOutcome::Unique { .. } => None,
        crate::sdk_snapshot::DiscoveryOutcome::Missing { diagnostic }
        | crate::sdk_snapshot::DiscoveryOutcome::Ambiguous { diagnostic }
        | crate::sdk_snapshot::DiscoveryOutcome::Unsupported { diagnostic }
        | crate::sdk_snapshot::DiscoveryOutcome::ReadFailed { diagnostic } => {
            Some(diagnostic.clone())
        }
    }
}

fn missing_authority_diagnostic(discovery: RuntimeOffsetId) -> String {
    match discovery {
        RuntimeOffsetId::BoneArray => {
            "Bone Array has no accepted current-invocation Runtime Semantic Discovery record"
        }
        RuntimeOffsetId::ComponentToWorld => {
            "Component To World has no accepted current-invocation Runtime Semantic Discovery record"
        }
        RuntimeOffsetId::RootComponentTranslation => {
            "Actor Root Component Position requires an accepted Component To World base before exact FTransform translation composition"
        }
        RuntimeOffsetId::ComponentVelocity => {
            "Component Velocity has no accepted temporal Runtime Semantic Discovery record"
        }
        RuntimeOffsetId::TrajectoryGravityZ => {
            "Trajectory Gravity has no accepted current-invocation Runtime Semantic Discovery record"
        }
        RuntimeOffsetId::WeaponPrivateField => {
            "the weapon-private probe has no semantic role or accepted owner-qualified Runtime Semantic Discovery recipe"
        }
        RuntimeOffsetId::ActiveScopeSide => {
            "Active Scope Side requires a bounded weapon/scope state-transition detector and has no accepted Runtime Semantic Discovery record"
        }
        RuntimeOffsetId::TimeSeconds => {
            "World Time Seconds requires a unique owner-qualified temporal detector and has no accepted Runtime Semantic Discovery record"
        }
        RuntimeOffsetId::ProjectileExplodeState => {
            "Projectile Explode State requires an enum-width state-transition detector and has no accepted Runtime Semantic Discovery record"
        }
        RuntimeOffsetId::MortarRotation => {
            "Mortar Rotation requires a bounded exact-mortar rotation/state detector and has no accepted Runtime Semantic Discovery record"
        }
        RuntimeOffsetId::MortarEntity => {
            "Mortar Entity has no established owner/path and therefore no admissible Runtime Semantic Discovery recipe"
        }
        RuntimeOffsetId::ItemDefinition => {
            "Item Definition requires a UItem override-float getter/setter code cluster and has no accepted Runtime Semantic Discovery record"
        }
        _ => "the requested item has no accepted current-invocation authority",
    }
    .into()
}

fn validate_combined_core(catalog: &SelectedOffsetCatalog) -> anyhow::Result<()> {
    let core = catalog
        .core
        .as_ref()
        .context("current-invocation combined catalog is missing its Core section")?;
    let supporting = catalog.core_supporting.as_ref().context(
        "current-invocation combined catalog is missing its mandatory Core supporting section",
    )?;
    crate::runtime_publication::validate_provenance(&OffsetsProvenance {
        schema_version: OFFSETS_PROVENANCE_SCHEMA_VERSION,
        build: catalog.build.clone(),
        capture_id: catalog.capture_id.as_str().to_owned(),
        runtime_refresh_id: catalog
            .runtime_refresh_id
            .clone()
            .context("combined Core lacks its runtime refresh identity")?,
        xenuine_decrypt: core.xenuine_decrypt.clone(),
        uworld: core.uworld.clone(),
        gnames: core.gnames.clone(),
        chunk_size: core.chunk_size.clone(),
        gobjects: core.gobjects.clone(),
        runtime_enrichment: None,
    })
    .context("validate combined Core provenance")?;

    let expected_inner = core
        .gnames
        .value
        .inner_storage_rva
        .context("combined GNAMES recipe has no module-resident inner storage checkpoint")?;
    let expected_resume = core
        .gnames
        .value
        .inner_resume_operation
        .context("combined GNAMES recipe has no inner checkpoint resume operation")?;
    validate_supporting_projection(
        "GNAMES_INNER_STORAGE",
        &supporting.gnames_inner_storage,
        SupportingProjectionExpectation {
            value: expected_inner,
            coordinate: CoordinateKind::StorageRva,
            derived_from: "GNAMES",
            role: "inner_storage",
            resume_operation: Some(expected_resume),
            provenance: &core.gnames.provenance,
        },
    )?;
    validate_supporting_projection(
        "GNAMES_PTR_READ",
        &supporting.gnames_ptr_read,
        SupportingProjectionExpectation {
            value: core.gnames.value.chunks_member_offset,
            coordinate: CoordinateKind::MemberOffset,
            derived_from: "GNAMES",
            role: "chunks_member_offset",
            resume_operation: None,
            provenance: &core.gnames.provenance,
        },
    )?;
    validate_supporting_projection(
        "GOBJECTS_ARRAY_STORAGE",
        &supporting.gobjects_array_storage,
        SupportingProjectionExpectation {
            value: core.gobjects.value.array_storage_rva,
            coordinate: CoordinateKind::StorageRva,
            derived_from: "GOBJECTS",
            role: "array_storage",
            resume_operation: None,
            provenance: &core.gobjects.provenance,
        },
    )?;
    validate_supporting_projection(
        "GOBJECTS_COUNT_STORAGE",
        &supporting.gobjects_count_storage,
        SupportingProjectionExpectation {
            value: core.gobjects.value.count_storage_rva,
            coordinate: CoordinateKind::StorageRva,
            derived_from: "GOBJECTS",
            role: "count_storage",
            resume_operation: None,
            provenance: &core.gobjects.provenance,
        },
    )?;
    Ok(())
}

struct SupportingProjectionExpectation<'a> {
    value: HexU32,
    coordinate: CoordinateKind,
    derived_from: &'a str,
    role: &'a str,
    resume_operation: Option<u32>,
    provenance: &'a AuthorityEvidence,
}

fn validate_supporting_projection(
    name: &str,
    projection: &CoreSupportingProjection,
    expected: SupportingProjectionExpectation<'_>,
) -> anyhow::Result<()> {
    if projection.value != expected.value
        || projection.coordinate != expected.coordinate
        || projection.authority != AuthorityKind::BootstrapSemantic
        || projection.derived_from != expected.derived_from
        || projection.role != expected.role
        || projection.resume_operation != expected.resume_operation
        || &projection.provenance != expected.provenance
    {
        anyhow::bail!(
            "{name} is not the exact provenance-preserving projection of {}.{}",
            expected.derived_from,
            expected.role,
        );
    }
    Ok(())
}

fn validate_uobject_layout_projection(
    catalog: &SelectedOffsetCatalog,
    decoders: &BTreeMap<FNameDecoderRole, &GeneratedDecoderFunction>,
    name: &str,
    projected_offset: u32,
    member: UObjectLayoutMember,
    evidence: &UObjectLayoutEvidence,
) -> anyhow::Result<()> {
    let layout = evidence
        .outcome
        .value()
        .context("selected UObject-layout projection lacks a unique layout")?;
    if name != member.output_name()
        || projected_offset != member.offset(layout)
        || layout.member_coordinate != CoordinateKind::MemberOffset
        || evidence.capture_id != catalog.capture_id
        || evidence.build.game_version != catalog.build.game_version
        || evidence.build.module.timestamp != catalog.build.timestamp.0
        || evidence.build.module.image_size != catalog.build.image_size.0
    {
        anyhow::bail!(
            "selected UObject-layout projection {name} does not match its accepted current-invocation evidence"
        );
    }

    for (role, input_offset, program) in [
        (
            FNameDecoderRole::Index,
            layout.name_index_offset,
            layout.name_index_decoder,
        ),
        (
            FNameDecoderRole::Number,
            layout.name_number_offset,
            layout.name_number_decoder,
        ),
    ] {
        let function = decoders.get(&role).with_context(|| {
            format!("selected UObject-layout projection {name} lacks its {role:?} decoder")
        })?;
        if Some(function.program) != program
            || function.input_offset != input_offset
            || function.provenance.id != BootstrapDiscoveryId::UObjectLayout
            || function.provenance.accounting != evidence.accounting
            || function.provenance.anchors != evidence.anchors
            || function.provenance.validations != evidence.validations
            || function.provenance.dependencies != evidence.dependencies
        {
            anyhow::bail!(
                "selected UObject-layout projection {name} is detached from its accepted decoder provenance"
            );
        }
    }
    Ok(())
}

fn validate_published_path(
    id: RuntimeOffsetId,
    path: &PublishedPathRecipe,
    image_size: HexU32,
) -> anyhow::Result<()> {
    if path.edges.is_empty() {
        anyhow::bail!("selected recipe path {id:?} has no edges");
    }
    for edge in &path.edges {
        if edge.source == edge.destination {
            anyhow::bail!("selected recipe path {id:?} contains a self edge");
        }
        match edge.location {
            PublishedPathLocation::ModuleRva(rva)
                if edge.source != RuntimePathRole::Module || rva.0 >= image_size.0 =>
            {
                anyhow::bail!("selected recipe path {id:?} contains an invalid module RVA");
            }
            PublishedPathLocation::StorageRva(rva)
                if edge.source != RuntimePathRole::Module || rva.0 >= image_size.0 =>
            {
                anyhow::bail!("selected recipe path {id:?} contains an invalid Storage RVA");
            }
            PublishedPathLocation::MemberOffset(_) if edge.source == RuntimePathRole::Module => {
                anyhow::bail!(
                    "selected recipe path {id:?} contains a module-relative member offset"
                );
            }
            _ => {}
        }
    }
    if path
        .edges
        .windows(2)
        .any(|edges| edges[0].destination != edges[1].source)
    {
        anyhow::bail!("selected recipe path {id:?} is not ordered outer-to-inner");
    }
    let expected_roles = match id {
        RuntimeOffsetId::ActorsArray => (
            RuntimePathRole::NativeActorContainer,
            RuntimePathRole::ActorArray,
        ),
        RuntimeOffsetId::ActorsForGc => (RuntimePathRole::Level, RuntimePathRole::ActorGcArray),
        RuntimeOffsetId::GameInstance => (RuntimePathRole::World, RuntimePathRole::GameInstance),
        RuntimeOffsetId::LocalPlayers => {
            (RuntimePathRole::GameInstance, RuntimePathRole::LocalPlayers)
        }
        RuntimeOffsetId::PlayerController => (
            RuntimePathRole::LocalPlayer,
            RuntimePathRole::PlayerController,
        ),
        RuntimeOffsetId::AcknowledgedPawn => (
            RuntimePathRole::PlayerController,
            RuntimePathRole::AcknowledgedPawn,
        ),
        RuntimeOffsetId::ControllerPawn => (
            RuntimePathRole::PlayerController,
            RuntimePathRole::ControllerPawn,
        ),
        RuntimeOffsetId::PlayerCameraManager => (
            RuntimePathRole::PlayerController,
            RuntimePathRole::PlayerCameraManager,
        ),
        RuntimeOffsetId::RootComponent => (RuntimePathRole::Actor, RuntimePathRole::RootComponent),
        RuntimeOffsetId::ComponentToWorld => (
            RuntimePathRole::SceneComponent,
            RuntimePathRole::ComponentTransform,
        ),
        RuntimeOffsetId::RootComponentTranslation => (
            RuntimePathRole::ComponentTransform,
            RuntimePathRole::RootComponentTranslation,
        ),
        RuntimeOffsetId::ProjectileExplodeState => (
            RuntimePathRole::Actor,
            RuntimePathRole::ProjectileExplodeState,
        ),
        RuntimeOffsetId::ItemDefinition => {
            (RuntimePathRole::Actor, RuntimePathRole::ItemDefinition)
        }
        _ => anyhow::bail!("selected catalog contains unsupported recipe discovery {id:?}"),
    };
    if !path
        .edges
        .iter()
        .any(|edge| (edge.source, edge.destination) == expected_roles)
    {
        anyhow::bail!("selected recipe path {id:?} lacks its semantic terminal edge");
    }
    if id == RuntimeOffsetId::ActorsArray
        && !matches!(
            path.edges.as_slice(),
            [
                PublishedPathEdge {
                    source: RuntimePathRole::World,
                    destination: RuntimePathRole::Level,
                    location: PublishedPathLocation::MemberOffset(_),
                    transition: RuntimeTransitionKind::UObject,
                    ..
                },
                PublishedPathEdge {
                    source: RuntimePathRole::Level,
                    destination: RuntimePathRole::NativeActorContainer,
                    location: PublishedPathLocation::MemberOffset(_),
                    transition: RuntimeTransitionKind::UObject
                        | RuntimeTransitionKind::NativeContainer,
                    ..
                },
                PublishedPathEdge {
                    source: RuntimePathRole::NativeActorContainer,
                    destination: RuntimePathRole::ActorArray,
                    location: PublishedPathLocation::MemberOffset(_),
                    transition: RuntimeTransitionKind::Array,
                    ..
                }
            ]
        )
    {
        anyhow::bail!(
            "selected Actor List recipe lacks the complete ordered World-to-Level-to-container-to-array path"
        );
    }
    let array_edge = path
        .edges
        .iter()
        .find(|edge| edge.transition == RuntimeTransitionKind::Array);
    match (id, array_edge, &path.array) {
        (
            RuntimeOffsetId::LocalPlayers,
            Some(_),
            Some(PublishedArrayGeometry {
                owner: RuntimeArrayOwner::UObject,
                element_index: Some(HexU32(0)),
                element_destination: RuntimePathRole::LocalPlayer,
                ..
            }),
        )
        | (
            RuntimeOffsetId::ActorsArray,
            Some(_),
            Some(PublishedArrayGeometry {
                owner: RuntimeArrayOwner::NativeContainer,
                element_index: None,
                element_destination: RuntimePathRole::Actor,
                ..
            }),
        )
        | (
            RuntimeOffsetId::ActorsForGc,
            Some(_),
            Some(PublishedArrayGeometry {
                owner: RuntimeArrayOwner::UObject,
                element_index: None,
                element_destination: RuntimePathRole::Actor,
                ..
            }),
        ) => {}
        (
            RuntimeOffsetId::LocalPlayers
            | RuntimeOffsetId::ActorsArray
            | RuntimeOffsetId::ActorsForGc,
            _,
            _,
        ) => {
            anyhow::bail!("selected array recipe {id:?} has incomplete traversal geometry");
        }
        (_, None, None) => {}
        _ => anyhow::bail!("non-array selected recipe {id:?} contains array geometry"),
    }
    Ok(())
}

fn recipe_name(target: RuntimeDiscoveryTargetId) -> &'static str {
    target.recipe_symbol()
}

pub fn render_rust(catalog: &SelectedOffsetCatalog) -> anyhow::Result<Vec<u8>> {
    validate_catalog(catalog)?;
    let mut output = String::from(
        "// Generated selected offsets. Do not edit.\n\
         #![allow(dead_code)]\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum CoordinateKind { ModuleRva, StorageRva, MemberOffset }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum AuthorityKind { BootstrapSemantic, RuntimeSemantic }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub struct StorageRva { pub value: u32, pub authority: AuthorityKind }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub struct RegistryCardinality { pub value: u32, pub authority: AuthorityKind }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub struct PropertyOffset(pub u64);\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub struct PropertyBoolMask(pub u8);\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub struct NativeOffset(pub u64);\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum RegistryRole { GNames, GObjects }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum NameRegistryLayout { ChunkedNameEntryArray, FNamePool }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum ObjectRegistryInstance { GUObjectArray }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum ObjectRegistryLayout { FUObjectArray }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum ObjectRegistryItemLayout { FUObjectItem }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum PointerDecoding { Raw, Xe { key: Option<u32>, secondary: bool } }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum RootOperation { Decode(PointerDecoding), Dereference }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub struct GNamesRootRecipe { pub authority: AuthorityKind, pub registry_role: RegistryRole, pub registry_layout: NameRegistryLayout, pub storage_coordinate: CoordinateKind, pub storage_rva: u32, pub operations: &'static [RootOperation], pub inner_storage_rva: Option<u32>, pub inner_resume_operation: usize, pub chunks_member_offset: u32, pub element_count_member_offset: u32, pub chunk_count_member_offset: u32, pub count_width: u32, pub chunks_pointer: PointerDecoding, pub element_count: PointerDecoding, pub chunk_count: PointerDecoding, pub entry_pointer_decodings: &'static [PointerDecoding], pub entry_header: PointerDecoding }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum RelativeDirection { Before, Same, After }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub struct StorageRelation { pub direction: RelativeDirection, pub distance: u32 }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum SlotIdentityWidth { U32, U64 }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub struct GObjectsSlotIdentity { pub member_offset: u32, pub width: SlotIdentityWidth }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub struct GObjectsItemLayout { pub concrete_layout: ObjectRegistryItemLayout, pub member_coordinate: CoordinateKind, pub stride: u32, pub object_pointer_offset: u32, pub object_pointer: PointerDecoding, pub slot_identity: Option<GObjectsSlotIdentity> }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub struct GObjectsRegistryRecipe { pub authority: AuthorityKind, pub registry_role: RegistryRole, pub registry_instance: ObjectRegistryInstance, pub registry_layout: ObjectRegistryLayout, pub storage_coordinate: CoordinateKind, pub array_storage_rva: u32, pub count_storage_rva: u32, pub count_relation: StorageRelation, pub array_pointer: PointerDecoding, pub item_layout: GObjectsItemLayout }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum PointerRecipe { Raw, Xe }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum PathRole { Module, World, Level, GameInstance, LocalPlayers, LocalPlayer, PlayerController, AcknowledgedPawn, ControllerPawn, Pawn, PlayerCameraManager, NativeActorContainer, ActorArray, ActorGcArray, Actor, RootComponent, SceneComponent, ComponentTransform, RootComponentTranslation, ComponentVelocity, BoneArray, TrajectoryGravityZ, ProjectileExplodeState, ItemDefinition }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum PathLocation { ModuleRva(u32), StorageRva(u32), MemberOffset(u32) }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum Transition { ModuleStorage, UObject, NativeContainer, Inline, Pointer, Array }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub struct PathEdge { pub source: PathRole, pub destination: PathRole, pub location: PathLocation, pub pointer_decoding: PointerRecipe, pub transition: Transition }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum ArrayOwner { UObject, NativeContainer, Inline }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub struct ArrayGeometry { pub owner: ArrayOwner, pub field_offset: u32, pub data_member_offset: u32, pub count_member_offset: u32, pub capacity_member_offset: u32, pub data_decoding: PointerRecipe, pub element_decoding: PointerRecipe, pub element_index: Option<u32>, pub element_destination: PathRole }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub struct PathRecipe { pub edges: &'static [PathEdge], pub array: Option<ArrayGeometry> }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum RuntimeTarget { ActorList, ActorGcList, PlayerController, LocalPawn, CameraManager, RootComponent, ComponentTransform, ProjectileExplodeState, ItemDefinition }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum RuntimeDiscovery { ActorsArray, ActorsForGc, GameInstance, LocalPlayers, PlayerController, AcknowledgedPawn, ControllerPawn, PlayerCameraManager, RootComponent, ComponentToWorld, RootComponentTranslation, ProjectileExplodeState, ItemDefinition }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub struct DiscoveryPath { pub discovery: RuntimeDiscovery, pub path: PathRecipe }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub struct TargetRecipe { pub target: RuntimeTarget, pub dependencies: &'static [RuntimeTarget], pub paths: &'static [DiscoveryPath], pub alternative_order: &'static [RuntimeDiscovery] }\n\n",
    );
    if let Some(core) = &catalog.core {
        write!(
            output,
            "const GNAMES_ROOT_OPERATIONS: &[RootOperation] = &["
        )?;
        for operation in &core.gnames.value.operations {
            match operation {
                RootOperation::Decode { pointer } => {
                    write!(
                        output,
                        "RootOperation::Decode({}),",
                        render_core_pointer(*pointer)
                    )?;
                }
                RootOperation::Dereference => write!(output, "RootOperation::Dereference,")?,
            }
        }
        writeln!(output, "];")?;
        write!(
            output,
            "const GNAMES_ENTRY_POINTER_DECODINGS: &[PointerDecoding] = &["
        )?;
        for decoding in &core.gnames.value.entry_pointer_decodings {
            write!(output, "{},", render_core_pointer(*decoding))?;
        }
        writeln!(output, "];\n")?;
    }
    let selected = catalog
        .items
        .iter()
        .map(|item| (item.name(), item))
        .collect::<BTreeMap<_, _>>();
    for group in &catalog.layout.groups {
        let group_has_output = group.items.iter().any(|name| {
            selected.contains_key(name.as_str())
                || catalog.core.is_some() && CORE_ITEMS.contains(&name.as_str())
        });
        if !group_has_output {
            continue;
        }
        writeln!(output, "// [{}]", group.name)?;
        for name in &group.items {
            if let (Some(core), Some(supporting)) = (&catalog.core, &catalog.core_supporting)
                && CORE_ITEMS.contains(&name.as_str())
            {
                render_combined_core_item(&mut output, name, core, supporting)?;
                continue;
            }
            let Some(item) = selected.get(name.as_str()).copied() else {
                // Requested but unavailable optional targets retain layout and
                // report entries without receiving an authority-bearing symbol.
                continue;
            };
            let output_name = catalog.layout.output_name(name);
            match item {
                SelectedCatalogItem::Alias {
                    value,
                    offset_kind,
                    bool_mask,
                    authority,
                    ..
                } => {
                    let (rust_type, constructor) = match offset_kind {
                        SelectedOffsetKind::PropertyOffset => ("PropertyOffset", "PropertyOffset"),
                        SelectedOffsetKind::NativeOffset => ("NativeOffset", "NativeOffset"),
                    };
                    writeln!(
                        output,
                        "pub const {output_name}: {rust_type} = {constructor}(0x{:X}); // {}",
                        value.0,
                        alias_source_comment(authority)
                    )?;
                    if let Some(bool_mask) = bool_mask {
                        writeln!(
                            output,
                            "pub const {}: PropertyBoolMask = PropertyBoolMask(0x{:X}); // {} packed-bool mask",
                            bool_mask.name,
                            bool_mask.value.0,
                            alias_source_comment(authority)
                        )?;
                    }
                }
                SelectedCatalogItem::Recipe {
                    target,
                    dependencies,
                    recipe,
                    ..
                } => {
                    let paths = published_discovery_paths(recipe);
                    let rendered = paths
                        .iter()
                        .map(|(discovery, path)| {
                            format!(
                                "DiscoveryPath {{ discovery: RuntimeDiscovery::{discovery:?}, path: {} }}",
                                render_path(path)
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    let order = match recipe {
                        PublishedTargetRecipe::LocalPawn { alternatives, .. } => alternatives
                            .iter()
                            .map(|alternative| {
                                format!("RuntimeDiscovery::{:?}", alternative.discovery)
                            })
                            .collect::<Vec<_>>()
                            .join(", "),
                        _ => String::new(),
                    };
                    let dependencies = dependencies
                        .iter()
                        .map(|dependency| format!("RuntimeTarget::{dependency:?}"))
                        .collect::<Vec<_>>()
                        .join(", ");
                    writeln!(
                        output,
                        "// Runtime semantic discovery: {target:?} target recipe"
                    )?;
                    writeln!(
                        output,
                        "pub const {output_name}: TargetRecipe = TargetRecipe {{ target: RuntimeTarget::{target:?}, dependencies: &[{dependencies}], paths: &[{rendered}], alternative_order: &[{order}] }};"
                    )?;
                }
                SelectedCatalogItem::Projection {
                    value,
                    source: SelectedProjectionSource::UObjectLayout { member, .. },
                    ..
                } => {
                    writeln!(
                        output,
                        "pub const {output_name}: u32 = 0x{:X}; // Bootstrap semantic discovery: UObjectLayout {}",
                        value.0,
                        member.description(),
                    )?;
                }
                SelectedCatalogItem::Decoder { function } => {
                    writeln!(
                        output,
                        "// Bootstrap semantic discovery: {:?} {:?} decoder; input member 0x{:X}.",
                        function.provenance.id, function.input_role, function.input_offset
                    )?;
                    writeln!(output, "#[allow(non_snake_case)]")?;
                    writeln!(output, "pub fn {output_name}(raw: u32) -> u32 {{")?;
                    writeln!(
                        output,
                        "    let value = raw ^ 0x{:08X};",
                        function.program.xor_key
                    )?;
                    writeln!(
                        output,
                        "    let mixed = value.rotate_right({}) ^ ((value.wrapping_shl({}) & 0x{:08X}) | (value.wrapping_shr({}) & 0x{:08X}));",
                        function.program.rotate_right,
                        function.program.shift_left,
                        function.program.left_mask,
                        function.program.shift_right,
                        function.program.right_mask,
                    )?;
                    writeln!(output, "    mixed ^ 0x{:08X}", function.program.final_xor)?;
                    writeln!(output, "}}")?;
                }
            }
        }
        writeln!(output)?;
    }
    validate_rust_provenance_bijection(&output, catalog)?;
    Ok(output.into_bytes())
}

fn validate_rust_provenance_bijection(
    rust: &str,
    catalog: &SelectedOffsetCatalog,
) -> anyhow::Result<()> {
    let emitted = rust
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            line.strip_prefix("pub const ")
                .and_then(|rest| rest.split_once(':').map(|(name, _)| name))
                .or_else(|| {
                    line.strip_prefix("pub fn ")
                        .and_then(|rest| rest.split_once('(').map(|(name, _)| name))
                })
        })
        .collect::<Vec<_>>();
    let actual = emitted.iter().copied().collect::<BTreeSet<_>>();
    if actual.len() != emitted.len() {
        anyhow::bail!("generated Rust contains duplicate public symbol identities");
    }
    let mut expected = BTreeSet::new();
    for item in &catalog.items {
        expected.insert(catalog.layout.output_name(item.name()));
        if let SelectedCatalogItem::Alias {
            bool_mask: Some(bool_mask),
            ..
        } = item
        {
            expected.insert(bool_mask.name.as_str());
        }
    }
    if catalog.core.is_some() {
        expected.extend(CORE_ITEMS);
    }
    if actual != expected {
        anyhow::bail!(
            "generated Rust/provenance symbol bijection differs (Rust: {}; provenance: {})",
            actual.into_iter().collect::<Vec<_>>().join(", "),
            expected.into_iter().collect::<Vec<_>>().join(", ")
        );
    }
    Ok(())
}

fn render_combined_core_item(
    output: &mut String,
    name: &str,
    core: &CombinedCoreSection,
    supporting: &CombinedCoreSupportingSection,
) -> anyhow::Result<()> {
    match name {
        "XENUINE_DECRYPT" => writeln!(
            output,
            "pub const XENUINE_DECRYPT: StorageRva = StorageRva {{ value: 0x{:X}, authority: AuthorityKind::{:?} }};",
            core.xenuine_decrypt.value.0, core.xenuine_decrypt.authority
        )?,
        "UWORLD" => writeln!(
            output,
            "pub const UWORLD: StorageRva = StorageRva {{ value: 0x{:X}, authority: AuthorityKind::{:?} }};",
            core.uworld.value.0, core.uworld.authority
        )?,
        "GNAMES" => {
            let recipe = &core.gnames.value;
            let inner = recipe
                .inner_storage_rva
                .context("validated GNAMES recipe lost its inner checkpoint")?;
            let resume = recipe
                .inner_resume_operation
                .context("validated GNAMES recipe lost its resume operation")?;
            writeln!(
                output,
                "pub const GNAMES: GNamesRootRecipe = GNamesRootRecipe {{ authority: AuthorityKind::{:?}, registry_role: RegistryRole::{:?}, registry_layout: NameRegistryLayout::{:?}, storage_coordinate: CoordinateKind::{:?}, storage_rva: 0x{:X}, operations: GNAMES_ROOT_OPERATIONS, inner_storage_rva: Some(0x{:X}), inner_resume_operation: {}, chunks_member_offset: 0x{:X}, element_count_member_offset: 0x{:X}, chunk_count_member_offset: 0x{:X}, count_width: 0x{:X}, chunks_pointer: {}, element_count: {}, chunk_count: {}, entry_pointer_decodings: GNAMES_ENTRY_POINTER_DECODINGS, entry_header: {} }};",
                core.gnames.authority,
                recipe.registry_role,
                recipe.registry_layout,
                recipe.storage_coordinate,
                recipe.storage_rva.0,
                inner.0,
                resume,
                recipe.chunks_member_offset.0,
                recipe.element_count_member_offset.0,
                recipe.chunk_count_member_offset.0,
                recipe.count_width.0,
                render_core_pointer(recipe.chunks_pointer),
                render_core_pointer(recipe.element_count),
                render_core_pointer(recipe.chunk_count),
                render_core_pointer(recipe.entry_header),
            )?;
        }
        "GNAMES_INNER_STORAGE" => writeln!(
            output,
            "pub const GNAMES_INNER_STORAGE: StorageRva = StorageRva {{ value: 0x{:X}, authority: AuthorityKind::{:?} }};",
            supporting.gnames_inner_storage.value.0, supporting.gnames_inner_storage.authority
        )?,
        "GNAMES_PTR_READ" => writeln!(
            output,
            "pub const GNAMES_PTR_READ: u32 = 0x{:X}; // Bootstrap semantic compatibility projection: GNAMES chunks pointer member offset.",
            supporting.gnames_ptr_read.value.0
        )?,
        "CHUNK_SIZE" => writeln!(
            output,
            "pub const CHUNK_SIZE: RegistryCardinality = RegistryCardinality {{ value: 0x{:X}, authority: AuthorityKind::{:?} }};",
            core.chunk_size.value.0, core.chunk_size.authority
        )?,
        "GOBJECTS" => {
            let recipe = &core.gobjects.value;
            let slot_identity = recipe.item_layout.slot_identity.map_or_else(
                || "None".to_owned(),
                |identity| {
                    format!(
                        "Some(GObjectsSlotIdentity {{ member_offset: 0x{:X}, width: SlotIdentityWidth::{:?} }})",
                        identity.member_offset.0, identity.width
                    )
                },
            );
            writeln!(
                output,
                "pub const GOBJECTS: GObjectsRegistryRecipe = GObjectsRegistryRecipe {{ authority: AuthorityKind::{:?}, registry_role: RegistryRole::{:?}, registry_instance: ObjectRegistryInstance::{:?}, registry_layout: ObjectRegistryLayout::{:?}, storage_coordinate: CoordinateKind::{:?}, array_storage_rva: 0x{:X}, count_storage_rva: 0x{:X}, count_relation: StorageRelation {{ direction: RelativeDirection::{:?}, distance: 0x{:X} }}, array_pointer: {}, item_layout: GObjectsItemLayout {{ concrete_layout: ObjectRegistryItemLayout::{:?}, member_coordinate: CoordinateKind::{:?}, stride: 0x{:X}, object_pointer_offset: 0x{:X}, object_pointer: {}, slot_identity: {} }} }};",
                core.gobjects.authority,
                recipe.registry_role,
                recipe.registry_instance,
                recipe.registry_layout,
                recipe.storage_coordinate,
                recipe.array_storage_rva.0,
                recipe.count_storage_rva.0,
                recipe.count_relation.direction,
                recipe.count_relation.distance.0,
                render_core_pointer(recipe.array_pointer),
                recipe.item_layout.concrete_layout,
                recipe.item_layout.member_coordinate,
                recipe.item_layout.stride.0,
                recipe.item_layout.object_pointer_offset.0,
                render_core_pointer(recipe.item_layout.object_pointer),
                slot_identity,
            )?;
        }
        "GOBJECTS_ARRAY_STORAGE" => writeln!(
            output,
            "pub const GOBJECTS_ARRAY_STORAGE: StorageRva = StorageRva {{ value: 0x{:X}, authority: AuthorityKind::{:?} }};",
            supporting.gobjects_array_storage.value.0, supporting.gobjects_array_storage.authority
        )?,
        "GOBJECTS_COUNT_STORAGE" => writeln!(
            output,
            "pub const GOBJECTS_COUNT_STORAGE: StorageRva = StorageRva {{ value: 0x{:X}, authority: AuthorityKind::{:?} }};",
            supporting.gobjects_count_storage.value.0, supporting.gobjects_count_storage.authority
        )?,
        _ => anyhow::bail!("unknown locked combined Core item {name}"),
    }
    Ok(())
}

fn render_core_pointer(pointer: PointerDecoding) -> String {
    match pointer {
        PointerDecoding::Raw => "PointerDecoding::Raw".to_owned(),
        PointerDecoding::Xe { key, secondary } => format!(
            "PointerDecoding::Xe {{ key: {}, secondary: {secondary} }}",
            key.map_or_else(|| "None".to_owned(), |key| format!("Some(0x{:X})", key.0))
        ),
    }
}

/// Render a provenance-bound C++ view of accepted native runtime layout.
///
/// This is deliberately a companion to the reflected SDK, not an input to the
/// canonical SDK renderer: fields beyond `PropertiesSize` are not UProperties.
pub fn render_runtime_sdk(
    snapshot: &SdkSnapshot,
    catalog: &SelectedOffsetCatalog,
) -> anyhow::Result<Vec<u8>> {
    validate_catalog(catalog)?;
    if selected_build(snapshot) != catalog.build
        || snapshot.provenance.capture_id != catalog.capture_id
        || snapshot.runtime_refresh_id != catalog.runtime_refresh_id
    {
        anyhow::bail!("runtime SDK companion snapshot does not match selected catalog provenance");
    }
    snapshot.verify()?;

    let mut output = String::from(
        "#pragma once\n\
         #include <cstddef>\n\
         #include <cstdint>\n\n\
         // Generated selected runtime SDK companion. Do not edit.\n\
         // Runtime recipes appear only when current-invocation semantic discovery accepted them.\n\
         // Native runtime fields remain separate from reflected Engine_classes.h.\n\
         namespace dumper::runtime_sdk {\n\
         enum class PointerRecipe : std::uint8_t { Raw, Xe };\n\n\
         enum class PathRole : std::uint8_t { Module, World, Level, GameInstance, LocalPlayers, LocalPlayer, PlayerController, AcknowledgedPawn, ControllerPawn, Pawn, PlayerCameraManager, NativeActorContainer, ActorArray, ActorGcArray, Actor, RootComponent, SceneComponent, ComponentTransform, RootComponentTranslation, ComponentVelocity, BoneArray, TrajectoryGravityZ, ProjectileExplodeState, ItemDefinition };\n\
         enum class LocationKind : std::uint8_t { ModuleRva, MemberOffset };\n\
         enum class Transition : std::uint8_t { ModuleStorage, UObject, NativeContainer, Inline, Pointer, Array };\n\
         enum class ArrayOwner : std::uint8_t { UObject, NativeContainer, Inline };\n\n\
         struct PathEdge { PathRole source; PathRole destination; LocationKind location_kind; std::uint32_t location; PointerRecipe pointer; Transition transition; };\n\
         struct ArrayGeometry { ArrayOwner owner; std::uint32_t field_offset; std::uint32_t data_member_offset; std::uint32_t count_member_offset; std::uint32_t capacity_member_offset; PointerRecipe data_pointer; PointerRecipe element_pointer; };\n\n",
    );
    for item in &catalog.items {
        let SelectedCatalogItem::Recipe {
            name,
            target: RuntimeDiscoveryTargetId::ActorList | RuntimeDiscoveryTargetId::ActorGcList,
            recipe,
            ..
        } = item
        else {
            continue;
        };
        let output_name = catalog.layout.output_name(name);
        for (discovery, path) in published_discovery_paths(recipe) {
            render_cpp_path_recipe(&mut output, output_name, discovery, path)?;
        }
    }

    if let Some(path) = selected_discovery_path(catalog, RuntimeOffsetId::ActorsForGc) {
        let array = path
            .array
            .as_ref()
            .context("accepted ActorsForGC path lacks array geometry")?;
        output.push_str("// Inline native-tail TArray; this is not a reflected UProperty.\n");
        output.push_str("struct ULevelRuntimeLayout final {\n");
        writeln!(
            output,
            "    static constexpr std::uint32_t ActorsForGC = 0x{:X};",
            array.field_offset.0
        )?;
        output.push_str("};\n\n");
    }
    if let Some(path) = selected_discovery_path(catalog, RuntimeOffsetId::ActorsArray) {
        render_primary_actor_cpp_views(&mut output, path)?;
    }
    output.push_str("} // namespace dumper::runtime_sdk\n");
    Ok(output.into_bytes())
}

fn render_primary_actor_cpp_views(
    output: &mut String,
    path: &PublishedPathRecipe,
) -> anyhow::Result<()> {
    let array = path
        .array
        .as_ref()
        .context("accepted primary Actor List path lacks Actor Array geometry")?;
    if array.owner != RuntimeArrayOwner::NativeContainer
        || array.element_destination != RuntimePathRole::Actor
    {
        anyhow::bail!("accepted primary Actor List has an invalid array owner or destination");
    }
    let container_edge = path
        .edges
        .iter()
        .find(|edge| {
            edge.source == RuntimePathRole::Level
                && edge.destination == RuntimePathRole::NativeActorContainer
        })
        .context("accepted primary Actor List has no Level-to-container edge")?;
    let array_edge = path
        .edges
        .iter()
        .find(|edge| {
            edge.source == RuntimePathRole::NativeActorContainer
                && edge.destination == RuntimePathRole::ActorArray
        })
        .context("accepted primary Actor List has no container-to-array edge")?;
    let PublishedPathLocation::MemberOffset(container_offset) = container_edge.location else {
        anyhow::bail!("primary Actor Container location is not Level-relative");
    };
    let PublishedPathLocation::MemberOffset(array_offset) = array_edge.location else {
        anyhow::bail!("primary Actor Array location is not container-relative");
    };
    if array_offset != array.field_offset
        || !matches!(
            container_edge.transition,
            RuntimeTransitionKind::UObject | RuntimeTransitionKind::NativeContainer
        )
        || array_edge.transition != RuntimeTransitionKind::Array
        || array_edge.pointer_recipe != array.data_recipe
    {
        anyhow::bail!("primary Actor List edges and nested Actor Array geometry disagree");
    }

    let mut fields = vec![
        (
            array.data_member_offset.0,
            8u32,
            "std::uint64_t",
            "DataStorage",
        ),
        (array.count_member_offset.0, 4u32, "std::int32_t", "Count"),
        (
            array.capacity_member_offset.0,
            4u32,
            "std::int32_t",
            "Capacity",
        ),
    ];
    fields.sort_by_key(|field| field.0);
    let mut cursor = 0u32;
    output.push_str(
        "// Primary Actor List native views. The Level member stores a target address;\n\
         // the Actor Array header is in the separately allocated native container.\n\
         #pragma pack(push, 1)\n\
         struct ActorArrayHeader final {\n",
    );
    for (offset, size, ty, name) in fields {
        if offset < cursor {
            anyhow::bail!("primary Actor Array geometry contains overlapping members");
        }
        if offset > cursor {
            writeln!(
                output,
                "    std::byte _pad_{cursor:X}[0x{:X}];",
                offset - cursor
            )?;
        }
        writeln!(output, "    {ty} {name};")?;
        cursor = offset
            .checked_add(size)
            .context("primary Actor Array member end overflow")?;
    }
    let header_size = cursor
        .checked_add(7)
        .context("primary Actor Array header size overflow")?
        & !7;
    if header_size > cursor {
        writeln!(
            output,
            "    std::byte _pad_{cursor:X}[0x{:X}];",
            header_size - cursor
        )?;
    }
    output.push_str("};\n");
    writeln!(
        output,
        "static_assert(sizeof(ActorArrayHeader) == 0x{header_size:X});"
    )?;
    for (name, offset) in [
        ("DataStorage", array.data_member_offset.0),
        ("Count", array.count_member_offset.0),
        ("Capacity", array.capacity_member_offset.0),
    ] {
        writeln!(
            output,
            "static_assert(offsetof(ActorArrayHeader, {name}) == 0x{offset:X});"
        )?;
    }
    output.push_str("\nstruct NativeActorContainerPrefix final {\n");
    if array.field_offset.0 > 0 {
        writeln!(
            output,
            "    std::byte _pad_0[0x{:X}];",
            array.field_offset.0
        )?;
    }
    output.push_str("    ActorArrayHeader Actors;\n};\n");
    writeln!(
        output,
        "static_assert(offsetof(NativeActorContainerPrefix, Actors) == 0x{:X});",
        array.field_offset.0
    )?;
    output.push_str("#pragma pack(pop)\n\n");
    output.push_str("struct ActorArrayHeaderLayout final {\n");
    writeln!(
        output,
        "    static constexpr PointerRecipe DataPointer = PointerRecipe::{};",
        cpp_pointer_name(array.data_recipe)
    )?;
    writeln!(
        output,
        "    static constexpr PointerRecipe ElementPointer = PointerRecipe::{};",
        cpp_pointer_name(array.element_recipe)
    )?;
    output.push_str("};\n\nstruct ULevelPrimaryActorRuntimeLayout final {\n");
    output.push_str("    using NativeActorContainerStorage = std::uint64_t;\n");
    writeln!(
        output,
        "    static constexpr std::uint32_t NativeActorContainerStorageOffset = 0x{:X};",
        container_offset.0
    )?;
    writeln!(
        output,
        "    static constexpr PointerRecipe NativeActorContainerPointer = PointerRecipe::{};",
        cpp_pointer_name(container_edge.pointer_recipe)
    )?;
    writeln!(
        output,
        "    static constexpr std::uint32_t ActorArrayFieldOffset = 0x{:X};",
        array_offset.0
    )?;
    output.push_str("};\n\n");
    Ok(())
}

fn selected_discovery_path(
    catalog: &SelectedOffsetCatalog,
    discovery: RuntimeOffsetId,
) -> Option<&PublishedPathRecipe> {
    let mut paths = catalog.items.iter().filter_map(|item| {
        let SelectedCatalogItem::Recipe { recipe, .. } = item else {
            return None;
        };
        published_discovery_paths(recipe)
            .into_iter()
            .find_map(|(id, path)| (id == discovery).then_some(path))
    });
    let first = paths.next()?;
    paths.all(|path| path == first).then_some(first)
}

fn render_cpp_path_recipe(
    output: &mut String,
    target_name: &str,
    discovery: RuntimeOffsetId,
    path: &PublishedPathRecipe,
) -> anyhow::Result<()> {
    let prefix = format!("{target_name}_{discovery:?}").to_ascii_uppercase();
    writeln!(output, "inline constexpr PathEdge {prefix}_PATH[] = {{")?;
    for edge in &path.edges {
        let (location_kind, location) = match edge.location {
            PublishedPathLocation::ModuleRva(value) => ("ModuleRva", value),
            PublishedPathLocation::StorageRva(value) => ("StorageRva", value),
            PublishedPathLocation::MemberOffset(value) => ("MemberOffset", value),
        };
        writeln!(
            output,
            "    {{ PathRole::{:?}, PathRole::{:?}, LocationKind::{location_kind}, 0x{:X}, PointerRecipe::{}, Transition::{:?} }},",
            edge.source,
            edge.destination,
            location.0,
            cpp_pointer_name(edge.pointer_recipe),
            edge.transition
        )?;
    }
    output.push_str("};\n");
    if let Some(array) = &path.array {
        writeln!(
            output,
            "inline constexpr ArrayGeometry {prefix}_ARRAY = {{ ArrayOwner::{:?}, 0x{:X}, 0x{:X}, 0x{:X}, 0x{:X}, PointerRecipe::{}, PointerRecipe::{} }};",
            array.owner,
            array.field_offset.0,
            array.data_member_offset.0,
            array.count_member_offset.0,
            array.capacity_member_offset.0,
            cpp_pointer_name(array.data_recipe),
            cpp_pointer_name(array.element_recipe)
        )?;
    }
    output.push('\n');
    Ok(())
}

fn cpp_pointer_name(pointer: RuntimePointerRecipe) -> &'static str {
    match pointer {
        RuntimePointerRecipe::Raw => "Raw",
        RuntimePointerRecipe::CurrentInvocationXe => "Xe",
    }
}

fn alias_source_comment(authority: &SelectedAliasAuthority) -> String {
    match authority {
        SelectedAliasAuthority::PropertyOffsetAlias {
            path,
            component_offsets,
            deprecated,
            ..
        } => {
            let path = path
                .iter()
                .map(|step| format!("{}::{}::{}", step.package, step.owner, step.property))
                .collect::<Vec<_>>()
                .join(" -> ");
            let components = (component_offsets.len() > 1).then(|| {
                format!(
                    " [{}]",
                    component_offsets
                        .iter()
                        .map(|offset| format!("0x{:X}", offset.0))
                        .collect::<Vec<_>>()
                        .join(" + ")
                )
            });
            format!(
                "GObjects reflection: {path}{}{}",
                components.unwrap_or_default(),
                if *deprecated {
                    " (deprecated compatibility alias)"
                } else {
                    ""
                }
            )
        }
        SelectedAliasAuthority::TArrayMemberAlias {
            path,
            component_offsets,
            member,
            ..
        } => {
            let path = path
                .iter()
                .map(|step| format!("{}::{}::{}", step.package, step.owner, step.property))
                .collect::<Vec<_>>()
                .join(" -> ");
            let components = component_offsets
                .iter()
                .map(|offset| format!("0x{:X}", offset.0))
                .collect::<Vec<_>>()
                .join(" + ");
            format!("GObjects reflection + deterministic TArray::{member:?}: {path} [{components}]")
        }
        SelectedAliasAuthority::RuntimeOffsetAlias {
            target,
            discovery,
            edge_index,
        } => {
            format!("Runtime semantic discovery: {target:?}/{discovery:?} recipe edge {edge_index}")
        }
        SelectedAliasAuthority::RuntimeOffsetCompositionAlias {
            target,
            discovery,
            edge_indices,
        } => format!(
            "Runtime semantic discovery: {target:?}/{discovery:?} recipe edges {}",
            edge_indices
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(" + ")
        ),
        SelectedAliasAuthority::ReviewedBuildPinned {
            binding,
            path,
            component_offsets,
            ..
        } => {
            let path = path
                .iter()
                .map(|step| format!("{}::{}::{}", step.package, step.owner, step.property))
                .collect::<Vec<_>>()
                .join(" -> ");
            let components = (component_offsets.len() > 1).then(|| {
                format!(
                    " [{}]",
                    component_offsets
                        .iter()
                        .map(|offset| format!("0x{:X}", offset.0))
                        .collect::<Vec<_>>()
                        .join(" + ")
                )
            });
            format!(
                "Reviewed build-pinned SDK authority: {} v{} {path}{}",
                binding.definition_id,
                binding.definition_version,
                components.unwrap_or_default()
            )
        }
        SelectedAliasAuthority::ReviewedBuildPinnedTArrayMember {
            binding,
            path,
            component_offsets,
            member,
            ..
        } => {
            let path = path
                .iter()
                .map(|step| format!("{}::{}::{}", step.package, step.owner, step.property))
                .collect::<Vec<_>>()
                .join(" -> ");
            let components = component_offsets
                .iter()
                .map(|offset| format!("0x{:X}", offset.0))
                .collect::<Vec<_>>()
                .join(" + ");
            format!(
                "Reviewed build-pinned SDK authority: {} v{} deterministic TArray::{member:?} {path} [{components}]",
                binding.definition_id, binding.definition_version
            )
        }
    }
}

fn published_recipe_matches_target(
    recipe: &PublishedTargetRecipe,
    target: RuntimeDiscoveryTargetId,
) -> bool {
    matches!(
        (recipe, target),
        (
            PublishedTargetRecipe::ActorList { .. },
            RuntimeDiscoveryTargetId::ActorList
        ) | (
            PublishedTargetRecipe::ActorGcList { .. },
            RuntimeDiscoveryTargetId::ActorGcList
        ) | (
            PublishedTargetRecipe::PlayerController { .. },
            RuntimeDiscoveryTargetId::PlayerController
        ) | (
            PublishedTargetRecipe::LocalPawn { .. },
            RuntimeDiscoveryTargetId::LocalPawn
        ) | (
            PublishedTargetRecipe::CameraManager { .. },
            RuntimeDiscoveryTargetId::CameraManager
        ) | (
            PublishedTargetRecipe::RootComponent { .. },
            RuntimeDiscoveryTargetId::RootComponent
        ) | (
            PublishedTargetRecipe::ComponentTransform { .. },
            RuntimeDiscoveryTargetId::ComponentTransform
        ) | (
            PublishedTargetRecipe::ProjectileExplodeState { .. },
            RuntimeDiscoveryTargetId::ProjectileExplodeState
        ) | (
            PublishedTargetRecipe::ItemDefinition { .. },
            RuntimeDiscoveryTargetId::ItemDefinition
        )
    )
}

fn published_discovery_paths(
    recipe: &PublishedTargetRecipe,
) -> Vec<(RuntimeOffsetId, &PublishedPathRecipe)> {
    match recipe {
        PublishedTargetRecipe::ActorList { path } => {
            vec![(RuntimeOffsetId::ActorsArray, path)]
        }
        PublishedTargetRecipe::ActorGcList { path } => {
            vec![(RuntimeOffsetId::ActorsForGc, path)]
        }
        PublishedTargetRecipe::PlayerController {
            game_instance,
            local_players,
            player_controller,
        } => vec![
            (RuntimeOffsetId::GameInstance, game_instance),
            (RuntimeOffsetId::LocalPlayers, local_players),
            (RuntimeOffsetId::PlayerController, player_controller),
        ],
        PublishedTargetRecipe::LocalPawn { alternatives } => alternatives
            .iter()
            .map(|alternative| (alternative.discovery, &alternative.path))
            .collect(),
        PublishedTargetRecipe::CameraManager { path } => {
            vec![(RuntimeOffsetId::PlayerCameraManager, path)]
        }
        PublishedTargetRecipe::RootComponent { path } => {
            vec![(RuntimeOffsetId::RootComponent, path)]
        }
        PublishedTargetRecipe::ComponentTransform {
            component_to_world,
            root_component_translation,
        } => vec![
            (RuntimeOffsetId::ComponentToWorld, component_to_world),
            (
                RuntimeOffsetId::RootComponentTranslation,
                root_component_translation,
            ),
        ],
        PublishedTargetRecipe::ProjectileExplodeState { path } => {
            vec![(RuntimeOffsetId::ProjectileExplodeState, path)]
        }
        PublishedTargetRecipe::ItemDefinition { path } => {
            vec![(RuntimeOffsetId::ItemDefinition, path)]
        }
    }
}

#[cfg(test)]
fn recipe_paths(recipe: &PublishedTargetRecipe) -> Vec<&PublishedPathRecipe> {
    published_discovery_paths(recipe)
        .into_iter()
        .map(|(_, path)| path)
        .collect()
}

fn render_path(path: &PublishedPathRecipe) -> String {
    let edges = path
        .edges
        .iter()
        .map(|edge| {
            let location = match edge.location {
                PublishedPathLocation::ModuleRva(value) => {
                    format!("PathLocation::ModuleRva(0x{:X})", value.0)
                }
                PublishedPathLocation::StorageRva(value) => {
                    format!("PathLocation::StorageRva(0x{:X})", value.0)
                }
                PublishedPathLocation::MemberOffset(value) => {
                    format!("PathLocation::MemberOffset(0x{:X})", value.0)
                }
            };
            format!(
                "PathEdge {{ source: PathRole::{:?}, destination: PathRole::{:?}, location: {location}, pointer_decoding: PointerRecipe::{}, transition: Transition::{:?} }}",
                edge.source,
                edge.destination,
                pointer_name(edge.pointer_recipe),
                edge.transition
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let array = path
        .array
        .as_ref()
        .map_or_else(|| "None".into(), render_array);
    format!("PathRecipe {{ edges: &[{edges}], array: {array} }}")
}

fn render_array(array: &PublishedArrayGeometry) -> String {
    let element_index = array
        .element_index
        .map_or_else(|| "None".into(), |index| format!("Some(0x{:X})", index.0));
    format!(
        "Some(ArrayGeometry {{ owner: ArrayOwner::{:?}, field_offset: 0x{:X}, data_member_offset: 0x{:X}, count_member_offset: 0x{:X}, capacity_member_offset: 0x{:X}, data_decoding: PointerRecipe::{}, element_decoding: PointerRecipe::{}, element_index: {element_index}, element_destination: PathRole::{:?} }})",
        array.owner,
        array.field_offset.0,
        array.data_member_offset.0,
        array.count_member_offset.0,
        array.capacity_member_offset.0,
        pointer_name(array.data_recipe),
        pointer_name(array.element_recipe),
        array.element_destination,
    )
}

fn pointer_name(pointer: RuntimePointerRecipe) -> &'static str {
    match pointer {
        RuntimePointerRecipe::Raw => "Raw",
        RuntimePointerRecipe::CurrentInvocationXe => "Xe",
    }
}

fn selected_build(snapshot: &SdkSnapshot) -> PublishedBuildIdentity {
    PublishedBuildIdentity {
        game_version: snapshot.provenance.build.game_version.clone(),
        timestamp: HexU32(snapshot.provenance.build.module.timestamp),
        image_size: HexU32(snapshot.provenance.build.module.image_size),
    }
}

pub fn provenance_path_for(rust_path: &Path) -> PathBuf {
    sibling_with_suffix(rust_path, "-provenance.json")
}

pub fn report_path_for(rust_path: &Path) -> PathBuf {
    sibling_with_suffix(rust_path, "-discovery-report.json")
}

pub fn runtime_sdk_path_for(rust_path: &Path) -> PathBuf {
    sibling_with_suffix(rust_path, "-runtime-sdk.h")
}

fn sibling_with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("selected-offsets");
    path.with_file_name(format!("{stem}{suffix}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offset_generator::{
        ReflectionSelection, ReflectionSelector, RuntimeInvariantId, SelectionManifest,
        SemanticAliasSelector, TypePredicate,
    };
    use crate::runtime_selection::{RuntimeCompatibilityOptions, RuntimeTargetOutcomeRecord};
    use crate::sdk_snapshot::{
        AggregateIdentity, AggregateKind, BoundaryKind, CandidateAccounting, DiscoveryDependency,
        DiscoveryOutcome, DiscoveryReference, NormalizedType, RuntimeArrayGeometry,
        RuntimeDiscoveryRecord, RuntimePathEdge, RuntimeTargetRecipe, SdkAggregate, SdkPackage,
        SdkProperty, ValidationPredicate,
    };

    fn fixture() -> (SdkSnapshot, SelectionManifest) {
        let provenance = crate::sdk_snapshot::test_provenance("selected-v1", 7, 0x2000_0000);
        let (mut bootstrap_discoveries, runtime_discoveries) =
            crate::sdk_snapshot::test_required_discoveries(
                &provenance,
                0x1000,
                0x2000,
                0x3000,
                0x4000,
            );
        let gnames = bootstrap_discoveries
            .iter_mut()
            .find_map(|record| match record {
                crate::sdk_snapshot::BootstrapDiscoveryRecord::GNames(evidence) => {
                    match &mut evidence.outcome {
                        DiscoveryOutcome::Unique { value } => Some(value),
                        _ => None,
                    }
                }
                _ => None,
            })
            .expect("test fixture has a unique GNAMES discovery");
        gnames.root_pointer_dereferences = 1;
        gnames.inner_storage_rva = Some(0x1FE0);
        gnames.inner_resume_operation = Some(2);
        let actor = runtime_discoveries
            .iter()
            .find(|record| record.id == RuntimeOffsetId::ActorsArray)
            .unwrap();
        let request = RuntimeDiscoveryRequest::compile(
            [RuntimeDiscoveryTargetId::ActorList].into_iter().collect(),
            RuntimeCompatibilityOptions::default(),
        )
        .unwrap();
        let target_outcome = RuntimeTargetOutcomeRecord {
            target: RuntimeDiscoveryTargetId::ActorList,
            outcome: DiscoveryOutcome::Unique {
                value: RuntimeTargetRecipe::ActorList {
                    path: actor.path.clone().unwrap(),
                },
            },
            build: provenance.build.clone(),
            capture_id: provenance.capture_id.clone(),
            runtime_refresh_id: None,
            accounting: CandidateAccounting {
                examined: actor.accounting.examined.max(1),
                viable: 1,
                accepted: 1,
            },
            anchors: actor.anchors.clone(),
            validations: actor.validations.clone(),
            dependencies: vec![],
            blocked_by: vec![],
        };
        let property = SdkProperty {
            name: "CurrentLevel".into(),
            property_class: "ObjectProperty".into(),
            cpp_type: "ULevel*".into(),
            offset: 0x30,
            element_size: 8,
            array_dim: 1,
            size: 8,
            flags: 0,
            bool_mask: None,
            normalized_type: NormalizedType {
                boundary: BoundaryKind::UObjectReference,
                target: Some(AggregateIdentity {
                    package: "Engine".into(),
                    owner_kind: AggregateKind::Class,
                    owner: "Level".into(),
                }),
            },
        };
        let aggregate = |name: &str, properties| SdkAggregate {
            kind: AggregateKind::Class,
            metaclass: "Class".into(),
            package: "Engine".into(),
            name: name.into(),
            cpp_name: format!("U{name}"),
            super_cpp_name: None,
            super_size: 0,
            size: 0x100,
            alignment: 8,
            properties,
            functions: vec![],
        };
        let mut snapshot = SdkSnapshot {
            schema_version: crate::sdk_snapshot::SDK_INDEX_SCHEMA_VERSION,
            authority_model: crate::sdk_snapshot::SdkAuthorityModel::CurrentInvocationSemantic,
            provenance,
            runtime_refresh_id: Some(
                RuntimeRefreshId::new("runtime-refresh-selected-publication-v1").unwrap(),
            ),
            declaration_relationships: Vec::new(),
            enum_references: Vec::new(),
            registry_walks: SdkSnapshot::default().registry_walks,
            packages: BTreeMap::from([(
                "Engine".into(),
                SdkPackage {
                    classes: vec![
                        aggregate("World", vec![property]),
                        aggregate("Level", vec![]),
                    ],
                    ..SdkPackage::default()
                },
            )]),
            bootstrap_discoveries,
            runtime_discoveries,
            runtime_request: request.clone(),
            runtime_target_outcomes: vec![target_outcome],
        };
        snapshot.populate_test_declaration_relationships();
        eagerize_capture(&mut snapshot);
        let mut manifest = SelectionManifest {
            runtime_targets: request.selected_targets.clone(),
            compatibility: request.compatibility,
            ..SelectionManifest::default()
        };
        complete_layout(&mut manifest);
        (snapshot, manifest)
    }

    fn eagerize_capture(snapshot: &mut SdkSnapshot) {
        snapshot.runtime_request = RuntimeDiscoveryRequest::all_supported();
        for discovery in RuntimeDiscoveryTargetId::ALL
            .into_iter()
            .flat_map(RuntimeDiscoveryTargetId::required_discoveries)
            .copied()
            .collect::<BTreeSet<_>>()
        {
            if snapshot
                .runtime_discoveries
                .iter()
                .all(|record| record.id != discovery)
            {
                snapshot.runtime_discoveries.push(
                    crate::capture_profile::unsupported_optional_record(
                        discovery,
                        snapshot.provenance.build.clone(),
                        snapshot.provenance.capture_id.clone(),
                        "selected-publication fixture retained a typed eager omission",
                    ),
                );
            }
        }
        if let Some(refresh_id) = snapshot.runtime_refresh_id.clone() {
            snapshot.bind_runtime_refresh_epoch(refresh_id);
        }
        snapshot.runtime_target_outcomes = crate::live_capture::build_target_outcomes(snapshot);
        snapshot.verify_eager_runtime_accounting().unwrap();
    }

    fn external_coverage_fixture() -> (SdkSnapshot, SelectionManifest) {
        let (mut snapshot, mut manifest) = fixture();
        let reference_property = |name: &str, target: &str, offset: u32| SdkProperty {
            name: name.into(),
            property_class: "ObjectProperty".into(),
            cpp_type: format!("U{target}*"),
            offset,
            element_size: 8,
            array_dim: 1,
            size: 8,
            flags: 0,
            bool_mask: None,
            normalized_type: NormalizedType {
                boundary: BoundaryKind::UObjectReference,
                target: Some(AggregateIdentity {
                    package: "Engine".into(),
                    owner_kind: AggregateKind::Class,
                    owner: target.into(),
                }),
            },
        };
        let aggregate = |name: &str, properties| SdkAggregate {
            kind: AggregateKind::Class,
            metaclass: "Class".into(),
            package: "Engine".into(),
            name: name.into(),
            cpp_name: format!("U{name}"),
            super_cpp_name: None,
            super_size: 0,
            size: 0x200,
            alignment: 8,
            properties,
            functions: vec![],
        };
        let inline_property = SdkProperty {
            name: "CoverageInline".into(),
            property_class: "StructProperty".into(),
            cpp_type: "FCoverageInline".into(),
            offset: 0x40,
            element_size: 8,
            array_dim: 1,
            size: 8,
            flags: 0,
            bool_mask: None,
            normalized_type: NormalizedType {
                boundary: BoundaryKind::InlineStruct,
                target: Some(AggregateIdentity {
                    package: "Engine".into(),
                    owner_kind: AggregateKind::Struct,
                    owner: "CoverageInline".into(),
                }),
            },
        };
        let inline_value = SdkProperty {
            name: "Value".into(),
            property_class: "UInt32Property".into(),
            cpp_type: "std::uint32_t".into(),
            offset: 4,
            element_size: 4,
            array_dim: 1,
            size: 4,
            flags: 0,
            bool_mask: None,
            normalized_type: NormalizedType::default(),
        };
        let bool_property = SdkProperty {
            name: "RecentlyRendered".into(),
            property_class: "BoolProperty".into(),
            cpp_type: "bool".into(),
            offset: 0x40,
            element_size: 1,
            array_dim: 1,
            size: 1,
            flags: 0,
            bool_mask: Some(0x04),
            normalized_type: NormalizedType::default(),
        };
        let engine = snapshot.packages.get_mut("Engine").unwrap();
        engine
            .classes
            .iter_mut()
            .find(|aggregate| aggregate.name == "World")
            .unwrap()
            .properties
            .extend([inline_property, bool_property]);
        engine.classes.extend([
            aggregate(
                "PlayerController",
                vec![
                    reference_property("AcknowledgedPawn", "Pawn", 0x120),
                    reference_property("PlayerCameraManager", "PlayerCameraManager", 0x130),
                ],
            ),
            aggregate(
                "Controller",
                vec![reference_property("Pawn", "Pawn", 0x128)],
            ),
            aggregate(
                "Actor",
                vec![reference_property("RootComponent", "SceneComponent", 0x138)],
            ),
            aggregate("Pawn", vec![]),
            aggregate("PlayerCameraManager", vec![]),
            aggregate("SceneComponent", vec![]),
        ]);
        engine.structs.push(SdkAggregate {
            kind: AggregateKind::Struct,
            metaclass: "ScriptStruct".into(),
            package: "Engine".into(),
            name: "CoverageInline".into(),
            cpp_name: "FCoverageInline".into(),
            super_cpp_name: None,
            super_size: 0,
            size: 8,
            alignment: 4,
            properties: vec![inline_value],
            functions: vec![],
        });
        snapshot.packages.insert(
            "TslGame".into(),
            SdkPackage {
                classes: vec![
                    SdkAggregate {
                        kind: AggregateKind::Class,
                        metaclass: "Class".into(),
                        package: "TslGame".into(),
                        name: "*2a398b1137".into(),
                        cpp_name: "U_2a398b1137".into(),
                        super_cpp_name: Some("UAnimInstance".into()),
                        super_size: 0x3a8,
                        size: 0x418,
                        alignment: 8,
                        properties: vec![SdkProperty {
                            name: "GravityScale".into(),
                            property_class: "FloatProperty".into(),
                            cpp_type: "float".into(),
                            offset: 0x3bc,
                            element_size: 4,
                            array_dim: 1,
                            size: 4,
                            flags: 0,
                            bool_mask: None,
                            normalized_type: NormalizedType::default(),
                        }],
                        functions: vec![],
                    },
                    SdkAggregate {
                        kind: AggregateKind::Class,
                        metaclass: "Class".into(),
                        package: "TslGame".into(),
                        name: "TslWeapon_Trajectory".into(),
                        cpp_name: "ATslWeapon_Trajectory".into(),
                        super_cpp_name: Some("ATslWeapon_Gun".into()),
                        super_size: 0x1180,
                        size: 0x1500,
                        alignment: 8,
                        properties: vec![SdkProperty {
                            name: "*d4547d23ac".into(),
                            property_class: "FloatProperty".into(),
                            cpp_type: "float".into(),
                            offset: 0x117c,
                            element_size: 4,
                            array_dim: 1,
                            size: 4,
                            flags: 0,
                            bool_mask: None,
                            normalized_type: NormalizedType::default(),
                        }],
                        functions: vec![],
                    },
                ],
                ..SdkPackage::default()
            },
        );

        let template = snapshot
            .runtime_discoveries
            .iter()
            .find(|record| record.id == RuntimeOffsetId::GWorld)
            .unwrap()
            .clone();
        for (id, offset) in [
            (RuntimeOffsetId::AcknowledgedPawn, 0x120),
            (RuntimeOffsetId::ControllerPawn, 0x128),
            (RuntimeOffsetId::PlayerCameraManager, 0x130),
            (RuntimeOffsetId::RootComponent, 0x138),
        ] {
            snapshot
                .runtime_discoveries
                .retain(|record| record.id != id);
            let value = RuntimeDiscoveryValue::MemberOffset { offset };
            let (source, destination) = match id {
                RuntimeOffsetId::AcknowledgedPawn => (
                    RuntimePathRole::PlayerController,
                    RuntimePathRole::AcknowledgedPawn,
                ),
                RuntimeOffsetId::ControllerPawn => (
                    RuntimePathRole::PlayerController,
                    RuntimePathRole::ControllerPawn,
                ),
                RuntimeOffsetId::PlayerCameraManager => (
                    RuntimePathRole::PlayerController,
                    RuntimePathRole::PlayerCameraManager,
                ),
                RuntimeOffsetId::RootComponent => {
                    (RuntimePathRole::Actor, RuntimePathRole::RootComponent)
                }
                _ => unreachable!(),
            };
            snapshot.runtime_discoveries.push(RuntimeDiscoveryRecord {
                id,
                outcome: DiscoveryOutcome::Unique {
                    value: value.clone(),
                },
                build: snapshot.provenance.build.clone(),
                capture_id: snapshot.provenance.capture_id.clone(),
                runtime_refresh_id: None,
                accounting: template.accounting,
                anchors: template.anchors.clone(),
                validations: template.validations.clone(),
                dependencies: vec![],
                path: Some(RuntimePathRecipe {
                    edges: vec![RuntimePathEdge {
                        source,
                        destination,
                        location: RuntimePathLocation::MemberOffset(offset),
                        pointer_recipe: RuntimePointerRecipe::CurrentInvocationXe,
                        transition: RuntimeTransitionKind::UObject,
                    }],
                    array: None,
                }),
            });
        }
        for id in [
            RuntimeOffsetId::BoneArray,
            RuntimeOffsetId::ComponentVelocity,
            RuntimeOffsetId::TrajectoryGravityZ,
        ] {
            let record = snapshot
                .runtime_discoveries
                .iter_mut()
                .find(|record| record.id == id)
                .unwrap();
            record.outcome = DiscoveryOutcome::Unsupported {
                diagnostic: format!("{id:?} has no accepted fixture authority"),
            };
            record.accounting = CandidateAccounting {
                examined: 0,
                viable: 0,
                accepted: 0,
            };
            record.anchors.clear();
            record.validations.clear();
            record.path = None;
        }
        // Code-anchored native offset accepted from `.text`: a single inline
        // member edge from the Actor base to the ExplodeState field. The base
        // fixture's eager pass left this as a typed omission; promote it in place.
        {
            let projectile = snapshot
                .runtime_discoveries
                .iter_mut()
                .find(|record| record.id == RuntimeOffsetId::ProjectileExplodeState)
                .unwrap();
            projectile.outcome = DiscoveryOutcome::Unique {
                value: RuntimeDiscoveryValue::MemberOffset { offset: 0x638 },
            };
            projectile.accounting = CandidateAccounting {
                examined: 3,
                viable: 1,
                accepted: 1,
            };
            projectile.anchors = vec![
                SemanticAnchor::ExactClassName {
                    full_name: "/Script/TslGame.TslProjectile".into(),
                },
                SemanticAnchor::RuntimeValueInvariant {
                    description: "impact-path guard precedes the reflected TimeTillExplosion read on the same base".into(),
                },
            ];
            projectile.validations = vec![
                ValidationEvidence {
                    predicate: ValidationPredicate::ExactClassMembership,
                    sample_count: 1,
                    passed_count: 1,
                    detail: "the byte guard shares its base register with a reflected TimeTillExplosion movss".into(),
                },
                ValidationEvidence {
                    predicate: ValidationPredicate::CandidateExecutableStructure,
                    sample_count: 1,
                    passed_count: 1,
                    detail: "exactly one distinct byte-guard displacement survives".into(),
                },
            ];
            projectile.path = Some(RuntimePathRecipe {
                edges: vec![RuntimePathEdge {
                    source: RuntimePathRole::Actor,
                    destination: RuntimePathRole::ProjectileExplodeState,
                    location: RuntimePathLocation::MemberOffset(0x638),
                    pointer_recipe: RuntimePointerRecipe::Raw,
                    transition: RuntimeTransitionKind::Inline,
                }],
                array: None,
            });
        }
        // ItemDefinition: same shape — a code-anchored native offset promoted
        // from the eager pass's typed omission to a Unique member-pointer edge.
        {
            let item = snapshot
                .runtime_discoveries
                .iter_mut()
                .find(|record| record.id == RuntimeOffsetId::ItemDefinition)
                .unwrap();
            item.outcome = DiscoveryOutcome::Unique {
                value: RuntimeDiscoveryValue::MemberOffset { offset: 0xB0 },
            };
            item.accounting = CandidateAccounting {
                examined: 8,
                viable: 1,
                accepted: 1,
            };
            item.anchors = vec![
                SemanticAnchor::ExactClassName {
                    full_name: "/Script/TslGame.Item".into(),
                },
                SemanticAnchor::RuntimeValueInvariant {
                    description: "UItem override-float getter/setter prelude null-guards the loaded ItemDefinition pointer".into(),
                },
            ];
            item.validations = vec![ValidationEvidence {
                predicate: ValidationPredicate::CandidateExecutableStructure,
                sample_count: 1,
                passed_count: 1,
                detail: "exactly one distinct pointer displacement survives across the UItem override-float cluster".into(),
            }];
            item.path = Some(RuntimePathRecipe {
                edges: vec![RuntimePathEdge {
                    source: RuntimePathRole::Actor,
                    destination: RuntimePathRole::ItemDefinition,
                    location: RuntimePathLocation::MemberOffset(0xB0),
                    pointer_recipe: RuntimePointerRecipe::Raw,
                    transition: RuntimeTransitionKind::Pointer,
                }],
                array: None,
            });
        }
        snapshot.populate_test_declaration_relationships();
        eagerize_capture(&mut snapshot);

        manifest.runtime_targets = [
            RuntimeDiscoveryTargetId::LocalPawn,
            RuntimeDiscoveryTargetId::CameraManager,
            RuntimeDiscoveryTargetId::RootComponent,
            RuntimeDiscoveryTargetId::ComponentTransform,
            RuntimeDiscoveryTargetId::ProjectileExplodeState,
            RuntimeDiscoveryTargetId::ItemDefinition,
        ]
        .into_iter()
        .collect();
        let reflected = [
            "SPECTATED_COUNT",
            "LAST_TEAM_NUM",
            "GENDER",
            "MESH",
            "INVENTORY_FACADE",
            "INVENTORY",
            "INVENTORY_ITEMS",
            "EQUIPMENT",
            "EQUIPMENT_ITEMS",
            "ITEM_STACK_COUNT",
            "WEAPON_PROCESSOR",
            "EQUIPPED_WEAPONS",
            "WEAPON_TRAJECTORY_OVERRIDE",
            "WEAPON_TRAJECTORY_DATA",
            "TRAJECTORY_CONFIG",
            "MESH_3P_WEAPON",
            "WEAPON_ATTACHMENT_SLOT_RECORDS",
            "WEAPON_ATTACHMENT_ASSET_DATA",
            "WEAPON_ATTACHED_ITEM_INDICES",
            "ATTACHED_ITEMS",
            "FIRING_ATTACH_POINT",
            "SCOPING_ATTACH_POINT",
            "ZEROING_STATE_ARRAY",
            "DEFAULT_ZEROING_DISTANCES",
            "ATTACHMENT_OBJECTS_BOUNDED",
            "DISPROVED_PARTICLE_FIELD",
            "BALLISTIC_CURVE",
            "FLOAT_CURVES",
            "KEYS",
            "BALLISTIC_DRAG_SCALE",
            "BALLISTIC_DROP_SCALE",
            "ANIM_SCRIPT_INSTANCE",
            "VEHICLE_RIDER_COMPONENT",
            "LAST_VEHICLE_PAWN",
            "SEAT_INDEX",
            "TIME_TILL_EXPLOSION",
            "TRAINING_MAP_GRID",
            "DROPPED_ITEM",
            "ITEM_PACKAGE_ITEMS",
            "DROPPED_ITEM_GROUP_MANAGER",
            "DROPPED_ITEM_GROUP_COMPONENT_ITEM",
            "ACTOR_BLUEPRINT_CREATED_COMPONENTS",
            "ACTOR_INSTANCE_COMPONENTS",
            "SCENE_COMPONENT_ATTACH_CHILDREN",
        ];
        let composed = [
            "CAMERA_CACHE_FOV",
            "CAMERA_CACHE_LOCATION",
            "CAMERA_CACHE_ROTATION",
            "CURRENT_WEAPON_INDEX",
            "WEAPON_CONFIG_WEAPON_CLASS",
            "REPLICATED_MOVEMENT",
        ];
        manifest.reflection = reflected
            .into_iter()
            .map(|name| ReflectionSelection {
                name: name.into(),
                bool_mask: None,
                selector: ReflectionSelector::ExactPath {
                    path: vec![selector("World", "CurrentLevel")],
                },
            })
            .chain(composed.into_iter().map(|name| ReflectionSelection {
                name: name.into(),
                bool_mask: None,
                selector: ReflectionSelector::ExactPath {
                    path: vec![
                        selector("World", "CoverageInline"),
                        SdkSelector {
                            package: "Engine".into(),
                            owner_kind: AggregateKind::Struct,
                            owner: "CoverageInline".into(),
                            property: "Value".into(),
                        },
                    ],
                },
            }))
            .chain(std::iter::once(ReflectionSelection {
                name: "GRAVITY_SCALE".into(),
                bool_mask: None,
                selector: ReflectionSelector::ExactPath {
                    path: vec![SdkSelector {
                        package: "TslGame".into(),
                        owner_kind: AggregateKind::Class,
                        owner: "*2a398b1137".into(),
                        property: "GravityScale".into(),
                    }],
                },
            }))
            .chain(std::iter::once(ReflectionSelection {
                name: "TRAJECTORY_GRAVITY_Z".into(),
                bool_mask: None,
                selector: ReflectionSelector::ExactPath {
                    path: vec![SdkSelector {
                        package: "TslGame".into(),
                        owner_kind: AggregateKind::Class,
                        owner: "TslWeapon_Trajectory".into(),
                        property: "*d4547d23ac".into(),
                    }],
                },
            }))
            .chain(std::iter::once(ReflectionSelection {
                name: "RECENTLY_RENDERED".into(),
                bool_mask: Some("RECENTLY_RENDERED_MASK".into()),
                selector: ReflectionSelector::ExactPath {
                    path: vec![SdkSelector {
                        package: "Engine".into(),
                        owner_kind: AggregateKind::Class,
                        owner: "World".into(),
                        property: "RecentlyRendered".into(),
                    }],
                },
            }))
            .collect();
        manifest.external_consumer_coverage =
            Some(ExternalConsumerCoverageContract::external_address_table_v5());
        complete_layout(&mut manifest);
        manifest.layout.add_group("Weapons".into()).unwrap();
        manifest
            .layout
            .assign_to_group("TRAJECTORY_GRAVITY_Z", "Weapons")
            .unwrap();
        manifest.layout.add_group("Suspicious".into()).unwrap();
        manifest
            .layout
            .assign_to_group("GRAVITY_SCALE", "Suspicious")
            .unwrap();
        validate_manifest_for_generation(&manifest).unwrap();
        snapshot.verify().unwrap();
        (snapshot, manifest)
    }

    fn actor_gc_fixture() -> (SdkSnapshot, SelectionManifest) {
        let (mut snapshot, mut manifest) = fixture();
        let field_offset = 0x108;
        let path = RuntimePathRecipe {
            edges: vec![
                RuntimePathEdge {
                    source: RuntimePathRole::World,
                    destination: RuntimePathRole::Level,
                    location: RuntimePathLocation::MemberOffset(0x30),
                    pointer_recipe: RuntimePointerRecipe::CurrentInvocationXe,
                    transition: RuntimeTransitionKind::UObject,
                },
                RuntimePathEdge {
                    source: RuntimePathRole::Level,
                    destination: RuntimePathRole::ActorGcArray,
                    location: RuntimePathLocation::MemberOffset(field_offset),
                    pointer_recipe: RuntimePointerRecipe::Raw,
                    transition: RuntimeTransitionKind::Array,
                },
            ],
            array: Some(RuntimeArrayGeometry {
                owner: RuntimeArrayOwner::UObject,
                field_offset,
                data_member_offset: 0,
                count_member_offset: 8,
                capacity_member_offset: 12,
                data_recipe: RuntimePointerRecipe::CurrentInvocationXe,
                element_recipe: RuntimePointerRecipe::CurrentInvocationXe,
            }),
        };
        let value = RuntimeDiscoveryValue::ArrayField {
            field_offset,
            data_member_offset: 0,
            count_member_offset: 8,
            capacity_member_offset: 12,
        };
        let runtime_dependency = |discovery| DiscoveryDependency {
            discovery,
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
        };
        snapshot
            .runtime_discoveries
            .retain(|record| record.id != RuntimeOffsetId::ActorsForGc);
        snapshot.runtime_discoveries.push(RuntimeDiscoveryRecord {
            id: RuntimeOffsetId::ActorsForGc,
            outcome: DiscoveryOutcome::Unique { value },
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
            runtime_refresh_id: None,
            accounting: CandidateAccounting {
                examined: 8,
                viable: 1,
                accepted: 1,
            },
            anchors: vec![SemanticAnchor::RuntimeValueInvariant {
                description: "exact Level-owned Actor set overlaps the primary actor list".into(),
            }],
            validations: vec![ValidationEvidence {
                predicate: ValidationPredicate::ExactClassMembership,
                sample_count: 2,
                passed_count: 2,
                detail: "all retained actors are directly owned by the current Level".into(),
            }],
            dependencies: vec![
                runtime_dependency(DiscoveryReference::Runtime(RuntimeOffsetId::GWorld)),
                runtime_dependency(DiscoveryReference::Runtime(RuntimeOffsetId::ActorsArray)),
                runtime_dependency(DiscoveryReference::Bootstrap(
                    crate::sdk_snapshot::BootstrapDiscoveryId::ReflectionLayout,
                )),
            ],
            path: Some(path.clone()),
        });
        let request = RuntimeDiscoveryRequest::compile(
            [RuntimeDiscoveryTargetId::ActorGcList]
                .into_iter()
                .collect(),
            RuntimeCompatibilityOptions::default(),
        )
        .unwrap();
        snapshot.runtime_request = request.clone();
        snapshot.runtime_target_outcomes = vec![RuntimeTargetOutcomeRecord {
            target: RuntimeDiscoveryTargetId::ActorGcList,
            outcome: DiscoveryOutcome::Unique {
                value: RuntimeTargetRecipe::ActorGcList {
                    actor_list: snapshot
                        .runtime_discoveries
                        .iter()
                        .find(|record| record.id == RuntimeOffsetId::ActorsArray)
                        .and_then(|record| record.path.clone())
                        .unwrap(),
                    path,
                },
            },
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
            runtime_refresh_id: None,
            accounting: CandidateAccounting {
                examined: 8,
                viable: 1,
                accepted: 1,
            },
            anchors: vec![SemanticAnchor::RuntimeValueInvariant {
                description: "native Level tail candidate accepted uniquely".into(),
            }],
            validations: vec![ValidationEvidence {
                predicate: ValidationPredicate::ExactClassMembership,
                sample_count: 2,
                passed_count: 2,
                detail: "accepted native-tail elements are exact retained Actors".into(),
            }],
            dependencies: vec![RuntimeDiscoveryTargetId::ActorList],
            blocked_by: vec![],
        }];
        manifest.runtime_targets = request.selected_targets;
        complete_layout(&mut manifest);
        eagerize_capture(&mut snapshot);
        (snapshot, manifest)
    }

    fn complete_layout(manifest: &mut SelectionManifest) {
        manifest.reconcile_layout().unwrap();
        if !manifest
            .layout
            .groups
            .iter()
            .any(|group| group.name == "Selected Offsets")
        {
            manifest
                .layout
                .add_group("Selected Offsets".into())
                .unwrap();
        }
        let unassigned = manifest
            .layout
            .groups
            .iter()
            .find(|group| group.name == crate::selected_layout::UNASSIGNED_GROUP)
            .unwrap()
            .items
            .clone();
        for item in unassigned {
            manifest
                .layout
                .assign_to_group(&item, "Selected Offsets")
                .unwrap();
        }
    }

    fn compile_cpp_header(header: &str) {
        let root = std::env::temp_dir().join(format!(
            "selected-runtime-sdk-compile-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let source = root.join("runtime-sdk.cpp");
        std::fs::write(&source, header).unwrap();
        let candidates = std::env::var("CXX").ok().into_iter().chain([
            "clang++".into(),
            "g++".into(),
            "c++".into(),
        ]);
        let mut diagnostics = Vec::new();
        let mut compiled = false;
        for compiler in candidates {
            let Ok(output) = std::process::Command::new(&compiler)
                .arg("-std=c++20")
                .arg("-x")
                .arg("c++")
                .arg("-c")
                .arg(&source)
                .arg("-o")
                .arg(root.join("runtime-sdk.o"))
                .output()
            else {
                continue;
            };
            if output.status.success() {
                compiled = true;
                break;
            }
            diagnostics.push(format!(
                "{compiler}: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        assert!(
            compiled,
            "no available C++ compiler accepted the generated runtime SDK:\n{}",
            diagnostics.join("\n")
        );
        let _ = std::fs::remove_dir_all(root);
    }

    fn compile_rust_catalog(source_text: &str) {
        let root = std::env::temp_dir().join(format!(
            "selected-rust-compile-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let source = root.join("selected.rs");
        std::fs::write(&source, source_text).unwrap();
        let output = std::process::Command::new("rustc")
            .arg("--crate-type")
            .arg("lib")
            .arg("--edition")
            .arg("2024")
            .arg(&source)
            .arg("-o")
            .arg(root.join("selected.rlib"))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "rustc rejected the generated selected catalog:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let _ = std::fs::remove_dir_all(root);
    }

    fn pinned_fixture() -> (SdkSnapshot, SelectionManifest) {
        let (mut snapshot, mut manifest) = fixture();
        let binding = crate::pinned_sdk::reviewed_index_authority_binding();
        snapshot.authority_model = SdkAuthorityModel::ReviewedBuildPinned {
            binding: binding.clone(),
        };
        snapshot.provenance.build.game_version = "build-pinned-6A79AC3D".into();
        snapshot.provenance.build.module.timestamp = binding.module.timestamp;
        snapshot.provenance.build.module.image_size = binding.module.image_size;
        snapshot.bootstrap_discoveries.clear();
        snapshot.runtime_discoveries.clear();
        snapshot.runtime_refresh_id = None;
        snapshot.runtime_request = RuntimeDiscoveryRequest::empty();
        snapshot.runtime_target_outcomes.clear();
        manifest.runtime_targets.clear();
        manifest.compatibility = RuntimeCompatibilityOptions::default();
        manifest.reflection = vec![ReflectionSelection {
            name: "WORLD_LEVEL".into(),
            bool_mask: None,
            selector: ReflectionSelector::ExactPath {
                path: vec![SdkSelector {
                    package: "Engine".into(),
                    owner_kind: AggregateKind::Class,
                    owner: "World".into(),
                    property: "CurrentLevel".into(),
                }],
            },
        }];
        complete_layout(&mut manifest);
        snapshot.verify().unwrap();
        (snapshot, manifest)
    }

    #[test]
    fn actor_list_publishes_separate_property_runtime_aliases_and_typed_recipe() {
        let (snapshot, manifest) = fixture();
        let catalog = resolve_catalog(&snapshot, &manifest).unwrap();
        let names = catalog
            .items
            .iter()
            .map(SelectedCatalogItem::name)
            .collect::<BTreeSet<_>>();
        assert!(names.contains("CURRENT_LEVEL"));
        assert!(names.contains("ACTOR_CONTAINER"));
        assert!(names.contains("ACTORS_ARRAY"));
        assert!(names.contains("ACTOR_LIST_RECIPE"));
        assert!(names.contains("DecryptNameIndex"));
        assert!(names.contains("DecryptNameNumber"));
        let core = catalog.core.as_ref().expect("semantic catalog has Core");
        let supporting = catalog
            .core_supporting
            .as_ref()
            .expect("semantic catalog has Core supporting projections");
        assert_eq!(
            supporting.gnames_inner_storage.value,
            core.gnames.value.inner_storage_rva.unwrap()
        );
        assert_eq!(
            supporting.gnames_ptr_read.value,
            core.gnames.value.chunks_member_offset
        );
        assert_eq!(
            supporting.gnames_ptr_read.coordinate,
            CoordinateKind::MemberOffset
        );
        assert_eq!(
            supporting.gobjects_array_storage.value,
            core.gobjects.value.array_storage_rva
        );
        assert_eq!(
            supporting.gobjects_count_storage.value,
            core.gobjects.value.count_storage_rva
        );
        let json = serde_json::to_vec_pretty(&catalog).unwrap();
        let json_text = String::from_utf8(json.clone()).unwrap();
        assert!(json_text.contains("\"0x30\""));
        assert!(json_text.contains("\"0x20\""));
        assert!(json_text.contains("\"0x20000000\""));
        assert!(json_text.contains("\"source\": \"gobjects_reflection\""));
        assert!(json_text.contains("\"kind\": \"current_invocation_semantic\""));
        assert!(json_text.contains("\"artifact_kind\": \"combined_selected_offset_catalog\""));
        assert!(json_text.contains("\"core_supporting\""));
        assert!(!json_text.contains("reviewed_build_pinned"));
        assert!(!json_text.contains("\"component_offsets\": [\n          48"));
        assert!(
            serde_json::from_str::<SelectedOffsetCatalog>(&json_text.replacen("\"0x30\"", "48", 1))
                .is_err()
        );
        assert!(
            serde_json::from_str::<SelectedOffsetCatalog>(&json_text.replacen(
                "\"0x30\"",
                "\"0x030\"",
                1
            ))
            .is_err()
        );
        let decoded: SelectedOffsetCatalog = serde_json::from_slice(&json).unwrap();
        assert_eq!(decoded, catalog);
        let rust = String::from_utf8(render_rust(&catalog).unwrap()).unwrap();
        for symbol in CORE_ITEMS {
            assert!(
                rust.contains(&format!("pub const {symbol}:")),
                "missing {symbol} from combined Rust"
            );
        }
        assert!(rust.contains("inner_resume_operation: 2"));
        assert!(rust.contains(&format!(
            "pub const GNAMES_PTR_READ: u32 = 0x{:X}",
            core.gnames.value.chunks_member_offset.0
        )));
        assert!(rust.contains("slot_identity: None"));
        assert!(rust.contains("pub const CURRENT_LEVEL: PropertyOffset = PropertyOffset(0x30)"));
        assert!(rust.contains("pub const ACTOR_CONTAINER: NativeOffset"));
        assert!(rust.contains("pub const UWORLD: StorageRva = StorageRva { value: 0x4000"));
        assert!(rust.contains("pub const ACTOR_LIST_RECIPE: TargetRecipe"));
        assert!(rust.contains("pub fn DecryptNameIndex(raw: u32) -> u32"));
        assert!(rust.contains("pub fn DecryptNameNumber(raw: u32) -> u32"));
        assert!(rust.contains("// [Name Decoders]"));
        assert!(rust.contains("// Bootstrap semantic discovery: UObjectLayout Index decoder"));
        assert!(rust.contains("// GObjects reflection: Engine::World::CurrentLevel"));
        let runtime_sdk =
            String::from_utf8(render_runtime_sdk(&snapshot, &catalog).unwrap()).unwrap();
        assert!(runtime_sdk.contains("struct ActorArrayHeader final"));
        assert!(runtime_sdk.contains("struct NativeActorContainerPrefix final"));
        assert!(runtime_sdk.contains("NativeActorContainerStorageOffset = 0x80"));
        assert!(runtime_sdk.contains("ActorArrayFieldOffset = 0x20"));
        assert!(runtime_sdk.contains("PointerRecipe DataPointer = PointerRecipe::Raw"));
        assert!(runtime_sdk.contains("PointerRecipe ElementPointer = PointerRecipe::Raw"));
        assert!(runtime_sdk.contains("offsetof(ActorArrayHeader, DataStorage) == 0x0"));
        assert!(runtime_sdk.contains("offsetof(ActorArrayHeader, Count) == 0x8"));
        assert!(runtime_sdk.contains("offsetof(ActorArrayHeader, Capacity) == 0xC"));
        compile_cpp_header(&runtime_sdk);
        compile_rust_catalog(&rust);
    }

    #[test]
    fn row_settings_rename_both_output_kinds_and_omit_disabled_constants() {
        let (snapshot, mut manifest) = fixture();
        manifest
            .layout
            .set_output_name(DECRYPT_NAME_INDEX, "DecodeNameIndex".into())
            .unwrap();
        manifest
            .layout
            .set_output_name("ACTOR_LIST_RECIPE", "PLAYER_ACTORS_RECIPE".into())
            .unwrap();
        let required = manifest.required_output_symbols().unwrap();
        manifest
            .layout
            .set_enabled("ACTORS_ARRAY", false, &required)
            .unwrap();

        let catalog = resolve_catalog(&snapshot, &manifest).unwrap();
        assert!(
            catalog
                .items
                .iter()
                .any(|item| item.name() == "ACTOR_LIST_RECIPE")
        );
        assert!(
            !catalog
                .items
                .iter()
                .any(|item| item.name() == "ACTORS_ARRAY")
        );
        assert!(!catalog.layout.item_keys().contains("ACTORS_ARRAY"));
        assert_eq!(
            catalog.layout.output_name("ACTOR_LIST_RECIPE"),
            "PLAYER_ACTORS_RECIPE"
        );

        let rust = String::from_utf8(render_rust(&catalog).unwrap()).unwrap();
        assert!(rust.contains("pub fn DecodeNameIndex(raw: u32) -> u32"));
        assert!(!rust.contains("pub fn DecryptNameIndex(raw: u32) -> u32"));
        assert!(rust.contains("pub const PLAYER_ACTORS_RECIPE: TargetRecipe"));
        assert!(!rust.contains("pub const ACTOR_LIST_RECIPE:"));
        assert!(!rust.contains("pub const ACTORS_ARRAY:"));
        compile_rust_catalog(&rust);

        let provenance = serde_json::to_string_pretty(&catalog).unwrap();
        assert!(provenance.contains("\"output_name\": \"DecodeNameIndex\""));
        assert!(provenance.contains("\"output_name\": \"PLAYER_ACTORS_RECIPE\""));
        assert!(!provenance.contains("\"ACTORS_ARRAY\""));
    }

    #[test]
    fn disabled_unresolved_reflection_row_does_not_block_generation() {
        let (snapshot, mut manifest) = fixture();
        manifest.reflection.push(ReflectionSelection {
            name: "OPTIONAL_MISSING".into(),
            bool_mask: None,
            selector: ReflectionSelector::ExactPath {
                path: vec![SdkSelector {
                    package: "Engine".into(),
                    owner_kind: AggregateKind::Class,
                    owner: "World".into(),
                    property: "NotCaptured".into(),
                }],
            },
        });
        complete_layout(&mut manifest);
        let required = manifest.required_output_symbols().unwrap();
        manifest
            .layout
            .set_enabled("OPTIONAL_MISSING", false, &required)
            .unwrap();

        let catalog = resolve_catalog(&snapshot, &manifest).unwrap();
        assert!(
            !catalog
                .items
                .iter()
                .any(|item| item.name() == "OPTIONAL_MISSING")
        );
        assert!(!catalog.layout.item_keys().contains("OPTIONAL_MISSING"));
        let rust = String::from_utf8(render_rust(&catalog).unwrap()).unwrap();
        assert!(!rust.contains("OPTIONAL_MISSING"));
    }

    #[test]
    fn actor_list_publication_preserves_each_pointer_recipe_independently() {
        let (mut snapshot, manifest) = fixture();
        let actor_record = snapshot
            .runtime_discoveries
            .iter_mut()
            .find(|record| record.id == RuntimeOffsetId::ActorsArray)
            .unwrap();
        let path = actor_record.path.as_mut().unwrap();
        assert_eq!(path.edges.len(), 3);
        path.edges[0].pointer_recipe = RuntimePointerRecipe::Raw;
        path.edges[1].pointer_recipe = RuntimePointerRecipe::CurrentInvocationXe;
        path.edges[2].pointer_recipe = RuntimePointerRecipe::CurrentInvocationXe;
        let array = path.array.as_mut().unwrap();
        array.data_recipe = RuntimePointerRecipe::CurrentInvocationXe;
        array.element_recipe = RuntimePointerRecipe::Raw;
        eagerize_capture(&mut snapshot);
        snapshot.verify().unwrap();

        let catalog = resolve_catalog(&snapshot, &manifest).unwrap();
        let actor_path = catalog
            .items
            .iter()
            .find_map(|item| match item {
                SelectedCatalogItem::Recipe {
                    target: RuntimeDiscoveryTargetId::ActorList,
                    recipe: PublishedTargetRecipe::ActorList { path },
                    ..
                } => Some(path),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            actor_path
                .edges
                .iter()
                .map(|edge| edge.pointer_recipe)
                .collect::<Vec<_>>(),
            [
                RuntimePointerRecipe::Raw,
                RuntimePointerRecipe::CurrentInvocationXe,
                RuntimePointerRecipe::CurrentInvocationXe,
            ]
        );
        assert_eq!(
            actor_path.array.as_ref().unwrap().data_recipe,
            RuntimePointerRecipe::CurrentInvocationXe
        );
        assert_eq!(
            actor_path.array.as_ref().unwrap().element_recipe,
            RuntimePointerRecipe::Raw
        );

        let rust = String::from_utf8(render_rust(&catalog).unwrap()).unwrap();
        assert!(rust.contains(
            "PathRole::World, destination: PathRole::Level, location: PathLocation::MemberOffset(0x30), pointer_decoding: PointerRecipe::Raw"
        ));
        assert!(rust.contains(
            "PathRole::Level, destination: PathRole::NativeActorContainer, location: PathLocation::MemberOffset(0x80), pointer_decoding: PointerRecipe::Xe"
        ));
        assert!(rust.contains("data_decoding: PointerRecipe::Xe"));
        assert!(rust.contains("element_decoding: PointerRecipe::Raw"));

        let header = String::from_utf8(render_runtime_sdk(&snapshot, &catalog).unwrap()).unwrap();
        assert!(header.contains(
            "PathRole::World, PathRole::Level, LocationKind::MemberOffset, 0x30, PointerRecipe::Raw, Transition::UObject"
        ));
        assert!(header.contains("NativeActorContainerPointer = PointerRecipe::Xe"));
        assert!(header.contains("DataPointer = PointerRecipe::Xe"));
        assert!(header.contains("ElementPointer = PointerRecipe::Raw"));
    }

    #[test]
    fn complete_external_consumer_coverage_publishes_accepted_items_and_typed_omissions() {
        let (snapshot, manifest) = external_coverage_fixture();
        let catalog = resolve_catalog(&snapshot, &manifest).unwrap();
        let mut incomplete_capture = snapshot.clone();
        incomplete_capture
            .runtime_discoveries
            .retain(|record| record.id != RuntimeOffsetId::ComponentToWorld);
        assert!(
            build_live_runtime_capture_catalog(&incomplete_capture, &catalog)
                .unwrap_err()
                .to_string()
                .contains("no retained ComponentToWorld discovery record")
        );
        let coverage = catalog
            .external_consumer_coverage
            .as_ref()
            .expect("coverage intent is retained in provenance");
        assert!(matches!(
            catalog.items.iter().find(|item| item.name() == "RECENTLY_RENDERED"),
            Some(SelectedCatalogItem::Alias {
                value: HexU64(0x40),
                bool_mask: Some(PublishedPropertyBoolMask {
                    name,
                    value: HexU8(0x04),
                }),
                ..
            }) if name == "RECENTLY_RENDERED_MASK"
        ));
        let rust = render_rust(&catalog).unwrap();
        let rust = String::from_utf8(rust).unwrap();
        assert!(rust.contains(
            "pub const RECENTLY_RENDERED_MASK: PropertyBoolMask = PropertyBoolMask(0x4);"
        ));
        assert_eq!(coverage.entries.len(), 85);
        assert_eq!(
            catalog
                .items
                .iter()
                .filter(|item| matches!(
                    item,
                    SelectedCatalogItem::Recipe {
                        target: RuntimeDiscoveryTargetId::ActorList,
                        ..
                    }
                ))
                .count(),
            1
        );
        let root_dependencies = catalog
            .items
            .iter()
            .find_map(|item| match item {
                SelectedCatalogItem::Recipe {
                    target: RuntimeDiscoveryTargetId::RootComponent,
                    dependencies,
                    ..
                } => Some(dependencies.as_slice()),
                _ => None,
            })
            .unwrap();
        assert_eq!(root_dependencies, [RuntimeDiscoveryTargetId::ActorList]);
        assert!(catalog.items.iter().any(|item| matches!(
            item,
            SelectedCatalogItem::Recipe {
                target: RuntimeDiscoveryTargetId::ComponentTransform,
                dependencies,
                ..
            } if dependencies == &[RuntimeDiscoveryTargetId::ActorList]
        )));
        assert_eq!(
            catalog
                .items
                .iter()
                .filter(|item| matches!(
                    item,
                    SelectedCatalogItem::Recipe {
                        target: RuntimeDiscoveryTargetId::PlayerController,
                        ..
                    }
                ))
                .count(),
            1
        );
        assert!(matches!(
            catalog.items.iter().find(|item| item.name() == "OBJECT_ID"),
            Some(SelectedCatalogItem::Projection {
                value: HexU32(0x10),
                source: SelectedProjectionSource::UObjectLayout {
                    member: UObjectLayoutMember::NameIndex,
                    ..
                },
                ..
            })
        ));
        assert!(
            !catalog
                .items
                .iter()
                .any(|item| item.name() == "LOCAL_PLAYER")
        );
        assert!(matches!(
            catalog
                .items
                .iter()
                .find(|item| item.name() == "CURRENT_LEVEL"),
            Some(SelectedCatalogItem::Alias {
                coordinate: CoordinateKind::MemberOffset,
                offset_kind: SelectedOffsetKind::PropertyOffset,
                authority: SelectedAliasAuthority::PropertyOffsetAlias { .. },
                ..
            })
        ));
        for name in ["GAME_INSTANCE", "LOCAL_PLAYERS", "PLAYER_CONTROLLER"] {
            assert!(matches!(
                catalog.items.iter().find(|item| item.name() == name),
                Some(SelectedCatalogItem::Alias {
                    coordinate: CoordinateKind::MemberOffset,
                    offset_kind: SelectedOffsetKind::NativeOffset,
                    authority: SelectedAliasAuthority::RuntimeOffsetAlias { .. },
                    ..
                })
            ));
        }
        let mut wrong_property_kind = catalog.clone();
        let SelectedCatalogItem::Alias { offset_kind, .. } = wrong_property_kind
            .items
            .iter_mut()
            .find(|item| item.name() == "CURRENT_LEVEL")
            .unwrap()
        else {
            panic!("CURRENT_LEVEL must be a Property Offset Alias");
        };
        *offset_kind = SelectedOffsetKind::NativeOffset;
        assert!(validate_catalog(&wrong_property_kind).is_err());

        let mut wrong_runtime_coordinate = catalog.clone();
        let SelectedCatalogItem::Alias { coordinate, .. } = wrong_runtime_coordinate
            .items
            .iter_mut()
            .find(|item| item.name() == "GAME_INSTANCE")
            .unwrap()
        else {
            panic!("GAME_INSTANCE must be a Runtime Offset Alias");
        };
        *coordinate = CoordinateKind::ModuleRva;
        assert!(validate_catalog(&wrong_runtime_coordinate).is_err());
        assert!(matches!(
            catalog
                .items
                .iter()
                .find(|item| item.name() == "COMPONENT_TO_WORLD"),
            Some(SelectedCatalogItem::Alias {
                value: HexU64(0xc0),
                authority: SelectedAliasAuthority::RuntimeOffsetAlias { .. },
                ..
            })
        ));
        assert!(matches!(
            catalog
                .items
                .iter()
                .find(|item| item.name() == "ACTOR_ROOT_COMPONENT_POSITION"),
            Some(SelectedCatalogItem::Alias {
                value: HexU64(0xd0),
                authority: SelectedAliasAuthority::RuntimeOffsetCompositionAlias { .. },
                ..
            })
        ));
        assert!(matches!(
            catalog
                .items
                .iter()
                .find(|item| item.name() == "GRAVITY_SCALE"),
            Some(SelectedCatalogItem::Alias {
                value: HexU64(0x3bc),
                authority: SelectedAliasAuthority::PropertyOffsetAlias { .. },
                ..
            })
        ));
        assert!(matches!(
            catalog
                .items
                .iter()
                .find(|item| item.name() == "TRAJECTORY_GRAVITY_Z"),
            Some(SelectedCatalogItem::Alias {
                value: HexU64(0x117c),
                authority: SelectedAliasAuthority::PropertyOffsetAlias { .. },
                ..
            })
        ));
        assert_eq!(
            catalog
                .layout
                .groups
                .iter()
                .find(|group| group.name == "Suspicious")
                .map(|group| group.items.as_slice()),
            Some(["GRAVITY_SCALE".to_owned()].as_slice())
        );
        assert_eq!(
            catalog
                .layout
                .groups
                .iter()
                .find(|group| group.name == "Weapons")
                .map(|group| group.items.as_slice()),
            Some(["TRAJECTORY_GRAVITY_Z".to_owned()].as_slice())
        );

        let root = std::env::temp_dir().join(format!(
            "external-consumer-coverage-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let rust_path = root.join("selected-offsets.rs");
        let (provenance_path, report_path) =
            generate_artifacts(&snapshot, &manifest, &rust_path).unwrap();
        assert_eq!(load_provenance(&provenance_path).unwrap(), catalog);
        assert!(
            std::fs::read_to_string(&report_path)
                .unwrap()
                .contains("\"live_runtime_capture_catalog\"")
        );
        let report = load_discovery_report(&report_path).unwrap();
        let component_capture = report
            .live_runtime_capture_catalog
            .eager_targets
            .iter()
            .find(|entry| entry.target == RuntimeDiscoveryTargetId::ComponentTransform)
            .expect("Component Transform is explicitly cataloged as an eager live capture");
        assert_eq!(
            report.live_runtime_capture_catalog.eager_targets.len(),
            RuntimeDiscoveryTargetId::ALL.len()
        );
        assert_eq!(component_capture.target_status, DiscoveryStatus::Unique);
        assert!(component_capture.selected_for_publication);
        assert_eq!(
            component_capture
                .required_discoveries
                .iter()
                .map(|entry| (entry.discovery, entry.status))
                .collect::<Vec<_>>(),
            vec![
                (RuntimeOffsetId::ActorsArray, DiscoveryStatus::Unique),
                (RuntimeOffsetId::ComponentToWorld, DiscoveryStatus::Unique),
                (
                    RuntimeOffsetId::RootComponentTranslation,
                    DiscoveryStatus::Unique,
                ),
            ]
        );
        assert!(
            report
                .live_runtime_capture_catalog
                .eager_targets
                .iter()
                .flat_map(|entry| &entry.required_discoveries)
                .all(|entry| entry.discovery != RuntimeOffsetId::TrajectoryGravityZ),
            "reflected TrajectoryGravityZ must not masquerade as an eager runtime capture"
        );
        assert!(
            !report
                .live_runtime_capture_catalog
                .eager_targets
                .iter()
                .find(|entry| entry.target == RuntimeDiscoveryTargetId::ActorGcList)
                .expect("Actor GC List is still cataloged as an eager live attempt")
                .selected_for_publication
        );
        let mut tampered_report = report.clone();
        tampered_report
            .live_runtime_capture_catalog
            .eager_targets
            .iter_mut()
            .find(|entry| entry.target == RuntimeDiscoveryTargetId::ComponentTransform)
            .unwrap()
            .required_discoveries[1]
            .status = DiscoveryStatus::Missing;
        assert!(
            validate_report(&tampered_report)
                .unwrap_err()
                .to_string()
                .contains("target status disagrees")
        );
        let coverage_report = report
            .external_consumer_coverage
            .expect("Discovery Report contains External Consumer Coverage");
        assert_eq!(coverage_report.entries.len(), 85);
        assert_eq!(
            coverage_report
                .entries
                .iter()
                .map(|entry| entry.external_name.as_str())
                .collect::<Vec<_>>(),
            coverage
                .entries
                .iter()
                .map(|entry| entry.external_name.as_str())
                .collect::<Vec<_>>()
        );
        assert_eq!(
            coverage_report
                .entries
                .iter()
                .filter(|entry| matches!(
                    entry.outcome,
                    ExternalConsumerCoverageOutcome::Unresolved { .. }
                ))
                .count(),
            7
        );
        assert_eq!(
            coverage_report
                .entries
                .iter()
                .filter(|entry| matches!(
                    entry.outcome,
                    ExternalConsumerCoverageOutcome::Suspicious { .. }
                ))
                .count(),
            0
        );
        assert!(
            coverage_report
                .entries
                .iter()
                .all(|entry| match &entry.outcome {
                    ExternalConsumerCoverageOutcome::Accepted { emitted_items } => {
                        !emitted_items.is_empty()
                    }
                    ExternalConsumerCoverageOutcome::Unresolved {
                        discovery_status,
                        diagnostic,
                        ..
                    } => *discovery_status != DiscoveryStatus::Unique && !diagnostic.is_empty(),
                    ExternalConsumerCoverageOutcome::Suspicious {
                        emitted_candidate_items,
                        discovery_status,
                        diagnostic,
                        ..
                    } => {
                        !emitted_candidate_items.is_empty()
                            && *discovery_status != DiscoveryStatus::Unique
                            && !diagnostic.is_empty()
                    }
                })
        );
        let header = std::fs::read_to_string(runtime_sdk_path_for(&rust_path)).unwrap();
        compile_cpp_header(&header);
        assert!(header.contains("static_assert(sizeof(ActorArrayHeader) == 0x10)"));
        assert!(header.contains("offsetof(ActorArrayHeader, DataStorage) == 0x0"));
        assert!(header.contains("offsetof(ActorArrayHeader, Count) == 0x8"));
        assert!(header.contains("offsetof(ActorArrayHeader, Capacity) == 0xC"));
        let rust = std::fs::read_to_string(&rust_path).unwrap();
        compile_rust_catalog(&rust);
        assert!(rust.contains("pub const OBJECT_ID: u32 = 0x10"));
        assert!(rust.contains("pub const OBJECT_OUTER: u32 = 0x20"));
        assert!(rust.contains("pub const OBJECT_CLASS: u32 = 0x8"));
        assert!(rust.contains("pub const OBJECT_NAME_NUMBER: u32 = 0x14"));
        assert!(rust.contains("pub const COMPONENT_TO_WORLD: NativeOffset = NativeOffset(0xC0)"));
        assert!(rust.contains(
            "pub const ACTOR_ROOT_COMPONENT_POSITION: NativeOffset = NativeOffset(0xD0)"
        ));
        assert!(rust.contains("pub const EXPLODE_STATE: NativeOffset = NativeOffset(0x638)"));
        assert_eq!(
            rust.matches("RuntimeDiscovery::ProjectileExplodeState")
                .count(),
            1
        );
        assert!(rust.contains("pub const GRAVITY_SCALE: PropertyOffset = PropertyOffset(0x3BC)"));
        assert!(
            rust.contains(
                "pub const TRAJECTORY_GRAVITY_Z: PropertyOffset = PropertyOffset(0x117C)"
            )
        );
        assert_eq!(rust.matches("pub const ACTOR_LIST_RECIPE:").count(), 1);
        assert_eq!(rust.matches("RuntimeDiscovery::ActorsArray").count(), 1);
        for unresolved in ["BONE_ARRAY", "LAST_UPDATE_VELOCITY"] {
            assert!(
                !rust.contains(&format!("pub const {unresolved}:")),
                "unresolved coverage entry {unresolved} must not receive a Rust placeholder"
            );
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn runtime_sdk_rejects_build_capture_or_refresh_mismatches() {
        let (snapshot, manifest) = fixture();
        let catalog = resolve_catalog(&snapshot, &manifest).unwrap();

        let mut wrong_capture = snapshot.clone();
        wrong_capture.provenance.capture_id = CaptureId::new("other-capture").unwrap();
        assert!(
            render_runtime_sdk(&wrong_capture, &catalog)
                .unwrap_err()
                .to_string()
                .contains("does not match selected catalog provenance")
        );

        let mut wrong_refresh = snapshot.clone();
        wrong_refresh.runtime_refresh_id =
            Some(RuntimeRefreshId::new("runtime-refresh-other").unwrap());
        assert!(
            render_runtime_sdk(&wrong_refresh, &catalog)
                .unwrap_err()
                .to_string()
                .contains("does not match selected catalog provenance")
        );

        let mut wrong_build = snapshot;
        wrong_build.provenance.build.module.timestamp ^= 1;
        assert!(
            render_runtime_sdk(&wrong_build, &catalog)
                .unwrap_err()
                .to_string()
                .contains("does not match selected catalog provenance")
        );
    }

    #[test]
    fn actor_gc_list_publishes_a_complete_typed_runtime_sdk_companion() {
        let (snapshot, manifest) = actor_gc_fixture();
        let catalog = resolve_catalog(&snapshot, &manifest).unwrap();
        assert!(
            !catalog
                .items
                .iter()
                .any(|item| item.name() == "ACTORS_FOR_GC")
        );
        assert!(catalog.items.iter().any(|item| matches!(
            item,
            SelectedCatalogItem::Recipe {
                name,
                target: RuntimeDiscoveryTargetId::ActorGcList,
                recipe: PublishedTargetRecipe::ActorGcList { .. },
                ..
            } if name == "ACTOR_GC_LIST_RECIPE"
        )));

        let header = String::from_utf8(render_runtime_sdk(&snapshot, &catalog).unwrap()).unwrap();
        assert!(header.contains("struct ULevelRuntimeLayout"));
        assert!(header.contains("ActorsForGC = 0x108"));
        assert!(header.contains("not a reflected UProperty"));
        assert!(header.contains("PathRole::World, PathRole::Level"));
        assert!(header.contains("Transition::UObject"));
        assert!(header.contains("PathRole::Level, PathRole::ActorGcArray"));
        assert!(header.contains("Transition::Array"));
        assert!(header.contains(
            "ArrayOwner::UObject, 0x108, 0x0, 0x8, 0xC, PointerRecipe::Xe, PointerRecipe::Xe"
        ));
        assert!(!header.contains("ReflectedPropertiesSize"));

        let mut overlapping = snapshot.clone();
        overlapping
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes
            .iter_mut()
            .find(|aggregate| aggregate.name == "Level")
            .unwrap()
            .size = 0x110;
        assert!(
            overlapping
                .verify()
                .unwrap_err()
                .to_string()
                .contains("not an aligned native-tail field")
        );
        assert!(
            render_runtime_sdk(&overlapping, &catalog)
                .unwrap_err()
                .to_string()
                .contains("not an aligned native-tail field")
        );

        let root = std::env::temp_dir().join(format!(
            "selected-actor-gc-runtime-sdk-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let rust_path = root.join("selected.rs");
        generate_artifacts(&snapshot, &manifest, &rust_path).unwrap();
        let report = load_discovery_report(&report_path_for(&rust_path)).unwrap();
        assert!(report.core_complete);
        assert_eq!(report.core_detectors.len(), 4);
        assert_eq!(
            report.capture_request,
            RuntimeDiscoveryRequest::all_supported()
        );
        assert_eq!(
            report.publication_selection,
            manifest.runtime_request().unwrap()
        );
        assert_eq!(
            report.target_outcomes.len(),
            RuntimeDiscoveryTargetId::ALL.len()
        );
        assert_eq!(
            std::fs::read(runtime_sdk_path_for(&rust_path)).unwrap(),
            header.as_bytes()
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn pinned_exact_property_publishes_distinct_binding_and_preserves_manifest_entries() {
        let (snapshot, manifest) = pinned_fixture();
        let original_layout = manifest.layout.clone();
        let catalog = resolve_catalog(&snapshot, &manifest).unwrap();
        assert!(matches!(
            catalog.authority_model,
            SdkAuthorityModel::ReviewedBuildPinned { .. }
        ));
        assert!(catalog.request.is_empty());
        assert!(catalog.availability.is_empty());
        assert_eq!(catalog.items.len(), 1);
        assert!(matches!(
            &catalog.items[0],
            SelectedCatalogItem::Alias {
                name,
                value: HexU64(0x30),
                authority: SelectedAliasAuthority::ReviewedBuildPinned {
                    capture_id,
                    path,
                    component_offsets,
                    ..
                },
                ..
            } if name == "WORLD_LEVEL"
                && capture_id == &snapshot.provenance.capture_id
                && path.len() == 1
                && component_offsets == &[HexU32(0x30)]
        ));
        assert!(
            catalog
                .layout
                .groups
                .iter()
                .flat_map(|group| &group.items)
                .all(|item| item == "WORLD_LEVEL")
        );
        assert_eq!(manifest.layout, original_layout);
        assert!(
            manifest
                .layout
                .groups
                .iter()
                .flat_map(|group| &group.items)
                .any(|item| item == crate::selected_layout::DECRYPT_NAME_INDEX)
        );

        let root = std::env::temp_dir().join(format!(
            "selected-pinned-exact-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let rust_path = root.join("selected.rs");
        let (provenance_path, report_path) =
            generate_artifacts(&snapshot, &manifest, &rust_path).unwrap();
        assert_eq!(load_provenance(&provenance_path).unwrap(), catalog);
        let provenance_json = std::fs::read_to_string(&provenance_path).unwrap();
        assert!(provenance_json.contains("\"kind\": \"reviewed_build_pinned\""));
        assert!(provenance_json.contains("\"authority\": \"reviewed_build_pinned\""));
        assert!(provenance_json.contains("\"definition_id\""));
        assert!(provenance_json.contains("\"section_name\": \".text\""));
        assert!(provenance_json.contains(&format!(
            "\"capture_id\": \"{}\"",
            snapshot.provenance.capture_id.as_str()
        )));
        for forbidden in [
            "gobjects_reflection",
            "bootstrap_discovery",
            "runtime_discovery",
            "runtime_offset_alias",
        ] {
            assert!(!provenance_json.contains(forbidden), "{provenance_json}");
        }
        let report = load_discovery_report(&report_path).unwrap();
        assert!(!report.core_complete);
        assert!(report.core_detectors.is_empty());
        assert!(report.capture_request.is_empty());
        assert!(report.publication_selection.is_empty());
        assert!(report.target_outcomes.is_empty());
        let rust = std::fs::read_to_string(&rust_path).unwrap();
        assert!(rust.contains("pub const WORLD_LEVEL: PropertyOffset = PropertyOffset(0x30);"));
        assert!(rust.contains("Reviewed build-pinned SDK authority"));
        assert!(!rust.contains("pub fn DecryptName"));
        let runtime_sdk = std::fs::read_to_string(runtime_sdk_path_for(&rust_path)).unwrap();
        assert!(runtime_sdk.contains("Generated selected runtime SDK companion"));
        assert!(!runtime_sdk.contains("Generated from current-invocation semantic discovery"));
        assert!(!runtime_sdk.contains("constexpr PathEdge"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn tarray_count_projection_publishes_native_offset_with_typed_composition_provenance() {
        let (mut snapshot, mut manifest) = fixture();
        let world = &mut snapshot.packages.get_mut("Engine").unwrap().classes[0];
        world.size = 0x700;
        let items = &mut world.properties[0];
        items.name = "Items".into();
        items.property_class = "ArrayProperty".into();
        items.cpp_type = "TArray<UObject*>".into();
        items.offset = 0x618;
        items.element_size = 16;
        items.size = 16;
        items.normalized_type = NormalizedType {
            boundary: BoundaryKind::Array,
            target: None,
        };
        snapshot.populate_test_declaration_relationships();
        snapshot.verify().unwrap();

        manifest.runtime_targets.clear();
        manifest.compatibility = RuntimeCompatibilityOptions::default();
        manifest.reflection = vec![ReflectionSelection {
            name: "INVENTORY_ITEM_COUNT".into(),
            bool_mask: None,
            selector: ReflectionSelector::TArrayMember {
                path: vec![SdkSelector {
                    package: "Engine".into(),
                    owner_kind: AggregateKind::Class,
                    owner: "World".into(),
                    property: "Items".into(),
                }],
                member: crate::offset_generator::TArrayMember::Count,
            },
        }];
        complete_layout(&mut manifest);

        let catalog = resolve_catalog(&snapshot, &manifest).unwrap();
        assert!(matches!(
            catalog
                .items
                .iter()
                .find(|item| item.name() == "INVENTORY_ITEM_COUNT"),
            Some(SelectedCatalogItem::Alias {
                value: HexU64(0x620),
                coordinate: CoordinateKind::MemberOffset,
                offset_kind: SelectedOffsetKind::NativeOffset,
                bool_mask: None,
                authority: SelectedAliasAuthority::TArrayMemberAlias {
                    path,
                    component_offsets,
                    member: crate::offset_generator::TArrayMember::Count,
                    ..
                },
                ..
            }) if path.len() == 1 && component_offsets == &[HexU32(0x618), HexU32(0x8)]
        ));
        validate_catalog(&catalog).unwrap();
    }

    #[test]
    fn pinned_mixed_selection_aggregates_blockers_and_replaces_no_artifact() {
        let (snapshot, mut manifest) = pinned_fixture();
        manifest.runtime_targets.extend([
            RuntimeDiscoveryTargetId::ActorList,
            RuntimeDiscoveryTargetId::CameraManager,
        ]);
        manifest.compatibility.local_player_alias = true;
        manifest.reflection.extend([
            ReflectionSelection {
                name: "LIVE_WORLD".into(),
                bool_mask: None,
                selector: ReflectionSelector::SemanticAlias {
                    selector: SemanticAliasSelector {
                        owner: AggregateIdentity {
                            package: "Engine".into(),
                            owner_kind: AggregateKind::Class,
                            owner: "World".into(),
                        },
                        reflected_type: TypePredicate::CppType {
                            exact: "ULevel*".into(),
                        },
                        size: Some(8),
                        required_flags: 0,
                        neighborhood: Vec::new(),
                        runtime_validator: RuntimeInvariantId::WorldOwnership,
                    },
                },
            },
            ReflectionSelection {
                name: "MISSING_VALUE".into(),
                bool_mask: None,
                selector: ReflectionSelector::ExactPath {
                    path: vec![SdkSelector {
                        package: "Engine".into(),
                        owner_kind: AggregateKind::Class,
                        owner: "World".into(),
                        property: "DoesNotExist".into(),
                    }],
                },
            },
        ]);
        manifest.reconcile_layout().unwrap();

        let root = std::env::temp_dir().join(format!(
            "selected-pinned-blockers-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let rust_path = root.join("selected.rs");
        let provenance_path = provenance_path_for(&rust_path);
        let report_path = report_path_for(&rust_path);
        for (path, contents) in [
            (&rust_path, b"old rust".as_slice()),
            (&provenance_path, b"old provenance".as_slice()),
            (&report_path, b"old report".as_slice()),
        ] {
            std::fs::write(path, contents).unwrap();
        }

        let error = generate_artifacts(&snapshot, &manifest, &rust_path)
            .expect_err("mixed pinned selection must fail closed");
        let message = format!("{error:#}");
        for expected in [
            "Actor List",
            "Camera Manager",
            "LOCAL_PLAYER",
            "LIVE_WORLD",
            "MISSING_VALUE",
            "No selected artifact was replaced",
        ] {
            assert!(message.contains(expected), "missing {expected}: {message}");
        }
        assert_eq!(std::fs::read(&rust_path).unwrap(), b"old rust");
        assert_eq!(std::fs::read(&provenance_path).unwrap(), b"old provenance");
        assert_eq!(std::fs::read(&report_path).unwrap(), b"old report");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn pinned_exact_resolver_fails_closed_for_missing_ambiguous_drifted_and_invalid_layouts() {
        let (snapshot, manifest) = pinned_fixture();

        let mut missing_owner = manifest.clone();
        let ReflectionSelector::ExactPath { path } = &mut missing_owner.reflection[0].selector
        else {
            unreachable!()
        };
        path[0].owner = "MissingWorld".into();
        let error = resolve_catalog(&snapshot, &missing_owner)
            .unwrap_err()
            .to_string();
        assert!(error.contains("missing"), "{error}");
        assert!(error.contains("MissingWorld"), "{error}");

        let mut missing_member = manifest.clone();
        let ReflectionSelector::ExactPath { path } = &mut missing_member.reflection[0].selector
        else {
            unreachable!()
        };
        path[0].property = "MissingLevel".into();
        let error = resolve_catalog(&snapshot, &missing_member)
            .unwrap_err()
            .to_string();
        assert!(error.contains("MissingLevel"), "{error}");

        let mut ambiguous = snapshot.clone();
        let world = ambiguous
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes
            .iter_mut()
            .find(|aggregate| aggregate.name == "World")
            .unwrap();
        world.properties.push(world.properties[0].clone());
        let error = resolve_catalog(&ambiguous, &manifest)
            .unwrap_err()
            .to_string();
        assert!(error.contains("ambiguous"), "{error}");
        assert!(error.contains("2 declarations"), "{error}");

        let mut drifted_path = manifest.clone();
        let ReflectionSelector::ExactPath { path } = &mut drifted_path.reflection[0].selector
        else {
            unreachable!()
        };
        path.push(SdkSelector {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: "Level".into(),
            property: "Anything".into(),
        });
        let error = resolve_catalog(&snapshot, &drifted_path)
            .unwrap_err()
            .to_string();
        assert!(error.contains("cannot be composed"), "{error}");

        let mut invalid_layout = snapshot;
        let world = invalid_layout
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes
            .iter_mut()
            .find(|aggregate| aggregate.name == "World")
            .unwrap();
        world.properties[0].offset = world.size - 4;
        let error = resolve_catalog(&invalid_layout, &manifest)
            .unwrap_err()
            .to_string();
        assert!(error.contains("beyond exact owner size"), "{error}");
    }

    #[test]
    fn actor_list_omission_withholds_native_aliases_but_keeps_sdk_alias() {
        let (mut snapshot, manifest) = fixture();
        let actor = snapshot
            .runtime_discoveries
            .iter_mut()
            .find(|record| record.id == RuntimeOffsetId::ActorsArray)
            .unwrap();
        actor.outcome = DiscoveryOutcome::Missing {
            diagnostic: "no actor population".into(),
        };
        actor.accounting = CandidateAccounting {
            examined: 1,
            viable: 0,
            accepted: 0,
        };
        actor.path = None;
        eagerize_capture(&mut snapshot);
        let catalog = resolve_catalog(&snapshot, &manifest).unwrap();
        let names = catalog
            .items
            .iter()
            .map(SelectedCatalogItem::name)
            .collect::<BTreeSet<_>>();
        assert!(names.contains("CURRENT_LEVEL"));
        assert!(!names.contains("ACTOR_CONTAINER"));
        assert!(!names.contains("ACTORS_ARRAY"));
        assert!(!names.contains("ACTOR_LIST_RECIPE"));

        snapshot.runtime_target_outcomes[0].outcome = DiscoveryOutcome::Missing {
            diagnostic: "no actor population at 0x1234ABCD".into(),
        };
        let root = std::env::temp_dir().join(format!(
            "selected_report_redaction_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let rust_path = root.join("selected.rs");
        let (provenance_path, report_path) =
            generate_artifacts(&snapshot, &manifest, &rust_path).unwrap();
        assert_eq!(load_provenance(&provenance_path).unwrap(), catalog);
        load_discovery_report(&report_path).unwrap();
        let report = std::fs::read_to_string(report_path).unwrap();
        assert!(report.contains("no actor population at <hex>"));
        assert!(!report.contains("0x1234ABCD"));
        assert!(report.contains("\"image_size\": \"0x20000000\""));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn player_controller_compatibility_alias_is_explicit_deprecated_and_array_valued() {
        let (mut snapshot, mut manifest) = fixture();
        let typed_property =
            |name: &str, cpp_type: &str, offset, boundary, target: &str| SdkProperty {
                name: name.into(),
                property_class: "FixtureProperty".into(),
                cpp_type: cpp_type.into(),
                offset,
                element_size: 8,
                array_dim: 1,
                size: if boundary == BoundaryKind::Array {
                    16
                } else {
                    8
                },
                flags: 0,
                bool_mask: None,
                normalized_type: NormalizedType {
                    boundary,
                    target: Some(AggregateIdentity {
                        package: "Engine".into(),
                        owner_kind: AggregateKind::Class,
                        owner: target.into(),
                    }),
                },
            };
        let engine = snapshot.packages.get_mut("Engine").unwrap();
        engine
            .classes
            .iter_mut()
            .find(|aggregate| aggregate.name == "World")
            .unwrap()
            .properties
            .push(typed_property(
                "OwningGameInstance",
                "UGameInstance*",
                0x90,
                BoundaryKind::UObjectReference,
                "GameInstance",
            ));
        engine.classes.extend([
            SdkAggregate {
                kind: AggregateKind::Class,
                metaclass: "Class".into(),
                package: "Engine".into(),
                name: "GameInstance".into(),
                cpp_name: "UGameInstance".into(),
                super_cpp_name: None,
                super_size: 0,
                size: 0x100,
                alignment: 8,
                properties: vec![typed_property(
                    "LocalPlayers",
                    "TArray<ULocalPlayer*>",
                    0xA0,
                    BoundaryKind::Array,
                    "LocalPlayer",
                )],
                functions: vec![],
            },
            SdkAggregate {
                kind: AggregateKind::Class,
                metaclass: "Class".into(),
                package: "Engine".into(),
                name: "LocalPlayer".into(),
                cpp_name: "ULocalPlayer".into(),
                super_cpp_name: None,
                super_size: 0,
                size: 0x100,
                alignment: 8,
                properties: vec![typed_property(
                    "PlayerController",
                    "APlayerController*",
                    0xB0,
                    BoundaryKind::UObjectReference,
                    "PlayerController",
                )],
                functions: vec![],
            },
            SdkAggregate {
                kind: AggregateKind::Class,
                metaclass: "Class".into(),
                package: "Engine".into(),
                name: "PlayerController".into(),
                cpp_name: "APlayerController".into(),
                super_cpp_name: None,
                super_size: 0,
                size: 0x100,
                alignment: 8,
                properties: vec![],
                functions: vec![],
            },
        ]);
        let record = |id| {
            snapshot
                .runtime_discoveries
                .iter()
                .find(|record| record.id == id)
                .unwrap()
        };
        let request = RuntimeDiscoveryRequest::compile(
            [RuntimeDiscoveryTargetId::PlayerController]
                .into_iter()
                .collect(),
            RuntimeCompatibilityOptions::default(),
        )
        .unwrap();
        snapshot.runtime_request = request.clone();
        snapshot.runtime_target_outcomes = vec![RuntimeTargetOutcomeRecord {
            target: RuntimeDiscoveryTargetId::PlayerController,
            outcome: DiscoveryOutcome::Unique {
                value: RuntimeTargetRecipe::PlayerController {
                    game_instance: record(RuntimeOffsetId::GameInstance).path.clone().unwrap(),
                    local_players: record(RuntimeOffsetId::LocalPlayers).path.clone().unwrap(),
                    player_controller: record(RuntimeOffsetId::PlayerController)
                        .path
                        .clone()
                        .unwrap(),
                },
            },
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
            runtime_refresh_id: None,
            accounting: CandidateAccounting {
                examined: 3,
                viable: 1,
                accepted: 1,
            },
            anchors: vec![SemanticAnchor::RuntimeOwnershipChain {
                description: "complete ownership chain".into(),
            }],
            validations: vec![ValidationEvidence {
                predicate: crate::sdk_snapshot::ValidationPredicate::ExactClassMembership,
                sample_count: 1,
                passed_count: 1,
                detail: "complete ownership chain".into(),
            }],
            dependencies: vec![],
            blocked_by: vec![],
        }];
        manifest.runtime_targets = request.selected_targets.clone();
        complete_layout(&mut manifest);
        snapshot.populate_test_declaration_relationships();
        eagerize_capture(&mut snapshot);
        let without_compat = resolve_catalog(&snapshot, &manifest).unwrap();
        assert!(
            without_compat
                .items
                .iter()
                .any(|item| item.name() == "LOCAL_PLAYERS")
        );
        assert!(
            !without_compat
                .items
                .iter()
                .any(|item| item.name() == "LOCAL_PLAYER")
        );

        manifest.compatibility.local_player_alias = true;
        complete_layout(&mut manifest);
        let with_compat = resolve_catalog(&snapshot, &manifest).unwrap();
        let aliases = with_compat
            .items
            .iter()
            .filter_map(|item| match item {
                SelectedCatalogItem::Alias {
                    name,
                    value,
                    authority,
                    ..
                } if matches!(name.as_str(), "LOCAL_PLAYER" | "LOCAL_PLAYERS") => {
                    Some((name.as_str(), (*value, authority)))
                }
                _ => None,
            })
            .collect::<BTreeMap<_, _>>();
        assert_eq!(aliases["LOCAL_PLAYER"].0, aliases["LOCAL_PLAYERS"].0);
        assert!(matches!(
            aliases["LOCAL_PLAYER"].1,
            SelectedAliasAuthority::PropertyOffsetAlias {
                deprecated: true,
                ..
            }
        ));
    }

    #[test]
    fn local_pawn_canonical_alias_reuses_explicit_acknowledged_pawn_property_authority() {
        let (mut snapshot, mut manifest) = fixture();
        let pawn_identity = AggregateIdentity {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: "Pawn".into(),
        };
        let engine = snapshot.packages.get_mut("Engine").unwrap();
        engine.classes.extend([
            SdkAggregate {
                kind: AggregateKind::Class,
                metaclass: "Class".into(),
                package: "Engine".into(),
                name: "PlayerController".into(),
                cpp_name: "APlayerController".into(),
                super_cpp_name: None,
                super_size: 0,
                size: 0x600,
                alignment: 8,
                properties: vec![SdkProperty {
                    name: "_f354dd8dab".into(),
                    property_class: "EncryptedObjectProperty".into(),
                    cpp_type: "TEncryptedObjectPtr<APawn>".into(),
                    offset: 0x4C8,
                    element_size: 16,
                    array_dim: 1,
                    size: 16,
                    flags: 0,
                    bool_mask: None,
                    normalized_type: NormalizedType {
                        boundary: BoundaryKind::UObjectReference,
                        target: Some(pawn_identity.clone()),
                    },
                }],
                functions: Vec::new(),
            },
            SdkAggregate {
                kind: AggregateKind::Class,
                metaclass: "Class".into(),
                package: "Engine".into(),
                name: "Pawn".into(),
                cpp_name: "APawn".into(),
                super_cpp_name: None,
                super_size: 0,
                size: 0x100,
                alignment: 8,
                properties: Vec::new(),
                functions: Vec::new(),
            },
        ]);
        manifest
            .reflection
            .push(crate::offset_generator::ReflectionSelection {
                name: "ACKNOWLEDGED_PAWN".into(),
                bool_mask: None,
                selector: crate::offset_generator::ReflectionSelector::ExactPath {
                    path: vec![SdkSelector {
                        package: "Engine".into(),
                        owner_kind: AggregateKind::Class,
                        owner: "PlayerController".into(),
                        property: "_f354dd8dab".into(),
                    }],
                },
            });
        let request = RuntimeDiscoveryRequest::compile(
            [RuntimeDiscoveryTargetId::LocalPawn].into_iter().collect(),
            RuntimeCompatibilityOptions::default(),
        )
        .unwrap();
        snapshot.runtime_request = request.clone();
        snapshot.runtime_target_outcomes = vec![RuntimeTargetOutcomeRecord {
            target: RuntimeDiscoveryTargetId::LocalPawn,
            outcome: DiscoveryOutcome::Unsupported {
                diagnostic: "Local Pawn live terminal recipe was unavailable".into(),
            },
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
            runtime_refresh_id: None,
            accounting: CandidateAccounting {
                examined: 0,
                viable: 0,
                accepted: 0,
            },
            anchors: Vec::new(),
            validations: Vec::new(),
            dependencies: vec![RuntimeDiscoveryTargetId::PlayerController],
            blocked_by: Vec::new(),
        }];
        manifest.runtime_targets = request.selected_targets;
        complete_layout(&mut manifest);

        snapshot.populate_test_declaration_relationships();
        eagerize_capture(&mut snapshot);
        let catalog = resolve_catalog(&snapshot, &manifest).unwrap();
        let aliases = catalog
            .items
            .iter()
            .filter_map(|item| match item {
                SelectedCatalogItem::Alias {
                    name,
                    value,
                    authority,
                    ..
                } if matches!(name.as_str(), "ACKNOWLEDGED_PAWN" | "LOCAL_PAWN") => {
                    Some((name.as_str(), (*value, authority)))
                }
                _ => None,
            })
            .collect::<BTreeMap<_, _>>();
        assert_eq!(aliases["LOCAL_PAWN"].0, HexU64(0x4C8));
        assert_eq!(aliases["LOCAL_PAWN"], aliases["ACKNOWLEDGED_PAWN"]);
    }

    #[test]
    fn root_component_recipe_closes_actor_prerequisite_and_authorizes_runtime_aliases() {
        let (mut snapshot, mut manifest) = fixture();
        let actor_path = snapshot
            .runtime_discoveries
            .iter()
            .find(|record| record.id == RuntimeOffsetId::ActorsArray)
            .and_then(|record| record.path.clone())
            .unwrap();
        let root_value = RuntimeDiscoveryValue::MemberOffset { offset: 0x50 };
        let root_path = RuntimePathRecipe {
            edges: vec![crate::sdk_snapshot::RuntimePathEdge {
                source: RuntimePathRole::Actor,
                destination: RuntimePathRole::RootComponent,
                location: RuntimePathLocation::MemberOffset(0x50),
                pointer_recipe: RuntimePointerRecipe::Raw,
                transition: RuntimeTransitionKind::UObject,
            }],
            array: None,
        };
        let root_property = SdkProperty {
            name: "RootComponent".into(),
            property_class: "ObjectProperty".into(),
            cpp_type: "USceneComponent*".into(),
            offset: 0x50,
            element_size: 8,
            array_dim: 1,
            size: 8,
            flags: 0,
            bool_mask: None,
            normalized_type: NormalizedType {
                boundary: BoundaryKind::UObjectReference,
                target: Some(AggregateIdentity {
                    package: "Engine".into(),
                    owner_kind: AggregateKind::Class,
                    owner: "SceneComponent".into(),
                }),
            },
        };
        let engine = snapshot.packages.get_mut("Engine").unwrap();
        engine.classes.extend([
            SdkAggregate {
                kind: AggregateKind::Class,
                metaclass: "Class".into(),
                package: "Engine".into(),
                name: "Actor".into(),
                cpp_name: "AActor".into(),
                super_cpp_name: None,
                super_size: 0,
                size: 0x100,
                alignment: 8,
                properties: vec![root_property],
                functions: vec![],
            },
            SdkAggregate {
                kind: AggregateKind::Class,
                metaclass: "Class".into(),
                package: "Engine".into(),
                name: "SceneComponent".into(),
                cpp_name: "USceneComponent".into(),
                super_cpp_name: None,
                super_size: 0,
                size: 0x100,
                alignment: 8,
                properties: vec![],
                functions: vec![],
            },
        ]);
        snapshot
            .runtime_discoveries
            .retain(|record| record.id != RuntimeOffsetId::RootComponent);
        snapshot
            .runtime_discoveries
            .push(crate::sdk_snapshot::RuntimeDiscoveryRecord {
                id: RuntimeOffsetId::RootComponent,
                outcome: DiscoveryOutcome::Unique { value: root_value },
                build: snapshot.provenance.build.clone(),
                capture_id: snapshot.provenance.capture_id.clone(),
                runtime_refresh_id: None,
                accounting: CandidateAccounting {
                    examined: 2,
                    viable: 1,
                    accepted: 1,
                },
                anchors: vec![SemanticAnchor::RuntimeValueInvariant {
                    description: "two exact retained Actor roots".into(),
                }],
                validations: vec![ValidationEvidence {
                    predicate: crate::sdk_snapshot::ValidationPredicate::ExactClassMembership,
                    sample_count: 2,
                    passed_count: 2,
                    detail: "both roots are exact retained SceneComponents".into(),
                }],
                dependencies: vec![crate::sdk_snapshot::DiscoveryDependency {
                    discovery: crate::sdk_snapshot::DiscoveryReference::Runtime(
                        RuntimeOffsetId::ActorsArray,
                    ),
                    build: snapshot.provenance.build.clone(),
                    capture_id: snapshot.provenance.capture_id.clone(),
                }],
                path: Some(root_path.clone()),
            });
        let request = RuntimeDiscoveryRequest::compile(
            [RuntimeDiscoveryTargetId::RootComponent]
                .into_iter()
                .collect(),
            RuntimeCompatibilityOptions::default(),
        )
        .unwrap();
        snapshot.runtime_request = request.clone();
        snapshot.runtime_target_outcomes = vec![RuntimeTargetOutcomeRecord {
            target: RuntimeDiscoveryTargetId::RootComponent,
            outcome: DiscoveryOutcome::Unique {
                value: RuntimeTargetRecipe::RootComponent {
                    actor_list: actor_path,
                    path: root_path,
                },
            },
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
            runtime_refresh_id: None,
            accounting: CandidateAccounting {
                examined: 3,
                viable: 1,
                accepted: 1,
            },
            anchors: vec![SemanticAnchor::RuntimeValueInvariant {
                description: "complete Root Component target".into(),
            }],
            validations: vec![ValidationEvidence {
                predicate: crate::sdk_snapshot::ValidationPredicate::ExactClassMembership,
                sample_count: 2,
                passed_count: 2,
                detail: "complete Root Component target".into(),
            }],
            dependencies: vec![RuntimeDiscoveryTargetId::ActorList],
            blocked_by: vec![],
        }];
        manifest.runtime_targets = request.selected_targets;
        complete_layout(&mut manifest);

        snapshot.populate_test_declaration_relationships();
        eagerize_capture(&mut snapshot);
        let catalog = resolve_catalog(&snapshot, &manifest).unwrap();
        let actor_alias = catalog
            .items
            .iter()
            .find(|item| item.name() == "ACTOR_CONTAINER")
            .unwrap();
        assert!(matches!(
            actor_alias,
            SelectedCatalogItem::Alias {
                authority: SelectedAliasAuthority::RuntimeOffsetAlias {
                    target: RuntimeDiscoveryTargetId::ActorList,
                    ..
                },
                ..
            }
        ));
        let root_recipe = catalog
            .items
            .iter()
            .find_map(|item| match item {
                SelectedCatalogItem::Recipe {
                    target: RuntimeDiscoveryTargetId::RootComponent,
                    recipe,
                    ..
                } => Some(recipe),
                _ => None,
            })
            .unwrap();
        assert_eq!(recipe_paths(root_recipe).len(), 1);
        assert!(matches!(
            root_recipe,
            PublishedTargetRecipe::RootComponent { .. }
        ));
        let actor_recipes = catalog
            .items
            .iter()
            .filter(|item| {
                matches!(
                    item,
                    SelectedCatalogItem::Recipe {
                        target: RuntimeDiscoveryTargetId::ActorList,
                        recipe: PublishedTargetRecipe::ActorList { .. },
                        ..
                    }
                )
            })
            .count();
        assert_eq!(actor_recipes, 1);
        assert!(
            catalog
                .items
                .iter()
                .any(|item| item.name() == "ROOT_COMPONENT")
        );
    }

    #[test]
    fn component_transform_recipe_publishes_world_transform_and_composed_position_aliases() {
        let (snapshot, mut manifest) = fixture();
        manifest
            .runtime_targets
            .insert(RuntimeDiscoveryTargetId::ComponentTransform);
        complete_layout(&mut manifest);

        let catalog = resolve_catalog(&snapshot, &manifest).unwrap();
        let aliases = catalog
            .items
            .iter()
            .filter_map(|item| match item {
                SelectedCatalogItem::Alias {
                    name,
                    value,
                    authority,
                    ..
                } if matches!(
                    name.as_str(),
                    "COMPONENT_TO_WORLD" | "ACTOR_ROOT_COMPONENT_POSITION"
                ) =>
                {
                    Some((name.as_str(), (*value, authority)))
                }
                _ => None,
            })
            .collect::<BTreeMap<_, _>>();
        assert_eq!(aliases["COMPONENT_TO_WORLD"].0, HexU64(0xC0));
        assert_eq!(aliases["ACTOR_ROOT_COMPONENT_POSITION"].0, HexU64(0xD0));
        assert!(matches!(
            aliases["COMPONENT_TO_WORLD"].1,
            SelectedAliasAuthority::RuntimeOffsetAlias {
                target: RuntimeDiscoveryTargetId::ComponentTransform,
                discovery: RuntimeOffsetId::ComponentToWorld,
                edge_index: 0,
            }
        ));
        assert!(matches!(
            aliases["ACTOR_ROOT_COMPONENT_POSITION"].1,
            SelectedAliasAuthority::RuntimeOffsetCompositionAlias {
                target: RuntimeDiscoveryTargetId::ComponentTransform,
                discovery: RuntimeOffsetId::RootComponentTranslation,
                edge_indices,
            } if edge_indices == &[0, 1]
        ));

        let recipe = catalog
            .items
            .iter()
            .find_map(|item| match item {
                SelectedCatalogItem::Recipe {
                    target: RuntimeDiscoveryTargetId::ComponentTransform,
                    recipe,
                    ..
                } => Some(recipe),
                _ => None,
            })
            .expect("Component Transform recipe");
        assert_eq!(recipe_paths(recipe).len(), 2);

        let rust = String::from_utf8(render_rust(&catalog).unwrap()).unwrap();
        assert!(rust.contains("pub const COMPONENT_TO_WORLD: NativeOffset = NativeOffset(0xC0);"));
        assert!(rust.contains(
            "pub const ACTOR_ROOT_COMPONENT_POSITION: NativeOffset = NativeOffset(0xD0);"
        ));
        assert!(rust.contains("pub const COMPONENT_TRANSFORM_RECIPE: TargetRecipe"));

        let mut tampered = catalog;
        let SelectedCatalogItem::Alias { value, .. } = tampered
            .items
            .iter_mut()
            .find(|item| item.name() == "ACTOR_ROOT_COMPONENT_POSITION")
            .unwrap()
        else {
            unreachable!()
        };
        *value = HexU64(0xD1);
        assert!(
            validate_catalog(&tampered)
                .unwrap_err()
                .to_string()
                .contains("composition")
        );
    }

    #[test]
    fn legacy_selected_document_schemas_require_explicit_regeneration() {
        let root = std::env::temp_dir().join(format!(
            "selected_legacy_schema_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let provenance = root.join("provenance.json");
        let report = root.join("report.json");
        std::fs::write(&provenance, br#"{"schema_version":4}"#).unwrap();
        std::fs::write(&report, br#"{"schema_version":1}"#).unwrap();
        let provenance_error = load_provenance(&provenance).unwrap_err().to_string();
        let report_error = load_discovery_report(&report).unwrap_err().to_string();
        assert!(provenance_error.contains("schema 4"));
        assert!(provenance_error.contains("regenerate"));
        assert!(report_error.contains("schema 1"));
        assert!(report_error.contains("regenerate"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn selected_pair_rolls_back_rust_when_provenance_promotion_fails() {
        let (snapshot, manifest) = fixture();
        let root = std::env::temp_dir().join(format!(
            "selected_pair_rollback_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let rust_path = root.join("selected.rs");
        let provenance_path = provenance_path_for(&rust_path);
        std::fs::write(&rust_path, b"old selected rust\n").unwrap();
        std::fs::create_dir_all(&provenance_path).unwrap();

        assert!(generate_artifacts(&snapshot, &manifest, &rust_path).is_err());
        assert_eq!(std::fs::read(&rust_path).unwrap(), b"old selected rust\n");
        assert!(provenance_path.is_dir());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn selected_bundle_is_rustfmt_clean_and_uses_pretty_json() {
        let (snapshot, manifest) = fixture();
        let root = std::env::temp_dir().join(format!(
            "selected_bundle_format_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let rust_path = root.join("selected-offsets.rs");
        let expected_catalog = resolve_catalog(&snapshot, &manifest).unwrap();

        let (provenance_path, report_path) =
            generate_artifacts(&snapshot, &manifest, &rust_path).unwrap();
        let rust = std::fs::read(&rust_path).unwrap();
        assert_eq!(
            crate::generated_format::format_rust(&rust).unwrap(),
            rust,
            "published selected-offset Rust must already be rustfmt-clean"
        );

        let provenance = std::fs::read(&provenance_path).unwrap();
        assert_eq!(
            provenance,
            serde_json::to_vec_pretty(&expected_catalog).unwrap()
        );
        assert!(
            String::from_utf8_lossy(&provenance).contains("\n  \"schema_version\""),
            "selected provenance must use pretty JSON indentation"
        );

        let report = load_discovery_report(&report_path).unwrap();
        let report_bytes = std::fs::read(&report_path).unwrap();
        assert_eq!(report_bytes, serde_json::to_vec_pretty(&report).unwrap());
        assert!(
            String::from_utf8_lossy(&report_bytes).contains("\n  \"schema_version\""),
            "selected discovery report must use pretty JSON indentation"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn selected_bundle_preserves_every_prior_artifact_when_rust_promotion_fails() {
        let (snapshot, manifest) = fixture();
        let root = std::env::temp_dir().join(format!(
            "selected_rust_rollback_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let rust_path = root.join("selected.rs");
        let provenance_path = provenance_path_for(&rust_path);
        let report_path = report_path_for(&rust_path);
        let runtime_sdk_path = runtime_sdk_path_for(&rust_path);
        std::fs::create_dir_all(&rust_path).unwrap();
        std::fs::write(&provenance_path, b"old selected provenance\n").unwrap();
        std::fs::write(&report_path, b"old selected report\n").unwrap();
        std::fs::write(&runtime_sdk_path, b"old runtime SDK\n").unwrap();

        assert!(generate_artifacts(&snapshot, &manifest, &rust_path).is_err());
        assert!(rust_path.is_dir());
        assert_eq!(
            std::fs::read(&provenance_path).unwrap(),
            b"old selected provenance\n"
        );
        assert_eq!(
            std::fs::read(&report_path).unwrap(),
            b"old selected report\n"
        );
        assert_eq!(
            std::fs::read(&runtime_sdk_path).unwrap(),
            b"old runtime SDK\n"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn selected_bundle_rolls_back_rust_and_provenance_when_report_promotion_fails() {
        let (snapshot, manifest) = fixture();
        let root = std::env::temp_dir().join(format!(
            "selected_report_rollback_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let rust_path = root.join("selected.rs");
        let provenance_path = provenance_path_for(&rust_path);
        let report_path = report_path_for(&rust_path);
        std::fs::write(&rust_path, b"old selected rust\n").unwrap();
        std::fs::write(&provenance_path, b"old selected provenance\n").unwrap();
        std::fs::create_dir_all(&report_path).unwrap();

        assert!(generate_artifacts(&snapshot, &manifest, &rust_path).is_err());
        assert_eq!(std::fs::read(&rust_path).unwrap(), b"old selected rust\n");
        assert_eq!(
            std::fs::read(&provenance_path).unwrap(),
            b"old selected provenance\n"
        );
        assert!(report_path.is_dir());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn selected_bundle_rolls_back_prior_artifacts_when_runtime_sdk_promotion_fails() {
        let (snapshot, manifest) = fixture();
        let root = std::env::temp_dir().join(format!(
            "selected_runtime_sdk_rollback_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let rust_path = root.join("selected.rs");
        let provenance_path = provenance_path_for(&rust_path);
        let report_path = report_path_for(&rust_path);
        let runtime_sdk_path = runtime_sdk_path_for(&rust_path);
        std::fs::write(&rust_path, b"old selected rust\n").unwrap();
        std::fs::write(&provenance_path, b"old selected provenance\n").unwrap();
        std::fs::write(&report_path, b"old selected report\n").unwrap();
        std::fs::create_dir_all(&runtime_sdk_path).unwrap();

        assert!(generate_artifacts(&snapshot, &manifest, &rust_path).is_err());
        assert_eq!(std::fs::read(&rust_path).unwrap(), b"old selected rust\n");
        assert_eq!(
            std::fs::read(&provenance_path).unwrap(),
            b"old selected provenance\n"
        );
        assert_eq!(
            std::fs::read(&report_path).unwrap(),
            b"old selected report\n"
        );
        assert!(runtime_sdk_path.is_dir());
        let _ = std::fs::remove_dir_all(root);
    }
}
