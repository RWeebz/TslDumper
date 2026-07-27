//! Transactional publication for the caller-selected Offset Catalog.
//!
//! This artifact is intentionally separate from the fixed five-symbol Core
//! Offset Catalog. Property aliases retain exact SDK authority; native runtime
//! aliases exist only when their complete selected target recipe was accepted.

use crate::offset_generator::{
    GeneratedDecoderFunction, ReflectionSelector, SelectionManifest, classify_manifest,
    resolve_fname_decoders, validate_generated_decoder_function, validate_manifest_for_generation,
};
use crate::runtime_publication::{HexU32, HexU64, PublishedBuildIdentity};
use crate::runtime_selection::{
    RuntimeDiscoveryRequest, RuntimeDiscoveryTargetId, RuntimeTargetBlocker,
};
use crate::sdk_snapshot::{
    AggregateIdentity, BoundaryKind, BuildIdentity, CaptureId, DiscoveryStatus,
    ReviewedBuildPinnedAuthority, RuntimeArrayOwner, RuntimeDiscoveryValue, RuntimeOffsetId,
    RuntimePathLocation, RuntimePathRecipe, RuntimePathRole, RuntimePointerRecipe,
    RuntimeTargetRecipe, RuntimeTransitionKind, SdkAuthorityModel, SdkProvenance, SdkSelector,
    SdkSnapshot, SemanticAnchor, ValidationEvidence,
};
use crate::selected_layout::SelectedOffsetLayout;
use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub const SELECTED_PROVENANCE_SCHEMA_VERSION: u32 = 8;
pub const SELECTED_DISCOVERY_REPORT_SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectedOffsetCatalog {
    pub schema_version: u32,
    pub authority_model: SdkAuthorityModel,
    pub build: PublishedBuildIdentity,
    pub capture_id: CaptureId,
    pub request: RuntimeDiscoveryRequest,
    pub availability: Vec<SelectedTargetAvailability>,
    pub layout: SelectedOffsetLayout,
    pub items: Vec<SelectedCatalogItem>,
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
        authority: SelectedAliasAuthority,
    },
    Recipe {
        name: String,
        target: RuntimeDiscoveryTargetId,
        recipe: PublishedTargetRecipe,
    },
    Decoder {
        function: GeneratedDecoderFunction,
    },
}

impl SelectedCatalogItem {
    fn name(&self) -> &str {
        match self {
            Self::Alias { name, .. } | Self::Recipe { name, .. } => name,
            Self::Decoder { function } => &function.name,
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
    RuntimeOffsetAlias {
        target: RuntimeDiscoveryTargetId,
        discovery: RuntimeOffsetId,
        edge_index: u32,
    },
    ReviewedBuildPinned {
        binding: ReviewedBuildPinnedAuthority,
        capture_id: CaptureId,
        path: Vec<SdkSelector>,
        component_offsets: Vec<HexU32>,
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
    MemberOffset(HexU32),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublishedPathEdge {
    pub source: RuntimePathRole,
    pub destination: RuntimePathRole,
    pub location: PublishedPathLocation,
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
    pub data_recipe: RuntimePointerRecipe,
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
        game_instance: PublishedPathRecipe,
        local_players: PublishedPathRecipe,
        player_controller: PublishedPathRecipe,
        alternatives: Vec<PublishedPathAlternative>,
    },
    CameraManager {
        game_instance: PublishedPathRecipe,
        local_players: PublishedPathRecipe,
        player_controller: PublishedPathRecipe,
        path: PublishedPathRecipe,
    },
    RootComponent {
        actor_list: PublishedPathRecipe,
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

impl From<&RuntimeTargetRecipe> for PublishedTargetRecipe {
    fn from(recipe: &RuntimeTargetRecipe) -> Self {
        match recipe {
            RuntimeTargetRecipe::ActorList { path } => Self::ActorList { path: path.into() },
            RuntimeTargetRecipe::ActorGcList { path } => Self::ActorGcList { path: path.into() },
            RuntimeTargetRecipe::PlayerController {
                game_instance,
                local_players,
                player_controller,
            } => Self::PlayerController {
                game_instance: game_instance.into(),
                local_players: local_players.into(),
                player_controller: player_controller.into(),
            },
            RuntimeTargetRecipe::LocalPawn {
                game_instance,
                local_players,
                player_controller,
                alternatives,
            } => Self::LocalPawn {
                game_instance: game_instance.into(),
                local_players: local_players.into(),
                player_controller: player_controller.into(),
                alternatives: alternatives
                    .iter()
                    .map(|alternative| PublishedPathAlternative {
                        discovery: alternative.discovery,
                        consumption_order: alternative.consumption_order,
                        path: (&alternative.path).into(),
                    })
                    .collect(),
            },
            RuntimeTargetRecipe::CameraManager {
                game_instance,
                local_players,
                player_controller,
                path,
            } => Self::CameraManager {
                game_instance: game_instance.into(),
                local_players: local_players.into(),
                player_controller: player_controller.into(),
                path: path.into(),
            },
            RuntimeTargetRecipe::RootComponent { actor_list, path } => Self::RootComponent {
                actor_list: actor_list.into(),
                path: path.into(),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectedDiscoveryReport {
    pub schema_version: u32,
    pub build: PublishedBuildIdentity,
    pub capture_id: CaptureId,
    pub request: RuntimeDiscoveryRequest,
    pub target_outcomes: Vec<SelectedTargetReport>,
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
    let report = SelectedDiscoveryReport {
        schema_version: SELECTED_DISCOVERY_REPORT_SCHEMA_VERSION,
        build: selected_build(snapshot),
        capture_id: snapshot.provenance.capture_id.clone(),
        request: catalog.request.clone(),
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
    };
    validate_report(&report)?;
    let report_bytes =
        serde_json::to_vec_pretty(&report).context("serialize selected Discovery Report")?;
    let rust = render_rust(&catalog)?;
    let runtime_sdk = render_runtime_sdk(snapshot, &catalog)?;
    let provenance = serde_json::to_vec_pretty(&catalog)
        .context("serialize selected Offset Catalog provenance")?;
    let provenance_path = provenance_path_for(rust_path);
    let runtime_sdk_path = runtime_sdk_path_for(rust_path);
    write_bundle(&[
        (rust_path, rust.as_slice()),
        (&provenance_path, provenance.as_slice()),
        (&report_path, report_bytes.as_slice()),
        (&runtime_sdk_path, runtime_sdk.as_slice()),
    ])?;
    Ok((provenance_path, report_path))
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
    validate_manifest_for_generation(manifest)?;
    let request = manifest.runtime_request()?;
    if snapshot.runtime_request != request {
        anyhow::bail!(
            "Offset Manifest Runtime Discovery Request does not match the enriched SDK index; run or resume a matching live semantic capture"
        );
    }
    let completed_targets = snapshot
        .runtime_target_outcomes
        .iter()
        .map(|outcome| outcome.target)
        .collect::<BTreeSet<_>>();
    if !request.is_empty() && completed_targets != request.selected_targets {
        anyhow::bail!(
            "SDK index does not contain one outcome for every requested Runtime Discovery Target"
        );
    }

    let mut items = BTreeMap::<String, SelectedCatalogItem>::new();
    for function in resolve_fname_decoders(snapshot)? {
        insert_item(&mut items, SelectedCatalogItem::Decoder { function })?;
    }
    let resolutions = classify_manifest(snapshot, manifest);
    for (selection, resolution) in manifest.reflection.iter().zip(resolutions) {
        if !resolution.can_generate() {
            anyhow::bail!(
                "selected Property Offset Alias {} is {}: {}",
                selection.name,
                resolution.status,
                resolution.reason.as_deref().unwrap_or("unresolved")
            );
        }
        let ReflectionSelector::ExactPath { path } = &selection.selector else {
            anyhow::bail!(
                "selected Property Offset Alias {} requires a currently supported exact SDK path",
                selection.name
            );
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
                authority: SelectedAliasAuthority::PropertyOffsetAlias {
                    source: SelectedPropertyAliasSource::GObjectsReflection,
                    path: path.clone(),
                    component_offsets: resolution
                        .component_offsets
                        .into_iter()
                        .map(HexU32)
                        .collect(),
                    deprecated: false,
                },
            },
        )?;
    }

    add_canonical_property_aliases(snapshot, &request, &mut items)?;
    add_runtime_aliases(snapshot, &request, &mut items)?;
    for outcome in &snapshot.runtime_target_outcomes {
        if let Some(recipe) = outcome.outcome.value() {
            insert_item(
                &mut items,
                SelectedCatalogItem::Recipe {
                    name: recipe_name(outcome.target).into(),
                    target: outcome.target,
                    recipe: recipe.into(),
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
    let items = manifest.layout.order_items(
        &planned,
        items.into_values().collect(),
        SelectedCatalogItem::name,
    )?;
    let catalog = SelectedOffsetCatalog {
        schema_version: SELECTED_PROVENANCE_SCHEMA_VERSION,
        authority_model: snapshot.authority_model.clone(),
        build: selected_build(snapshot),
        capture_id: snapshot.provenance.capture_id.clone(),
        request,
        availability,
        layout: manifest.layout.clone(),
        items,
    };
    validate_catalog(&catalog)?;
    Ok(catalog)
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
    for (selection, resolution) in manifest.reflection.iter().zip(&resolutions) {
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
        let ReflectionSelector::ExactPath { path } = &selection.selector else {
            unreachable!("semantic aliases were aggregated as pinned capability blockers")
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
                authority: SelectedAliasAuthority::ReviewedBuildPinned {
                    binding: binding.clone(),
                    capture_id: snapshot.provenance.capture_id.clone(),
                    path: path.clone(),
                    component_offsets: resolution
                        .component_offsets
                        .into_iter()
                        .map(HexU32)
                        .collect(),
                },
            },
        )?;
    }
    let planned = items.keys().cloned().collect::<BTreeSet<_>>();
    let layout = manifest.layout.project(&planned);
    let items = layout.order_items(
        &planned,
        items.into_values().collect(),
        SelectedCatalogItem::name,
    )?;
    let catalog = SelectedOffsetCatalog {
        schema_version: SELECTED_PROVENANCE_SCHEMA_VERSION,
        authority_model: snapshot.authority_model.clone(),
        build: selected_build(snapshot),
        capture_id: snapshot.provenance.capture_id.clone(),
        request: RuntimeDiscoveryRequest::empty(),
        availability: Vec::new(),
        layout,
        items,
    };
    validate_catalog(&catalog)?;
    Ok(catalog)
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
            "{label} schema {version} is incompatible (expected {expected}); regenerate it from a matching schema-14 SDK index and reviewed schema-7 manifest"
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
    report.request.validate()?;
    let mut targets = BTreeSet::new();
    for outcome in &report.target_outcomes {
        if !targets.insert(outcome.target)
            || !report.request.requests(outcome.target)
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
    if targets != report.request.selected_targets {
        anyhow::bail!(
            "selected Discovery Report outcomes do not exactly match the original request"
        );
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
        authority: authority @ SelectedAliasAuthority::PropertyOffsetAlias { .. },
        ..
    }) = items.get(selected_name)
    else {
        return Ok(());
    };
    let value = *value;
    let authority = authority.clone();
    insert_item(
        items,
        SelectedCatalogItem::Alias {
            name: canonical_name.into(),
            value,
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
                RuntimePathLocation::ModuleRva(_) => None,
            })
    })
}

fn add_runtime_aliases(
    snapshot: &SdkSnapshot,
    request: &RuntimeDiscoveryRequest,
    items: &mut BTreeMap<String, SelectedCatalogItem>,
) -> anyhow::Result<()> {
    if request.includes(RuntimeDiscoveryTargetId::ActorList) {
        add_actor_list_aliases(snapshot, items)?;
    }
    if request.includes(RuntimeDiscoveryTargetId::ActorGcList) {
        add_actor_gc_alias(snapshot, items)?;
    }
    Ok(())
}

fn add_actor_list_aliases(
    snapshot: &SdkSnapshot,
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
    let Some(authority_target) = runtime_alias_authority(snapshot, record) else {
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

fn add_actor_gc_alias(
    snapshot: &SdkSnapshot,
    items: &mut BTreeMap<String, SelectedCatalogItem>,
) -> anyhow::Result<()> {
    let Some(record) = accepted_runtime_record(snapshot, RuntimeOffsetId::ActorsForGc) else {
        return Ok(());
    };
    let RuntimeDiscoveryValue::ArrayField { field_offset, .. } =
        record.outcome.value().expect("accepted record has a value")
    else {
        return Ok(());
    };
    let Some(authority_target) = runtime_alias_authority(snapshot, record) else {
        return Ok(());
    };
    let path = record
        .path
        .as_ref()
        .context("accepted Actor GC List runtime record is missing its path")?;
    let edge_index =
        runtime_edge_index(path, RuntimePathRole::Level, RuntimePathRole::ActorGcArray)
            .context("accepted Actor GC List recipe has no Level-to-ActorGcArray edge")?;
    insert_item(
        items,
        SelectedCatalogItem::Alias {
            name: "ACTORS_FOR_GC".into(),
            value: HexU64(u64::from(*field_offset)),
            authority: SelectedAliasAuthority::RuntimeOffsetAlias {
                target: authority_target,
                discovery: RuntimeOffsetId::ActorsForGc,
                edge_index,
            },
        },
    )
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
    record: &crate::sdk_snapshot::RuntimeDiscoveryRecord,
) -> Option<RuntimeDiscoveryTargetId> {
    snapshot.runtime_target_outcomes.iter().find_map(|outcome| {
        outcome.outcome.value().and_then(|recipe| {
            recipe
                .discovery_paths()
                .iter()
                .any(|(id, path)| *id == record.id && record.path.as_ref() == Some(*path))
                .then_some(outcome.target)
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
        SdkAuthorityModel::CurrentInvocationSemantic => None,
        SdkAuthorityModel::ReviewedBuildPinned { binding } => {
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
            {
                anyhow::bail!(
                    "reviewed_build_pinned selected catalog contains a Runtime Discovery Request or target availability"
                );
            }
            Some(binding)
        }
    };
    let planned = catalog
        .layout
        .groups
        .iter()
        .flat_map(|group| group.items.iter().cloned())
        .collect::<BTreeSet<_>>();
    catalog.layout.validate_plan(&planned)?;
    let ordered =
        catalog
            .layout
            .order_items(&planned, catalog.items.clone(), SelectedCatalogItem::name)?;
    if ordered != catalog.items {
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
    for item in &catalog.items {
        if !names.insert(item.name()) {
            anyhow::bail!("selected catalog contains duplicate item {}", item.name());
        }
        match item {
            SelectedCatalogItem::Recipe {
                name,
                target,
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
                    || !catalog.request.requests(*target)
                    || !published_recipe_matches_target(recipe, *target)
                    || discoveries.len() != paths.len()
                    || discoveries
                        != target
                            .required_discoveries()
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
                authority: SelectedAliasAuthority::RuntimeOffsetAlias { .. },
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
            ("ACTORS_FOR_GC", RuntimeOffsetId::ActorsForGc) => {
                (RuntimePathRole::Level, RuntimePathRole::ActorGcArray)
            }
            _ => anyhow::bail!("selected catalog contains an unknown Runtime Offset Alias {name}"),
        };
        if (edge.source, edge.destination) != expected_roles || u64::from(offset.0) != value.0 {
            anyhow::bail!(
                "Runtime Offset Alias {name} value does not match its authoritative recipe edge"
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
        _ => anyhow::bail!("selected catalog contains unsupported recipe discovery {id:?}"),
    };
    if !path
        .edges
        .iter()
        .any(|edge| (edge.source, edge.destination) == expected_roles)
    {
        anyhow::bail!("selected recipe path {id:?} lacks its semantic terminal edge");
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
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum PointerRecipe { Raw, Xe }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum PathRole { Module, World, Level, GameInstance, LocalPlayers, LocalPlayer, PlayerController, AcknowledgedPawn, ControllerPawn, Pawn, PlayerCameraManager, NativeActorContainer, ActorArray, ActorGcArray, Actor, RootComponent, SceneComponent, ComponentTransform, RootComponentTranslation, ComponentVelocity, BoneArray, TrajectoryGravityZ }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum PathLocation { ModuleRva(u32), MemberOffset(u32) }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum Transition { ModuleStorage, UObject, NativeContainer, Inline, Pointer, Array }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub struct PathEdge { pub source: PathRole, pub destination: PathRole, pub location: PathLocation, pub pointer: PointerRecipe, pub transition: Transition }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum ArrayOwner { UObject, NativeContainer, Inline }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub struct ArrayGeometry { pub owner: ArrayOwner, pub field_offset: u32, pub data_member_offset: u32, pub count_member_offset: u32, pub capacity_member_offset: u32, pub data_pointer: PointerRecipe, pub element_pointer: PointerRecipe, pub element_index: Option<u32>, pub element_destination: PathRole }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub struct PathRecipe { pub edges: &'static [PathEdge], pub array: Option<ArrayGeometry> }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum RuntimeTarget { ActorList, ActorGcList, PlayerController, LocalPawn, CameraManager, RootComponent }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub enum RuntimeDiscovery { ActorsArray, ActorsForGc, GameInstance, LocalPlayers, PlayerController, AcknowledgedPawn, ControllerPawn, PlayerCameraManager, RootComponent }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub struct DiscoveryPath { pub discovery: RuntimeDiscovery, pub path: PathRecipe }\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n\
         pub struct TargetRecipe { pub target: RuntimeTarget, pub paths: &'static [DiscoveryPath], pub alternative_order: &'static [RuntimeDiscovery] }\n\n",
    );
    let groups = catalog
        .layout
        .group_available_items(catalog.items.iter().collect(), |item| item.name())?;
    for group in groups {
        if group.items.is_empty() {
            continue;
        }
        writeln!(output, "// [{}]", group.name)?;
        for item in group.items {
            match item {
                SelectedCatalogItem::Alias {
                    name,
                    value,
                    authority,
                } => {
                    writeln!(
                        output,
                        "pub const {name}: u64 = 0x{:X}; // {}",
                        value.0,
                        alias_source_comment(authority)
                    )?;
                }
                SelectedCatalogItem::Recipe {
                    name,
                    target,
                    recipe,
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
                    writeln!(
                        output,
                        "// Runtime semantic discovery: {target:?} target recipe"
                    )?;
                    writeln!(
                        output,
                        "pub const {name}: TargetRecipe = TargetRecipe {{ target: RuntimeTarget::{target:?}, paths: &[{rendered}], alternative_order: &[{order}] }};"
                    )?;
                }
                SelectedCatalogItem::Decoder { function } => {
                    writeln!(
                        output,
                        "// Bootstrap semantic discovery: {:?} {:?} decoder; input member 0x{:X}.",
                        function.provenance.id, function.input_role, function.input_offset
                    )?;
                    writeln!(output, "#[allow(non_snake_case)]")?;
                    writeln!(output, "pub fn {}(raw: u32) -> u32 {{", function.name)?;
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
    Ok(output.into_bytes())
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
    let level = snapshot.aggregate(&AggregateIdentity {
        package: "Engine".into(),
        owner_kind: crate::sdk_snapshot::AggregateKind::Class,
        owner: "Level".into(),
    });
    let actor_container = selected_alias_value(catalog, "ACTOR_CONTAINER");
    let actor_array = selected_alias_value(catalog, "ACTORS_ARRAY");
    let actors_for_gc = selected_alias_value(catalog, "ACTORS_FOR_GC");
    let actor_list_geometry = selected_recipe_array(catalog, RuntimeDiscoveryTargetId::ActorList);
    let actor_gc_geometry = selected_recipe_array(catalog, RuntimeDiscoveryTargetId::ActorGcList);

    if (actor_container.is_some() || actor_array.is_some() || actors_for_gc.is_some())
        && level.is_none()
    {
        anyhow::bail!("runtime SDK actor layout requires the reflected Engine.Level aggregate");
    }

    if let Some(offset) = actors_for_gc {
        let level = level.expect("actor layout checked above");
        let geometry = actor_gc_geometry
            .context("ACTORS_FOR_GC alias requires an accepted Actor GC List array recipe")?;
        if u64::from(geometry.field_offset.0) != offset {
            anyhow::bail!("ACTORS_FOR_GC alias and Actor GC List recipe disagree");
        }
        if offset < u64::from(level.size) {
            anyhow::bail!(
                "ACTORS_FOR_GC offset 0x{offset:X} is inside reflected Engine.Level PropertiesSize 0x{:X}",
                level.size
            );
        }
    }

    let mut output = String::from(
        "#pragma once\n\
         #include <cstdint>\n\n\
         // Generated from current-invocation semantic discovery. Do not edit.\n\
         // Native runtime fields are intentionally separate from reflected Engine_classes.h.\n\
         namespace dumper::runtime_sdk {\n\
         enum class PointerRecipe : std::uint8_t { Raw, Xe };\n\n\
         struct ULevelRuntimeLayout final {\n",
    );
    if let Some(level) = level {
        writeln!(
            output,
            "    static constexpr std::uint32_t ReflectedPropertiesSize = 0x{:X};",
            level.size
        )?;
    }
    if let Some(offset) = actor_container {
        writeln!(
            output,
            "    static constexpr std::uint32_t NativeActorContainer = 0x{offset:X};"
        )?;
    }
    if let (Some(offset), Some(array)) = (actors_for_gc, actor_gc_geometry) {
        writeln!(
            output,
            "    // Inline native-tail TArray; this is not a reflected UProperty."
        )?;
        writeln!(
            output,
            "    static constexpr std::uint32_t ActorsForGC = 0x{offset:X};"
        )?;
        render_cpp_array_geometry(&mut output, "ActorsForGC", array)?;
        writeln!(
            output,
            "    static_assert(ActorsForGC >= ReflectedPropertiesSize);"
        )?;
    }
    output.push_str("};\n\nstruct FNativeActorContainerRuntimeLayout final {\n");
    if let Some(offset) = actor_array {
        writeln!(
            output,
            "    static constexpr std::uint32_t Actors = 0x{offset:X};"
        )?;
    }
    if let Some(array) = actor_list_geometry {
        render_cpp_array_geometry(&mut output, "Actors", array)?;
    }
    output.push_str("};\n} // namespace dumper::runtime_sdk\n");
    Ok(output.into_bytes())
}

fn selected_alias_value(catalog: &SelectedOffsetCatalog, name: &str) -> Option<u64> {
    catalog.items.iter().find_map(|item| match item {
        SelectedCatalogItem::Alias {
            name: candidate,
            value,
            authority: SelectedAliasAuthority::RuntimeOffsetAlias { .. },
        } if candidate == name => Some(value.0),
        _ => None,
    })
}

fn selected_recipe_array(
    catalog: &SelectedOffsetCatalog,
    target: RuntimeDiscoveryTargetId,
) -> Option<&PublishedArrayGeometry> {
    catalog.items.iter().find_map(|item| match item {
        SelectedCatalogItem::Recipe {
            target: candidate,
            recipe,
            ..
        } if *candidate == target => published_discovery_paths(recipe)
            .into_iter()
            .find_map(|(_, path)| path.array.as_ref()),
        _ => None,
    })
}

fn render_cpp_array_geometry(
    output: &mut String,
    prefix: &str,
    array: &PublishedArrayGeometry,
) -> anyhow::Result<()> {
    writeln!(
        output,
        "    static constexpr std::uint32_t {prefix}Data = 0x{:X};",
        array.data_member_offset.0
    )?;
    writeln!(
        output,
        "    static constexpr std::uint32_t {prefix}Count = 0x{:X};",
        array.count_member_offset.0
    )?;
    writeln!(
        output,
        "    static constexpr std::uint32_t {prefix}Capacity = 0x{:X};",
        array.capacity_member_offset.0
    )?;
    writeln!(
        output,
        "    static constexpr PointerRecipe {prefix}DataPointer = PointerRecipe::{};",
        cpp_pointer_name(array.data_recipe)
    )?;
    writeln!(
        output,
        "    static constexpr PointerRecipe {prefix}ElementPointer = PointerRecipe::{};",
        cpp_pointer_name(array.element_recipe)
    )?;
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
        SelectedAliasAuthority::RuntimeOffsetAlias {
            target,
            discovery,
            edge_index,
        } => {
            format!("Runtime semantic discovery: {target:?}/{discovery:?} recipe edge {edge_index}")
        }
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
        PublishedTargetRecipe::LocalPawn {
            game_instance,
            local_players,
            player_controller,
            alternatives,
        } => [
            (RuntimeOffsetId::GameInstance, game_instance),
            (RuntimeOffsetId::LocalPlayers, local_players),
            (RuntimeOffsetId::PlayerController, player_controller),
        ]
        .into_iter()
        .chain(
            alternatives
                .iter()
                .map(|alternative| (alternative.discovery, &alternative.path)),
        )
        .collect(),
        PublishedTargetRecipe::CameraManager {
            game_instance,
            local_players,
            player_controller,
            path,
        } => vec![
            (RuntimeOffsetId::GameInstance, game_instance),
            (RuntimeOffsetId::LocalPlayers, local_players),
            (RuntimeOffsetId::PlayerController, player_controller),
            (RuntimeOffsetId::PlayerCameraManager, path),
        ],
        PublishedTargetRecipe::RootComponent { actor_list, path } => {
            vec![
                (RuntimeOffsetId::ActorsArray, actor_list),
                (RuntimeOffsetId::RootComponent, path),
            ]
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
                PublishedPathLocation::MemberOffset(value) => {
                    format!("PathLocation::MemberOffset(0x{:X})", value.0)
                }
            };
            format!(
                "PathEdge {{ source: PathRole::{:?}, destination: PathRole::{:?}, location: {location}, pointer: PointerRecipe::{}, transition: Transition::{:?} }}",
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
        "Some(ArrayGeometry {{ owner: ArrayOwner::{:?}, field_offset: 0x{:X}, data_member_offset: 0x{:X}, count_member_offset: 0x{:X}, capacity_member_offset: 0x{:X}, data_pointer: PointerRecipe::{}, element_pointer: PointerRecipe::{}, element_index: {element_index}, element_destination: PathRole::{:?} }})",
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

fn write_bundle(artifacts: &[(&Path, &[u8])]) -> anyhow::Result<()> {
    let previous = artifacts
        .iter()
        .map(|(path, _)| std::fs::read(path).ok())
        .collect::<Vec<_>>();
    for (written, (path, bytes)) in artifacts.iter().enumerate() {
        if let Err(error) = crate::sdk_snapshot::atomic_write(path, bytes) {
            let mut rollback_errors = Vec::new();
            for index in (0..written).rev() {
                let rollback = match &previous[index] {
                    Some(contents) => {
                        crate::sdk_snapshot::atomic_write(artifacts[index].0, contents)
                    }
                    None => match std::fs::remove_file(artifacts[index].0) {
                        Ok(()) => Ok(()),
                        Err(remove) if remove.kind() == std::io::ErrorKind::NotFound => Ok(()),
                        Err(remove) => Err(remove.into()),
                    },
                };
                if let Err(rollback) = rollback {
                    rollback_errors.push(format!(
                        "restore {}: {rollback:#}",
                        artifacts[index].0.display()
                    ));
                }
            }
            if rollback_errors.is_empty() {
                return Err(error).context("selected artifact bundle rolled back cleanly");
            }
            return Err(error).context(format!(
                "selected artifact bundle rollback was incomplete: {}",
                rollback_errors.join("; ")
            ));
        }
    }
    Ok(())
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
        let (bootstrap_discoveries, runtime_discoveries) =
            crate::sdk_snapshot::test_required_discoveries(
                &provenance,
                0x1000,
                0x2000,
                0x3000,
                0x4000,
            );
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
            declaration_relationships: Vec::new(),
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
        let mut manifest = SelectionManifest {
            runtime_targets: request.selected_targets.clone(),
            compatibility: request.compatibility,
            ..SelectionManifest::default()
        };
        complete_layout(&mut manifest);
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
        snapshot.runtime_discoveries.push(RuntimeDiscoveryRecord {
            id: RuntimeOffsetId::ActorsForGc,
            outcome: DiscoveryOutcome::Unique { value },
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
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
                value: RuntimeTargetRecipe::ActorGcList { path },
            },
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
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
        snapshot.verify().unwrap();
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

    fn pinned_fixture() -> (SdkSnapshot, SelectionManifest) {
        let (mut snapshot, mut manifest) = fixture();
        let binding = crate::pinned_sdk::reviewed_index_authority_binding();
        snapshot.authority_model = SdkAuthorityModel::ReviewedBuildPinned {
            binding: binding.clone(),
        };
        snapshot.provenance.build.game_version = "build-pinned-6A59CC87".into();
        snapshot.provenance.build.module.timestamp = binding.module.timestamp;
        snapshot.provenance.build.module.image_size = binding.module.image_size;
        snapshot.bootstrap_discoveries.clear();
        snapshot.runtime_discoveries.clear();
        snapshot.runtime_request = RuntimeDiscoveryRequest::empty();
        snapshot.runtime_target_outcomes.clear();
        manifest.runtime_targets.clear();
        manifest.compatibility = RuntimeCompatibilityOptions::default();
        manifest.reflection = vec![ReflectionSelection {
            name: "WORLD_LEVEL".into(),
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
        let json = serde_json::to_vec_pretty(&catalog).unwrap();
        let json_text = String::from_utf8(json.clone()).unwrap();
        assert!(json_text.contains("\"0x30\""));
        assert!(json_text.contains("\"0x20\""));
        assert!(json_text.contains("\"0x20000000\""));
        assert!(json_text.contains("\"source\": \"gobjects_reflection\""));
        assert!(json_text.contains("\"kind\": \"current_invocation_semantic\""));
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
        assert!(rust.contains("pub const ACTOR_CONTAINER: u64"));
        assert!(rust.contains("pub const ACTOR_LIST_RECIPE: TargetRecipe"));
        assert!(rust.contains("pub fn DecryptNameIndex(raw: u32) -> u32"));
        assert!(rust.contains("pub fn DecryptNameNumber(raw: u32) -> u32"));
        assert!(rust.contains("// [Name Decoders]"));
        assert!(rust.contains("// Bootstrap semantic discovery: UObjectLayout Index decoder"));
        assert!(rust.contains("// GObjects reflection: Engine::World::CurrentLevel"));
        let root = std::env::temp_dir().join(format!(
            "selected_catalog_compile_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let source = root.join("selected.rs");
        std::fs::write(&source, rust).unwrap();
        let status = std::process::Command::new("rustc")
            .arg("--crate-type")
            .arg("lib")
            .arg("--edition")
            .arg("2024")
            .arg(&source)
            .arg("-o")
            .arg(root.join("selected.rlib"))
            .status()
            .unwrap();
        assert!(status.success());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn actor_gc_list_publishes_a_native_tail_alias_and_runtime_sdk_companion() {
        let (snapshot, manifest) = actor_gc_fixture();
        let catalog = resolve_catalog(&snapshot, &manifest).unwrap();
        assert!(catalog.items.iter().any(|item| matches!(
            item,
            SelectedCatalogItem::Alias {
                name,
                value: HexU64(0x108),
                authority: SelectedAliasAuthority::RuntimeOffsetAlias {
                    target: RuntimeDiscoveryTargetId::ActorGcList,
                    discovery: RuntimeOffsetId::ActorsForGc,
                    ..
                },
            } if name == "ACTORS_FOR_GC"
        )));
        assert!(catalog.items.iter().any(|item| matches!(
            item,
            SelectedCatalogItem::Recipe {
                name,
                target: RuntimeDiscoveryTargetId::ActorGcList,
                recipe: PublishedTargetRecipe::ActorGcList { .. },
            } if name == "ACTOR_GC_LIST_RECIPE"
        )));

        let header = String::from_utf8(render_runtime_sdk(&snapshot, &catalog).unwrap()).unwrap();
        assert!(header.contains("struct ULevelRuntimeLayout"));
        assert!(header.contains("ReflectedPropertiesSize = 0x100"));
        assert!(header.contains("ActorsForGC = 0x108"));
        assert!(header.contains("not a reflected UProperty"));
        assert!(header.contains("DataPointer = PointerRecipe::Xe"));
        assert!(header.contains("ElementPointer = PointerRecipe::Xe"));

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
                .contains("inside reflected Engine.Level PropertiesSize")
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
        assert!(report.request.is_empty());
        assert!(report.target_outcomes.is_empty());
        let rust = std::fs::read_to_string(&rust_path).unwrap();
        assert!(rust.contains("pub const WORLD_LEVEL: u64 = 0x30;"));
        assert!(rust.contains("Reviewed build-pinned SDK authority"));
        assert!(!rust.contains("pub fn DecryptName"));
        std::fs::remove_dir_all(root).unwrap();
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
        snapshot.runtime_target_outcomes[0] = RuntimeTargetOutcomeRecord {
            target: RuntimeDiscoveryTargetId::ActorList,
            outcome: DiscoveryOutcome::Missing {
                diagnostic: "no actor population".into(),
            },
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
            accounting: CandidateAccounting {
                examined: 1,
                viable: 0,
                accepted: 0,
            },
            anchors: vec![],
            validations: vec![],
            dependencies: vec![],
            blocked_by: vec![],
        };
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
        snapshot.runtime_request = manifest.runtime_request().unwrap();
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
        let catalog = resolve_catalog(&snapshot, &manifest).unwrap();
        let aliases = catalog
            .items
            .iter()
            .filter_map(|item| match item {
                SelectedCatalogItem::Alias {
                    name,
                    value,
                    authority,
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
            .push(crate::sdk_snapshot::RuntimeDiscoveryRecord {
                id: RuntimeOffsetId::RootComponent,
                outcome: DiscoveryOutcome::Unique { value: root_value },
                build: snapshot.provenance.build.clone(),
                capture_id: snapshot.provenance.capture_id.clone(),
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
                    target: RuntimeDiscoveryTargetId::RootComponent,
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
        assert_eq!(recipe_paths(root_recipe).len(), 2);
        assert!(
            catalog
                .items
                .iter()
                .any(|item| item.name() == "ROOT_COMPONENT")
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
