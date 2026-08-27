//! Strict schema-12 YAML selection manifests and selected-offset generation.
//!
//! The YAML representation is canonical and intentionally has no TOML or
//! legacy-schema compatibility path.

use crate::capture_profile::{OutputProfile, ProfileRequirements};
use crate::sdk_snapshot::{
    AggregateIdentity, BootstrapDiscoveryId, BootstrapDiscoveryRecord, BoundaryKind, BuildIdentity,
    CandidateAccounting, CaptureId, DiscoveryDependency, DiscoveryOutcome, DiscoveryStatus,
    RuntimeDiscoveryRecord, RuntimeDiscoveryValue, RuntimeOffsetId, SdkSelector, SdkSnapshot,
    SemanticAnchor, ValidationEvidence, WordDecoder32,
};
use crate::selected_layout::{
    CORE_ITEMS, DECRYPT_NAME_INDEX, DECRYPT_NAME_NUMBER, SelectedOffsetLayout,
};
use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub const SELECTION_SCHEMA_VERSION: u32 = 12;
pub const OFFSETS_PROVENANCE_SCHEMA_VERSION: u32 = 4;

pub const EXTERNAL_CONSUMER_COVERAGE_VERSION: u32 = 6;

const UOBJECT_LAYOUT_PROJECTION_ITEMS: &[&str] = &[
    "OBJECT_ID",
    "OBJECT_OUTER",
    "OBJECT_CLASS",
    "OBJECT_NAME_NUMBER",
];

const RESERVED_AUTOMATIC_ALIASES: &[&str] = &[
    "XENUINE_DECRYPT",
    "GOBJECTS",
    "GOBJECTS_ARRAY_STORAGE",
    "GOBJECTS_COUNT_STORAGE",
    "GNAMES",
    "GNAMES_INNER_STORAGE",
    "GNAMES_PTR_READ",
    "CHUNK_SIZE",
    "GNAMES_CHUNK_SIZE",
    "OBJECT_ID",
    // Deferred from the first milestone.  Keep these reserved so a manifest
    // cannot smuggle FName-number evidence into a compatibility alias.
    "OBJECT_ID_2",
    "ENABLE_DECRYPT_C_INDEX_2",
    "UWORLD",
    "CURRENT_LEVEL",
    "ACTOR_CONTAINER",
    "ACTORS_ARRAY",
    "ACTORS_ARRAY_DATA",
    "ACTORS_ARRAY_COUNT",
    "ACTORS_ARRAY_CAPACITY",
    "GAME_INSTANCE",
    "LOCAL_PLAYERS",
    "LOCAL_PLAYER",
    "PLAYER_CONTROLLER",
    "LOCAL_PAWN",
    "CONTROLLER_PAWN",
    "PLAYER_CAMERA_MANAGER",
    "ROOT_COMPONENT",
    "COMPONENT_TO_WORLD",
    "ACTOR_ROOT_COMPONENT_POSITION",
    "LAST_UPDATE_VELOCITY",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectionManifest {
    pub schema_version: u32,
    pub profile: OutputProfile,
    #[serde(default)]
    pub runtime_targets: BTreeSet<crate::runtime_selection::RuntimeDiscoveryTargetId>,
    /// Exact reflected aggregate identities retained for research and runtime
    /// validation context.  These records never emit offset constants.
    #[serde(default)]
    pub aggregate_identities: Vec<ReflectedAggregateSelection>,
    pub compatibility: crate::runtime_selection::RuntimeCompatibilityOptions,
    #[serde(default)]
    pub reflection: Vec<ReflectionSelection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_consumer_coverage: Option<ExternalConsumerCoverageContract>,
    pub layout: SelectedOffsetLayout,
}

impl Default for SelectionManifest {
    fn default() -> Self {
        Self {
            schema_version: SELECTION_SCHEMA_VERSION,
            profile: OutputProfile::FirstMilestone,
            runtime_targets: BTreeSet::new(),
            compatibility: crate::runtime_selection::RuntimeCompatibilityOptions::default(),
            reflection: Vec::new(),
            aggregate_identities: Vec::new(),
            external_consumer_coverage: None,
            layout: SelectedOffsetLayout::default(),
        }
    }
}

impl SelectionManifest {
    pub fn runtime_request(
        &self,
    ) -> anyhow::Result<crate::runtime_selection::RuntimeDiscoveryRequest> {
        crate::runtime_selection::RuntimeDiscoveryRequest::compile(
            self.runtime_targets.clone(),
            self.compatibility,
        )
    }

    pub fn planned_output_symbols(&self) -> anyhow::Result<BTreeSet<String>> {
        let request = self.runtime_request()?;
        let mut output = CORE_ITEMS
            .into_iter()
            .chain([DECRYPT_NAME_INDEX, DECRYPT_NAME_NUMBER])
            .map(str::to_owned)
            .collect::<BTreeSet<_>>();
        output.extend(self.reflection.iter().map(|entry| entry.name.clone()));
        for target in &request.expanded_targets {
            output.extend(
                target
                    .canonical_aliases()
                    .iter()
                    .map(|name| (*name).to_owned()),
            );
        }
        for target in &request.expanded_targets {
            output.insert(target.recipe_symbol().into());
        }
        if request.compatibility.local_player_alias {
            output.insert("LOCAL_PLAYER".into());
        }
        if let Some(coverage) = &self.external_consumer_coverage {
            output.extend(coverage.uobject_layout_projection_items());
            output.extend(external_coverage_placeholder_items(coverage));
        }
        Ok(output)
    }

    pub fn required_output_symbols(&self) -> anyhow::Result<BTreeSet<String>> {
        let request = self.runtime_request()?;
        let mut required = CORE_ITEMS
            .into_iter()
            .chain([DECRYPT_NAME_INDEX, DECRYPT_NAME_NUMBER])
            .map(str::to_owned)
            .collect::<BTreeSet<_>>();
        required.extend(
            request
                .expanded_targets
                .iter()
                .map(|target| target.recipe_symbol().to_owned()),
        );
        if let Some(coverage) = &self.external_consumer_coverage {
            required.extend(external_coverage_required_items(coverage));
        }
        Ok(required)
    }

    pub fn reconcile_layout(&mut self) -> anyhow::Result<()> {
        let planned = self.planned_output_symbols()?;
        self.layout.reconcile(&planned);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalConsumerCoverageContract {
    pub version: u32,
    pub entries: Vec<ExternalConsumerCoverageEntry>,
}

impl ExternalConsumerCoverageContract {
    /// The reviewed semantic inventory from the external `address.rs` audit.
    /// It intentionally contains no numeric value, address, RVA, pointer
    /// recipe, or previous capture result.
    pub fn external_address_table_v5() -> Self {
        use ExternalConsumerAuthorityClass as Authority;
        use ExternalConsumerCompatibility as Compatibility;
        use ExternalConsumerCoverageMapping as Mapping;

        let canonical =
            |external_name: &str, item: &str, authority| ExternalConsumerCoverageEntry {
                external_name: external_name.into(),
                mapping: Mapping::CanonicalItem {
                    item: item.into(),
                    authority,
                    bool_mask: None,
                },
            };
        let canonical_bool = |external_name: &str, item: &str, bool_mask: &str, authority| {
            ExternalConsumerCoverageEntry {
                external_name: external_name.into(),
                mapping: Mapping::CanonicalItem {
                    item: item.into(),
                    authority,
                    bool_mask: Some(bool_mask.into()),
                },
            }
        };
        let compatibility = |external_name: &str, mapping| ExternalConsumerCoverageEntry {
            external_name: external_name.into(),
            mapping: Mapping::Compatibility { mapping },
        };
        let unresolved = |external_name: &str, discovery| ExternalConsumerCoverageEntry {
            external_name: external_name.into(),
            mapping: Mapping::Unresolved {
                discovery,
                missing_authority: ExternalConsumerMissingAuthority::RuntimeSemanticDiscovery,
            },
        };
        Self {
            version: EXTERNAL_CONSUMER_COVERAGE_VERSION,
            entries: vec![
                canonical("XENUINE_DECRYPT", "XENUINE_DECRYPT", Authority::Core),
                canonical("UWORLD", "UWORLD", Authority::Core),
                compatibility("GNAMES", Compatibility::GNamesRootAndInnerCheckpoint),
                compatibility("GNAMES_PTR_READ", Compatibility::GNamesPointerRead),
                canonical("CHUNK_SIZE", "CHUNK_SIZE", Authority::Core),
                canonical(
                    "GOBJECTS_ARRAY_STORAGE",
                    "GOBJECTS_ARRAY_STORAGE",
                    Authority::CoreSupporting,
                ),
                canonical(
                    "GOBJECTS_COUNT_STORAGE",
                    "GOBJECTS_COUNT_STORAGE",
                    Authority::CoreSupporting,
                ),
                compatibility("GOBJECTS_ARRAY_KEY", Compatibility::GObjectsArrayPointer),
                compatibility("GOBJECT_ITEM_STRIDE", Compatibility::GObjectsItemLayout),
                canonical(
                    "CURRENT_LEVEL",
                    "CURRENT_LEVEL",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "GAME_INSTANCE",
                    "GAME_INSTANCE",
                    Authority::RuntimeSemanticDiscovery,
                ),
                compatibility("LOCAL_PLAYER", Compatibility::LocalPlayersArray),
                compatibility("ACTORS_ARRAY", Compatibility::ActorListSplit),
                canonical(
                    "PLAYER_CONTROLLER",
                    "PLAYER_CONTROLLER",
                    Authority::RuntimeSemanticDiscovery,
                ),
                canonical("LOCAL_PAWN", "LOCAL_PAWN", Authority::GObjectsReflection),
                canonical(
                    "CONTROLLER_PAWN",
                    "CONTROLLER_PAWN",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "PLAYER_CAMERA_MANAGER",
                    "PLAYER_CAMERA_MANAGER",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "INVENTORY_FACADE",
                    "INVENTORY_FACADE",
                    Authority::GObjectsReflection,
                ),
                canonical("INVENTORY", "INVENTORY", Authority::GObjectsReflection),
                canonical(
                    "INVENTORY_ITEMS",
                    "INVENTORY_ITEMS",
                    Authority::GObjectsReflection,
                ),
                canonical("EQUIPMENT", "EQUIPMENT", Authority::GObjectsReflection),
                canonical(
                    "EQUIPMENT_ITEMS",
                    "EQUIPMENT_ITEMS",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "ITEM_STACK_COUNT",
                    "ITEM_STACK_COUNT",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "ROOT_COMPONENT",
                    "ROOT_COMPONENT",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "SPECTATED_COUNT",
                    "SPECTATED_COUNT",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "LAST_TEAM_NUM",
                    "LAST_TEAM_NUM",
                    Authority::GObjectsReflection,
                ),
                canonical("GENDER", "GENDER", Authority::GObjectsReflection),
                unresolved("BONE_ARRAY", RuntimeOffsetId::BoneArray),
                canonical("MESH", "MESH", Authority::GObjectsReflection),
                canonical(
                    "COMPONENT_TO_WORLD",
                    "COMPONENT_TO_WORLD",
                    Authority::RuntimeSemanticDiscovery,
                ),
                canonical(
                    "ACTOR_ROOT_COMPONENT_POSITION",
                    "ACTOR_ROOT_COMPONENT_POSITION",
                    Authority::RuntimeSemanticDiscovery,
                ),
                unresolved("LAST_UPDATE_VELOCITY", RuntimeOffsetId::ComponentVelocity),
                canonical(
                    "CAMERA_CACHE_FOV",
                    "CAMERA_CACHE_FOV",
                    Authority::DeterministicComposition,
                ),
                canonical(
                    "CAMERA_CACHE_LOCATION",
                    "CAMERA_CACHE_LOCATION",
                    Authority::DeterministicComposition,
                ),
                canonical(
                    "CAMERA_CACHE_ROTATION",
                    "CAMERA_CACHE_ROTATION",
                    Authority::DeterministicComposition,
                ),
                canonical(
                    "WEAPON_PROCESSOR",
                    "WEAPON_PROCESSOR",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "EQUIPPED_WEAPONS",
                    "EQUIPPED_WEAPONS",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "CURRENT_WEAPON_INDEX",
                    "CURRENT_WEAPON_INDEX",
                    Authority::DeterministicComposition,
                ),
                canonical(
                    "WEAPON_TRAJECTORY_DATA",
                    "WEAPON_TRAJECTORY_DATA",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "TRAJECTORY_CONFIG",
                    "TRAJECTORY_CONFIG",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "TRAJECTORY_GRAVITY_Z",
                    "TRAJECTORY_GRAVITY_Z",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "WEAPON_TRAJECTORY_OVERRIDE",
                    "WEAPON_TRAJECTORY_OVERRIDE",
                    Authority::GObjectsReflection,
                ),
                unresolved(
                    "WEAPON_PRIVATE_FIELD_284",
                    RuntimeOffsetId::WeaponPrivateField,
                ),
                compatibility(
                    "MESH_3P",
                    Compatibility::CanonicalItem {
                        item: "MESH_3P_WEAPON".into(),
                    },
                ),
                canonical(
                    "WEAPON_ATTACHMENT_SLOT_RECORDS",
                    "WEAPON_ATTACHMENT_SLOT_RECORDS",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "WEAPON_ATTACHMENT_ASSET_DATA",
                    "WEAPON_ATTACHMENT_ASSET_DATA",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "WEAPON_ATTACHED_ITEM_INDICES",
                    "WEAPON_ATTACHED_ITEM_INDICES",
                    Authority::GObjectsReflection,
                ),
                compatibility(
                    "WEAPON_ATTACHED_ITEMS",
                    Compatibility::CanonicalItem {
                        item: "ATTACHED_ITEMS".into(),
                    },
                ),
                canonical(
                    "FIRING_ATTACH_POINT",
                    "FIRING_ATTACH_POINT",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "SCOPING_ATTACH_POINT",
                    "SCOPING_ATTACH_POINT",
                    Authority::GObjectsReflection,
                ),
                unresolved("ACTIVE_SCOPE_SIDE", RuntimeOffsetId::ActiveScopeSide),
                canonical(
                    "ZEROING_STATE_ARRAY",
                    "ZEROING_STATE_ARRAY",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "DEFAULT_ZEROING_DISTANCES",
                    "DEFAULT_ZEROING_DISTANCES",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "ATTACHMENT_OBJECTS_BOUNDED",
                    "ATTACHMENT_OBJECTS_BOUNDED",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "DISPROVED_PARTICLE_FIELD",
                    "DISPROVED_PARTICLE_FIELD",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "WEAPON_CONFIG_WEAPON_CLASS",
                    "WEAPON_CONFIG_WEAPON_CLASS",
                    Authority::DeterministicComposition,
                ),
                canonical(
                    "BALLISTIC_CURVE",
                    "BALLISTIC_CURVE",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "FLOAT_CURVES",
                    "FLOAT_CURVES",
                    Authority::GObjectsReflection,
                ),
                canonical("KEYS", "KEYS", Authority::GObjectsReflection),
                canonical(
                    "BALLISTIC_DRAG_SCALE",
                    "BALLISTIC_DRAG_SCALE",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "BALLISTIC_DROP_SCALE",
                    "BALLISTIC_DROP_SCALE",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "ANIM_SCRIPT_INSTANCE",
                    "ANIM_SCRIPT_INSTANCE",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "VEHICLE_RIDER_COMPONENT",
                    "VEHICLE_RIDER_COMPONENT",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "LAST_VEHICLE_PAWN",
                    "LAST_VEHICLE_PAWN",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "REPLICATED_MOVEMENT",
                    "REPLICATED_MOVEMENT",
                    Authority::DeterministicComposition,
                ),
                canonical("SEAT_INDEX", "SEAT_INDEX", Authority::GObjectsReflection),
                canonical("OBJECT_ID", "OBJECT_ID", Authority::CoreSupporting),
                canonical("OBJECT_OUTER", "OBJECT_OUTER", Authority::CoreSupporting),
                canonical("OBJECT_CLASS", "OBJECT_CLASS", Authority::CoreSupporting),
                canonical(
                    "OBJECT_NAME_NUMBER",
                    "OBJECT_NAME_NUMBER",
                    Authority::CoreSupporting,
                ),
                unresolved("TIME_SECONDS", RuntimeOffsetId::TimeSeconds),
                canonical(
                    "TIME_TILL_EXPLOSION",
                    "TIME_TILL_EXPLOSION",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "EXPLODE_STATE",
                    "EXPLODE_STATE",
                    Authority::RuntimeSemanticDiscovery,
                ),
                canonical(
                    "TRAINING_MAP_GRID",
                    "TRAINING_MAP_GRID",
                    Authority::GObjectsReflection,
                ),
                canonical_bool(
                    "RECENTLY_RENDERED",
                    "RECENTLY_RENDERED",
                    "RECENTLY_RENDERED_MASK",
                    Authority::GObjectsReflection,
                ),
                unresolved("MORTAR_ROTATION", RuntimeOffsetId::MortarRotation),
                unresolved("MORTAR_ENTITY", RuntimeOffsetId::MortarEntity),
                canonical(
                    "DROPPED_ITEM_ITEM",
                    "DROPPED_ITEM",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "ITEM_DEFINITION",
                    "ITEM_DEFINITION",
                    Authority::RuntimeSemanticDiscovery,
                ),
                canonical(
                    "ITEM_PACKAGE_ITEMS",
                    "ITEM_PACKAGE_ITEMS",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "DROPPED_ITEM_GROUP_MANAGER",
                    "DROPPED_ITEM_GROUP_MANAGER",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "DROPPED_ITEM_GROUP_COMPONENT_ITEM",
                    "DROPPED_ITEM_GROUP_COMPONENT_ITEM",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "ACTOR_BLUEPRINT_CREATED_COMPONENTS",
                    "ACTOR_BLUEPRINT_CREATED_COMPONENTS",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "ACTOR_INSTANCE_COMPONENTS",
                    "ACTOR_INSTANCE_COMPONENTS",
                    Authority::GObjectsReflection,
                ),
                canonical(
                    "SCENE_COMPONENT_ATTACH_CHILDREN",
                    "SCENE_COMPONENT_ATTACH_CHILDREN",
                    Authority::GObjectsReflection,
                ),
            ],
        }
    }

    pub fn uobject_layout_projection_items(&self) -> BTreeSet<String> {
        self.entries
            .iter()
            .filter_map(|entry| match &entry.mapping {
                ExternalConsumerCoverageMapping::CanonicalItem { item, .. }
                    if UOBJECT_LAYOUT_PROJECTION_ITEMS.contains(&item.as_str()) =>
                {
                    Some(item.clone())
                }
                _ => None,
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalConsumerCoverageEntry {
    pub external_name: String,
    #[serde(flatten)]
    pub mapping: ExternalConsumerCoverageMapping,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ExternalConsumerCoverageMapping {
    CanonicalItem {
        item: String,
        authority: ExternalConsumerAuthorityClass,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bool_mask: Option<String>,
    },
    Compatibility {
        mapping: ExternalConsumerCompatibility,
    },
    Unresolved {
        discovery: RuntimeOffsetId,
        missing_authority: ExternalConsumerMissingAuthority,
    },
    SuspiciousCandidate {
        candidate_item: String,
        discovery: RuntimeOffsetId,
        missing_authority: ExternalConsumerMissingAuthority,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExternalConsumerAuthorityClass {
    Core,
    CoreSupporting,
    GObjectsReflection,
    RuntimeSemanticDiscovery,
    DeterministicComposition,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ExternalConsumerCompatibility {
    GNamesRootAndInnerCheckpoint,
    /// Compatibility member offset for readers that resume from
    /// `GNAMES_INNER_STORAGE` and then read the chunks-table pointer.
    GNamesPointerRead,
    GObjectsArrayPointer,
    GObjectsItemLayout,
    LocalPlayersArray,
    ActorListSplit,
    CanonicalItem {
        item: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExternalConsumerMissingAuthority {
    RuntimeSemanticDiscovery,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReflectionSelection {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bool_mask: Option<String>,
    pub selector: ReflectionSelector,
}

/// A stable owner/class constraint for native-field research.  Unlike
/// [`ReflectionSelection`], this is deliberately non-emitting: aggregate
/// identity alone establishes no numeric member offset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReflectedAggregateSelection {
    pub name: String,
    pub selector: AggregateIdentity,
}

impl ReflectionSelection {
    pub fn exact_path(&self) -> Option<&[SdkSelector]> {
        match &self.selector {
            ReflectionSelector::ExactPath { path }
            | ReflectionSelector::TArrayMember { path, .. } => Some(path),
            ReflectionSelector::SemanticAlias { .. } => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReflectionSelector {
    ExactPath {
        path: Vec<SdkSelector>,
    },
    /// A deterministic projection into the stable in-memory `TArray` header
    /// immediately following one exact reflected array declaration.  This is
    /// intentionally not a traversable reflection path: only the terminal
    /// array header's `Count` member is permitted.
    TArrayMember {
        path: Vec<SdkSelector>,
        member: TArrayMember,
    },
    SemanticAlias {
        selector: SemanticAliasSelector,
    },
}

/// Fixed UE4 x64 `TArray` header members.  These are ABI members rather than
/// reflected `UProperty` declarations, so their numeric locations never occur
/// in a selection manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TArrayMember {
    Count,
}

impl TArrayMember {
    pub const fn member_offset(self) -> u32 {
        match self {
            Self::Count => 0x8,
        }
    }
}

const TARRAY_HEADER_SIZE: u32 = 0x10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticAliasSelector {
    pub owner: AggregateIdentity,
    pub reflected_type: TypePredicate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u32>,
    #[serde(default)]
    pub required_flags: u64,
    #[serde(default)]
    pub neighborhood: Vec<NeighborPredicate>,
    pub runtime_validator: RuntimeInvariantId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum TypePredicate {
    CppType {
        exact: String,
    },
    Boundary {
        boundary: BoundaryKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<AggregateIdentity>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NeighborPredicate {
    pub relative_index: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpp_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u32>,
    #[serde(default)]
    pub required_flags: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeInvariantId {
    WorldOwnership,
    ExactClassMembership,
    TemporalVelocity,
    TransformTranslationAgreement,
    SkeletalBoneBounds,
    TrajectorySemantics,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectionStatus {
    New,
    Missing,
    Ambiguous,
    Unsupported,
    Invalid,
}

impl std::fmt::Display for SelectionStatus {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::New => "new",
            Self::Missing => "missing",
            Self::Ambiguous => "ambiguous",
            Self::Unsupported => "unsupported",
            Self::Invalid => "invalid",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionResolution {
    pub status: SelectionStatus,
    pub current_offset: Option<u64>,
    pub component_offsets: Vec<u32>,
    pub reason: Option<String>,
}

impl SelectionResolution {
    pub fn can_generate(&self) -> bool {
        self.status == SelectionStatus::New && self.current_offset.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedOffsetCatalog {
    pub schema_version: u32,
    pub build: BuildIdentity,
    pub capture_id: CaptureId,
    pub constants: Vec<GeneratedConstant>,
    pub functions: Vec<GeneratedDecoderFunction>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedConstant {
    pub name: String,
    pub value: GeneratedValue,
    pub provenance: GeneratedProvenance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FNameDecoderRole {
    Index,
    Number,
}

impl FNameDecoderRole {
    pub(crate) fn function_name(self) -> &'static str {
        match self {
            Self::Index => "DecryptNameIndex",
            Self::Number => "DecryptNameNumber",
        }
    }
}

pub(crate) fn resolve_fname_decoders(
    index: &SdkSnapshot,
) -> anyhow::Result<Vec<GeneratedDecoderFunction>> {
    let record = index
        .bootstrap_discoveries
        .iter()
        .find(|record| record.id() == BootstrapDiscoveryId::UObjectLayout)
        .context(
            "required UObject-layout bootstrap evidence is missing; run a new live semantic capture",
        )?;
    let BootstrapDiscoveryRecord::UObjectLayout(evidence) = record else {
        unreachable!("bootstrap ID and variant must agree")
    };
    let value = require_unique(&evidence.outcome, "UObject layout bootstrap")?;
    let mut functions = BTreeMap::new();
    add_decoder_function(
        &mut functions,
        FNameDecoderRole::Index,
        value.name_index_offset,
        value.name_index_decoder,
        evidence,
    )?;
    add_decoder_function(
        &mut functions,
        FNameDecoderRole::Number,
        value.name_number_offset,
        value.name_number_decoder,
        evidence,
    )?;
    Ok(functions.into_values().collect())
}

pub(crate) fn validate_generated_decoder_function(
    function: &GeneratedDecoderFunction,
) -> anyhow::Result<()> {
    if function.name != function.input_role.function_name() {
        anyhow::bail!(
            "generated decoder function '{}' has an incompatible FName input role",
            function.name
        );
    }
    validate_decoder_program(function.program, function.input_role)?;
    if function.provenance.id != BootstrapDiscoveryId::UObjectLayout
        || function.provenance.input_role != function.input_role
        || function.provenance.input_offset != function.input_offset
        || function.provenance.program != function.program
    {
        anyhow::bail!(
            "generated decoder function '{}' does not have complete matching UObject-layout provenance",
            function.name
        );
    }
    if function.provenance.anchors.is_empty() || function.provenance.validations.is_empty() {
        anyhow::bail!(
            "generated decoder function '{}' has incomplete semantic provenance",
            function.name
        );
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedDecoderProvenance {
    pub id: BootstrapDiscoveryId,
    pub accounting: CandidateAccounting,
    pub anchors: Vec<SemanticAnchor>,
    pub validations: Vec<ValidationEvidence>,
    pub dependencies: Vec<DiscoveryDependency>,
    pub input_role: FNameDecoderRole,
    pub input_offset: u32,
    pub program: WordDecoder32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedDecoderFunction {
    pub name: String,
    pub input_role: FNameDecoderRole,
    pub input_offset: u32,
    pub program: WordDecoder32,
    pub provenance: GeneratedDecoderProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum GeneratedValue {
    U64(u64),
    Bool(bool),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case", deny_unknown_fields)]
pub enum GeneratedProvenance {
    Reflection {
        path: Vec<SdkSelector>,
        component_offsets: Vec<u32>,
    },
    RuntimeDiscovery {
        id: RuntimeOffsetId,
        accounting: CandidateAccounting,
        anchors: Vec<SemanticAnchor>,
        validations: Vec<ValidationEvidence>,
        dependencies: Vec<DiscoveryDependency>,
    },
    Bootstrap {
        id: BootstrapDiscoveryId,
        accounting: CandidateAccounting,
        anchors: Vec<SemanticAnchor>,
        validations: Vec<ValidationEvidence>,
        dependencies: Vec<DiscoveryDependency>,
    },
}

pub fn load_manifest(path: &Path) -> anyhow::Result<SelectionManifest> {
    let contents = std::fs::read_to_string(path)
        .with_context(|| format!("read selection manifest {}", path.display()))?;
    let manifest = deserialize_manifest(&contents)
        .with_context(|| format!("parse YAML selection manifest {}", path.display()))?;
    validate_manifest(&manifest)?;
    Ok(manifest)
}

pub fn load_or_new_manifest(path: &Path) -> anyhow::Result<SelectionManifest> {
    if path.exists() {
        load_manifest(path)
    } else {
        Ok(SelectionManifest::default())
    }
}

fn deserialize_manifest(contents: &str) -> anyhow::Result<SelectionManifest> {
    let options = serde_saphyr::options! {
        duplicate_keys: serde_saphyr::DuplicateKeyPolicy::Error,
        merge_keys: serde_saphyr::MergeKeyPolicy::Error,
        strict_booleans: true,
    };
    serde_saphyr::from_str_with_options(contents, options)
        .context("deserialize selection manifest YAML")
}

pub(crate) fn serialize_manifest(manifest: &SelectionManifest) -> anyhow::Result<String> {
    let options = serde_saphyr::ser_options! {
        indent_step: 2,
        compact_list_indent: false,
    };
    serde_saphyr::to_string_with_options(manifest, options)
        .context("serialize selection manifest YAML")
}

pub fn validate_manifest(manifest: &SelectionManifest) -> anyhow::Result<()> {
    if manifest.schema_version != SELECTION_SCHEMA_VERSION {
        anyhow::bail!(
            "unsupported selection manifest schema {} (expected {}); create a schema-{} YAML manifest",
            manifest.schema_version,
            SELECTION_SCHEMA_VERSION,
            SELECTION_SCHEMA_VERSION,
        );
    }
    let mut names = BTreeMap::<String, String>::new();
    let mut aggregate_names = BTreeSet::<&str>::new();
    for (index, entry) in manifest.aggregate_identities.iter().enumerate() {
        validate_alias(&entry.name)
            .with_context(|| format!("invalid alias for aggregate identity entry {}", index + 1))?;
        if !aggregate_names.insert(&entry.name) {
            anyhow::bail!(
                "duplicate aggregate identity alias '{}' at entry {}",
                entry.name,
                index + 1
            );
        }
        if entry.selector.package.trim().is_empty() || entry.selector.owner.trim().is_empty() {
            anyhow::bail!(
                "aggregate identity '{}' must name a non-empty package and owner",
                entry.name
            );
        }
    }
    for (index, entry) in manifest.reflection.iter().enumerate() {
        validate_alias(&entry.name)
            .with_context(|| format!("invalid alias for reflection entry {}", index + 1))?;
        if RESERVED_AUTOMATIC_ALIASES.contains(&entry.name.as_str()) || entry.name == "BONE_ARRAY" {
            anyhow::bail!(
                "reflection alias '{}' is reserved for automatic semantic discovery",
                entry.name
            );
        }
        if let Some(previous) = names.insert(
            entry.name.clone(),
            format!("reflection entry {}", index + 1),
        ) {
            anyhow::bail!(
                "duplicate selected output '{}' in {} and reflection entry {}",
                entry.name,
                previous,
                index + 1
            );
        }
        if let Some(bool_mask) = &entry.bool_mask {
            validate_alias(bool_mask).with_context(|| {
                format!("invalid bool-mask alias for reflection entry {}", index + 1)
            })?;
            let expected = format!("{}_MASK", entry.name);
            if bool_mask != &expected {
                anyhow::bail!(
                    "reflection bool-mask alias '{}' must be named '{}'",
                    bool_mask,
                    expected
                );
            }
            if RESERVED_AUTOMATIC_ALIASES.contains(&bool_mask.as_str()) {
                anyhow::bail!(
                    "reflection bool-mask alias '{}' is reserved for automatic semantic discovery",
                    bool_mask
                );
            }
            if let Some(previous) = names.insert(
                bool_mask.clone(),
                format!("bool mask for reflection entry {}", index + 1),
            ) {
                anyhow::bail!(
                    "duplicate selected output '{}' in {} and bool mask for reflection entry {}",
                    bool_mask,
                    previous,
                    index + 1
                );
            }
        }
        match &entry.selector {
            ReflectionSelector::ExactPath { path } => validate_exact_path(&entry.name, path)?,
            ReflectionSelector::TArrayMember { path, .. } => {
                if entry.bool_mask.is_some() {
                    anyhow::bail!(
                        "TArray member selector '{}' cannot publish a packed-bool mask",
                        entry.name
                    );
                }
                validate_exact_path(&entry.name, path)?;
            }
            ReflectionSelector::SemanticAlias { selector } => {
                validate_semantic_alias(&entry.name, selector)?
            }
        }
    }
    manifest.runtime_request()?.validate()?;
    if let Some(coverage) = &manifest.external_consumer_coverage {
        validate_external_consumer_coverage(coverage)?;
        if manifest.compatibility.local_player_alias {
            anyhow::bail!(
                "External Consumer Coverage maps LOCAL_PLAYER to the canonical LOCAL_PLAYERS array and cannot emit the deprecated singular compatibility alias"
            );
        }
        let planned = manifest.planned_output_symbols()?;
        for item in external_coverage_required_items(coverage) {
            if !planned.contains(&item) {
                anyhow::bail!(
                    "External Consumer Coverage requires canonical item {item}, but publication intent does not plan it"
                );
            }
        }
        for entry in &coverage.entries {
            let ExternalConsumerCoverageMapping::CanonicalItem {
                item,
                bool_mask: Some(required_mask),
                ..
            } = &entry.mapping
            else {
                continue;
            };
            let selection = manifest
                .reflection
                .iter()
                .find(|selection| selection.name == *item)
                .with_context(|| {
                    format!(
                        "External Consumer Coverage requires bool mask {required_mask} for missing reflection selection {item}"
                    )
                })?;
            if selection.bool_mask.as_ref() != Some(required_mask) {
                anyhow::bail!(
                    "External Consumer Coverage requires {item} to publish bool mask {required_mask}"
                );
            }
        }
        for entry in &coverage.entries {
            let ExternalConsumerCoverageMapping::SuspiciousCandidate { candidate_item, .. } =
                &entry.mapping
            else {
                continue;
            };
            let expected_path = external_suspicious_candidate_path(candidate_item)
                .context("External Consumer Coverage has an unknown suspicious candidate")?;
            let selection = manifest
                .reflection
                .iter()
                .find(|selection| selection.name == *candidate_item)
                .with_context(|| {
                    format!(
                        "suspicious candidate {candidate_item} has no exact reflection selection"
                    )
                })?;
            if !matches!(
                &selection.selector,
                ReflectionSelector::ExactPath { path } if path == &expected_path
            ) {
                anyhow::bail!(
                    "suspicious candidate {candidate_item} does not retain its reviewed exact reflection path"
                );
            }
        }
    }
    let planned = manifest.planned_output_symbols()?;
    manifest.layout.validate_plan_for_save(&planned)?;
    manifest
        .layout
        .validate_required_enabled(&manifest.required_output_symbols()?)?;
    Ok(())
}

pub fn validate_external_consumer_coverage(
    coverage: &ExternalConsumerCoverageContract,
) -> anyhow::Result<()> {
    if coverage.version != EXTERNAL_CONSUMER_COVERAGE_VERSION {
        anyhow::bail!(
            "unsupported External Consumer Coverage version {} (expected {})",
            coverage.version,
            EXTERNAL_CONSUMER_COVERAGE_VERSION
        );
    }
    let expected = ExternalConsumerCoverageContract::external_address_table_v5()
        .entries
        .into_iter()
        .map(|entry| (entry.external_name, entry.mapping))
        .collect::<BTreeMap<_, _>>();
    let mut actual = BTreeMap::new();
    for entry in &coverage.entries {
        validate_alias(&entry.external_name)
            .with_context(|| format!("invalid external consumer symbol {}", entry.external_name))?;
        if let ExternalConsumerCoverageMapping::CanonicalItem {
            bool_mask: Some(bool_mask),
            ..
        } = &entry.mapping
        {
            validate_alias(bool_mask).with_context(|| {
                format!(
                    "invalid external consumer bool-mask symbol for {}",
                    entry.external_name
                )
            })?;
        }
        if actual
            .insert(entry.external_name.clone(), entry.mapping.clone())
            .is_some()
        {
            anyhow::bail!(
                "External Consumer Coverage contains duplicate mapping for {}",
                entry.external_name
            );
        }
    }
    let unknown = actual
        .keys()
        .filter(|name| !expected.contains_key(*name))
        .cloned()
        .collect::<Vec<_>>();
    if !unknown.is_empty() {
        anyhow::bail!(
            "External Consumer Coverage contains unknown external symbols: {}",
            unknown.join(", ")
        );
    }
    let missing = expected
        .keys()
        .filter(|name| !actual.contains_key(*name))
        .cloned()
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        anyhow::bail!(
            "External Consumer Coverage is incomplete; missing audited symbols: {}",
            missing.join(", ")
        );
    }
    for (name, expected_mapping) in expected {
        if actual.get(&name) != Some(&expected_mapping) {
            anyhow::bail!(
                "External Consumer Coverage mapping for {name} does not match the reviewed semantic mapping"
            );
        }
    }
    Ok(())
}

pub fn external_coverage_required_items(
    coverage: &ExternalConsumerCoverageContract,
) -> BTreeSet<String> {
    let mut items = BTreeSet::new();
    for entry in &coverage.entries {
        match &entry.mapping {
            ExternalConsumerCoverageMapping::CanonicalItem { item, .. } => {
                items.insert(item.clone());
            }
            ExternalConsumerCoverageMapping::Compatibility { mapping } => match mapping {
                ExternalConsumerCompatibility::GNamesRootAndInnerCheckpoint => {
                    items.extend(["GNAMES".into(), "GNAMES_INNER_STORAGE".into()]);
                }
                ExternalConsumerCompatibility::GNamesPointerRead => {
                    items.insert("GNAMES_PTR_READ".into());
                }
                ExternalConsumerCompatibility::GObjectsArrayPointer
                | ExternalConsumerCompatibility::GObjectsItemLayout => {
                    items.insert("GOBJECTS".into());
                }
                ExternalConsumerCompatibility::LocalPlayersArray => {
                    items.extend(["LOCAL_PLAYERS".into(), "PLAYER_CONTROLLER_RECIPE".into()]);
                }
                ExternalConsumerCompatibility::ActorListSplit => {
                    items.extend([
                        "ACTOR_LIST_RECIPE".into(),
                        "ACTOR_CONTAINER".into(),
                        "ACTORS_ARRAY".into(),
                    ]);
                }
                ExternalConsumerCompatibility::CanonicalItem { item } => {
                    items.insert(item.clone());
                }
            },
            ExternalConsumerCoverageMapping::SuspiciousCandidate { candidate_item, .. } => {
                items.insert(candidate_item.clone());
            }
            ExternalConsumerCoverageMapping::Unresolved { .. } => {}
        }
    }
    items
}

pub fn external_coverage_placeholder_items(
    coverage: &ExternalConsumerCoverageContract,
) -> BTreeSet<String> {
    coverage
        .entries
        .iter()
        .filter(|entry| {
            matches!(
                &entry.mapping,
                ExternalConsumerCoverageMapping::SuspiciousCandidate { .. }
            )
        })
        .map(|entry| entry.external_name.clone())
        .collect()
}

pub fn external_suspicious_candidate_path(candidate_item: &str) -> Option<Vec<SdkSelector>> {
    match candidate_item {
        "GRAVITY_SCALE" => Some(vec![SdkSelector {
            package: "TslGame".into(),
            owner_kind: crate::sdk_snapshot::AggregateKind::Class,
            owner: "*2a398b1137".into(),
            property: "GravityScale".into(),
        }]),
        _ => None,
    }
}

pub fn validate_manifest_for_generation(manifest: &SelectionManifest) -> anyhow::Result<()> {
    validate_manifest(manifest)?;
    manifest
        .layout
        .validate_plan(&manifest.planned_output_symbols()?)
}

fn validate_exact_path(name: &str, path: &[SdkSelector]) -> anyhow::Result<()> {
    if path.is_empty() {
        anyhow::bail!("reflection selector '{name}' must contain at least one declaration step");
    }
    for (step_index, step) in path.iter().enumerate() {
        if step.package.trim().is_empty()
            || step.owner.trim().is_empty()
            || step.property.trim().is_empty()
        {
            anyhow::bail!(
                "reflection selector '{name}' path step {} must contain package, owner kind, directly declaring owner, and property",
                step_index + 1
            );
        }
    }
    Ok(())
}

fn validate_semantic_alias(name: &str, selector: &SemanticAliasSelector) -> anyhow::Result<()> {
    if selector.owner.package.trim().is_empty() || selector.owner.owner.trim().is_empty() {
        anyhow::bail!("semantic alias '{name}' has an incomplete owner identity");
    }
    if let TypePredicate::CppType { exact } = &selector.reflected_type
        && exact.trim().is_empty()
    {
        anyhow::bail!("semantic alias '{name}' has an empty exact C++ type");
    }
    if selector.size == Some(0) {
        anyhow::bail!("semantic alias '{name}' size cannot be zero");
    }
    Ok(())
}

pub fn validate_alias(alias: &str) -> anyhow::Result<()> {
    let mut chars = alias.chars();
    let Some(first) = chars.next() else {
        anyhow::bail!("alias cannot be empty");
    };
    if !first.is_ascii_uppercase()
        || !chars.all(|character| {
            character.is_ascii_uppercase() || character.is_ascii_digit() || character == '_'
        })
    {
        anyhow::bail!("alias must match ^[A-Z][A-Z0-9_]*$");
    }
    Ok(())
}

pub fn classify_manifest(
    index: &SdkSnapshot,
    manifest: &SelectionManifest,
) -> Vec<SelectionResolution> {
    let mut alias_counts = BTreeMap::<&str, usize>::new();
    for entry in &manifest.reflection {
        *alias_counts.entry(&entry.name).or_default() += 1;
    }
    manifest
        .reflection
        .iter()
        .map(|entry| {
            if validate_alias(&entry.name).is_err() {
                return invalid("alias must match ^[A-Z][A-Z0-9_]*$");
            }
            if alias_counts.get(entry.name.as_str()).copied().unwrap_or(0) > 1 {
                return invalid("alias is duplicated in the manifest");
            }
            resolve_selection(index, entry)
        })
        .collect()
}

pub fn resolve_selection(index: &SdkSnapshot, entry: &ReflectionSelection) -> SelectionResolution {
    match &entry.selector {
        ReflectionSelector::ExactPath { path } => resolve_exact_path(index, path),
        ReflectionSelector::TArrayMember { path, member } => {
            resolve_tarray_member(index, path, *member)
        }
        ReflectionSelector::SemanticAlias { .. } => SelectionResolution {
            status: SelectionStatus::Unsupported,
            current_offset: None,
            component_offsets: Vec::new(),
            reason: Some(
                "typed semantic aliases fail closed until current-invocation runtime validators are implemented"
                    .into(),
            ),
        },
    }
}

/// Confirm that a non-emitting aggregate selector still names one exact
/// reflected aggregate in the captured SDK.  This establishes only a class or
/// struct identity; it deliberately produces no member offset.
pub fn validate_aggregate_identities(
    index: &SdkSnapshot,
    manifest: &SelectionManifest,
) -> anyhow::Result<()> {
    for entry in &manifest.aggregate_identities {
        index.aggregate(&entry.selector).with_context(|| {
            format!(
                "aggregate identity '{}' no longer resolves to {} in the captured SDK",
                entry.name, entry.selector
            )
        })?;
    }
    Ok(())
}

fn resolve_tarray_member(
    index: &SdkSnapshot,
    path: &[SdkSelector],
    member: TArrayMember,
) -> SelectionResolution {
    let mut resolution = resolve_exact_path(index, path);
    if !resolution.can_generate() {
        return resolution;
    }

    let report = match crate::sdk_traversal::traverse_selector_path(
        index,
        &crate::canonical_names::CanonicalDisplayProjection::raw(),
        path,
    ) {
        Ok(report) => report,
        Err(diagnostic) => return invalid(&diagnostic.message),
    };
    let Some(terminal) = report.steps.last() else {
        return invalid("TArray member selector has no terminal reflected declaration");
    };
    if terminal.boundary != BoundaryKind::Array
        || !terminal.cpp_type.starts_with("TArray<")
        || terminal.size != TARRAY_HEADER_SIZE
    {
        return invalid(
            "TArray member selector terminal must be an exact 0x10-byte TArray reflected declaration",
        );
    }

    let member_offset = member.member_offset();
    let Some(total) = report.total_offset.checked_add(u64::from(member_offset)) else {
        return invalid("TArray member offset composition overflowed u64");
    };
    resolution.current_offset = Some(total);
    resolution.component_offsets.push(member_offset);
    resolution
}

fn resolve_exact_path(index: &SdkSnapshot, path: &[SdkSelector]) -> SelectionResolution {
    match crate::sdk_traversal::traverse_selector_path(
        index,
        &crate::canonical_names::CanonicalDisplayProjection::raw(),
        path,
    ) {
        Ok(report) => SelectionResolution {
            status: SelectionStatus::New,
            current_offset: Some(report.total_offset),
            component_offsets: report.steps.iter().map(|step| step.offset).collect(),
            reason: None,
        },
        Err(diagnostic) => {
            use crate::sdk_traversal::TraversalDiagnosticCode;
            let status = match diagnostic.code {
                TraversalDiagnosticCode::MissingOwner
                | TraversalDiagnosticCode::MissingProperty
                | TraversalDiagnosticCode::StalePropertyIdentity => SelectionStatus::Missing,
                TraversalDiagnosticCode::AmbiguousOwner
                | TraversalDiagnosticCode::AmbiguousProperty => SelectionStatus::Ambiguous,
                TraversalDiagnosticCode::InvalidPathSyntax
                | TraversalDiagnosticCode::OwnerMismatch
                | TraversalDiagnosticCode::BoundaryBlocked
                | TraversalDiagnosticCode::MissingInlineTarget
                | TraversalDiagnosticCode::OffsetOverflow => SelectionStatus::Invalid,
            };
            SelectionResolution {
                status,
                current_offset: None,
                component_offsets: Vec::new(),
                reason: Some(diagnostic.message),
            }
        }
    }
}

fn invalid(reason: &str) -> SelectionResolution {
    SelectionResolution {
        status: SelectionStatus::Invalid,
        current_offset: None,
        component_offsets: Vec::new(),
        reason: Some(reason.to_owned()),
    }
}

pub fn save_manifest(path: &Path, manifest: &SelectionManifest) -> anyhow::Result<()> {
    validate_manifest(manifest)?;
    let contents = serialize_manifest(manifest)?;
    crate::sdk_snapshot::atomic_write(path, contents.as_bytes())
        .with_context(|| format!("write selection manifest {}", path.display()))
}

pub fn save_runtime_review_pair(
    index_path: &Path,
    index: &SdkSnapshot,
    manifest_path: &Path,
    manifest: &SelectionManifest,
) -> anyhow::Result<()> {
    index
        .verify_eager_runtime_accounting()
        .context("validate the accepted Runtime Catalog Refresh epoch before saving")?;
    validate_manifest(manifest)?;
    let index_contents =
        serde_json::to_vec_pretty(index).context("serialize the enriched SDK index")?;
    let manifest_contents = serialize_manifest(manifest)?;
    crate::sdk_snapshot::atomic_write_bundle(
        &[
            (index_path, index_contents.as_slice()),
            (manifest_path, manifest_contents.as_bytes()),
        ],
        "runtime review index/manifest pair",
    )
}

pub fn resolve_catalog(
    index: &SdkSnapshot,
    manifest: &SelectionManifest,
) -> anyhow::Result<GeneratedOffsetCatalog> {
    index.verify()?;
    validate_manifest_for_generation(manifest)?;
    validate_aggregate_identities(index, manifest)?;
    let requirements = ProfileRequirements::for_profile(manifest.profile);
    requirements.require_accepted(index)?;

    let resolutions = classify_manifest(index, manifest);
    let blocked = manifest
        .reflection
        .iter()
        .zip(&resolutions)
        .filter(|(_, resolution)| !resolution.can_generate())
        .map(|(entry, resolution)| {
            format!(
                "{} ({}): {}",
                entry.name,
                resolution.status,
                resolution.reason.as_deref().unwrap_or("unresolved")
            )
        })
        .collect::<Vec<_>>();
    if !blocked.is_empty() {
        anyhow::bail!(
            "offset generation is blocked because required reflection selectors did not resolve exactly once:\n{}",
            blocked.join("\n")
        );
    }

    let mut by_name = BTreeMap::<String, GeneratedConstant>::new();
    let mut functions = BTreeMap::<String, GeneratedDecoderFunction>::new();
    for (entry, resolution) in manifest.reflection.iter().zip(resolutions) {
        let path = entry
            .exact_path()
            .context("resolved reflection selection did not contain an exact path")?
            .to_vec();
        insert_constant(
            &mut by_name,
            GeneratedConstant {
                name: entry.name.clone(),
                value: GeneratedValue::U64(
                    resolution
                        .current_offset
                        .context("resolved offset is absent")?,
                ),
                provenance: GeneratedProvenance::Reflection {
                    path,
                    component_offsets: resolution.component_offsets,
                },
            },
        )?;
    }

    for id in &requirements.required_bootstrap {
        let record = index
            .bootstrap_discoveries
            .iter()
            .find(|record| record.id() == *id)
            .with_context(|| {
                format!(
                    "required bootstrap semantic discovery {id:?} is missing; run a new live semantic capture"
                )
            })?;
        add_bootstrap_outputs(record, &mut by_name, &mut functions)?;
    }

    for id in &requirements.required_runtime {
        let record = index
            .runtime_discoveries
            .iter()
            .find(|record| record.id == *id)
            .with_context(|| {
                format!(
                    "required runtime semantic discovery {id:?} is missing; run a new live capture in suitable gameplay state"
                )
            })?;
        add_runtime_constant(record, &mut by_name)?;
    }

    // The legacy selector generator remains useful for exploratory consumers.
    // Include independently accepted enrichment records when present, but do
    // not turn the production pipeline's optional atomic layer into a core
    // publication gate here.
    for id in &requirements.enrichment_runtime {
        let Some(record) = index
            .runtime_discoveries
            .iter()
            .find(|record| record.id == *id)
        else {
            continue;
        };
        if record.outcome.status() == DiscoveryStatus::Unique {
            add_runtime_constant(record, &mut by_name)?;
        }
    }

    let catalog = GeneratedOffsetCatalog {
        schema_version: OFFSETS_PROVENANCE_SCHEMA_VERSION,
        build: index.provenance.build.clone(),
        capture_id: index.provenance.capture_id.clone(),
        constants: by_name.into_values().collect(),
        functions: functions.into_values().collect(),
    };
    validate_catalog(&catalog)?;
    Ok(catalog)
}

fn automatic_bootstrap_provenance(
    id: BootstrapDiscoveryId,
    accounting: CandidateAccounting,
    anchors: &[SemanticAnchor],
    validations: &[ValidationEvidence],
    dependencies: &[DiscoveryDependency],
) -> GeneratedProvenance {
    GeneratedProvenance::Bootstrap {
        id,
        accounting,
        anchors: anchors.to_vec(),
        validations: validations.to_vec(),
        dependencies: dependencies.to_vec(),
    }
}

fn add_bootstrap_outputs(
    record: &BootstrapDiscoveryRecord,
    output: &mut BTreeMap<String, GeneratedConstant>,
    functions: &mut BTreeMap<String, GeneratedDecoderFunction>,
) -> anyhow::Result<()> {
    macro_rules! add {
        ($name:literal, $value:expr, $id:expr, $record:expr) => {{
            let evidence = $record;
            insert_constant(
                output,
                GeneratedConstant {
                    name: $name.into(),
                    value: $value,
                    provenance: automatic_bootstrap_provenance(
                        $id,
                        evidence.accounting,
                        &evidence.anchors,
                        &evidence.validations,
                        &evidence.dependencies,
                    ),
                },
            )?;
        }};
    }

    match record {
        BootstrapDiscoveryRecord::Decrypt(evidence) => {
            let value = require_unique(&evidence.outcome, "decrypt bootstrap")?;
            add!(
                "XENUINE_DECRYPT",
                GeneratedValue::U64(u64::from(value.routine_storage_rva)),
                BootstrapDiscoveryId::Decrypt,
                evidence
            );
        }
        BootstrapDiscoveryRecord::GNames(evidence) => {
            let value = require_unique(&evidence.outcome, "GNames bootstrap")?;
            add!(
                "GNAMES",
                GeneratedValue::U64(u64::from(value.storage_rva)),
                BootstrapDiscoveryId::GNames,
                evidence
            );
            add!(
                "GNAMES_PTR_READ",
                GeneratedValue::U64(u64::from(value.pointer_read_offset)),
                BootstrapDiscoveryId::GNames,
                evidence
            );
            add!(
                "CHUNK_SIZE",
                GeneratedValue::U64(u64::from(value.chunk_size)),
                BootstrapDiscoveryId::GNames,
                evidence
            );
            add!(
                "GNAMES_CHUNK_SIZE",
                GeneratedValue::U64(u64::from(value.chunk_size)),
                BootstrapDiscoveryId::GNames,
                evidence
            );
        }
        BootstrapDiscoveryRecord::GObjects(evidence) => {
            let value = require_unique(&evidence.outcome, "GObjects bootstrap")?;
            add!(
                "GOBJECTS",
                GeneratedValue::U64(u64::from(value.array_storage_rva)),
                BootstrapDiscoveryId::GObjects,
                evidence
            );
        }
        BootstrapDiscoveryRecord::UObjectLayout(evidence) => {
            let value = require_unique(&evidence.outcome, "UObject layout bootstrap")?;
            add!(
                "OBJECT_ID",
                GeneratedValue::U64(u64::from(value.name_index_offset)),
                BootstrapDiscoveryId::UObjectLayout,
                evidence
            );
            add_decoder_function(
                functions,
                FNameDecoderRole::Index,
                value.name_index_offset,
                value.name_index_decoder,
                evidence,
            )?;
            add_decoder_function(
                functions,
                FNameDecoderRole::Number,
                value.name_number_offset,
                value.name_number_decoder,
                evidence,
            )?;
        }
        BootstrapDiscoveryRecord::ReflectionLayout(evidence) => {
            let _ = require_unique(&evidence.outcome, "reflection layout bootstrap")?;
        }
    }
    Ok(())
}

fn add_decoder_function(
    output: &mut BTreeMap<String, GeneratedDecoderFunction>,
    role: FNameDecoderRole,
    input_offset: u32,
    program: Option<WordDecoder32>,
    evidence: &crate::sdk_snapshot::UObjectLayoutEvidence,
) -> anyhow::Result<()> {
    if evidence.outcome.status() != crate::sdk_snapshot::DiscoveryStatus::Unique {
        anyhow::bail!("required FName {role:?} decoder evidence is not unique");
    }
    let program = program.with_context(|| {
        format!(
            "required FName {role:?} decoder program is missing; run a new live semantic capture"
        )
    })?;
    validate_decoder_program(program, role)?;
    let function = GeneratedDecoderFunction {
        name: role.function_name().into(),
        input_role: role,
        input_offset,
        program,
        provenance: GeneratedDecoderProvenance {
            id: BootstrapDiscoveryId::UObjectLayout,
            accounting: evidence.accounting,
            anchors: evidence.anchors.clone(),
            validations: evidence.validations.clone(),
            dependencies: evidence.dependencies.clone(),
            input_role: role,
            input_offset,
            program,
        },
    };
    if output.insert(function.name.clone(), function).is_some() {
        anyhow::bail!("generated decoder function name is duplicated");
    }
    Ok(())
}

fn validate_decoder_program(program: WordDecoder32, role: FNameDecoderRole) -> anyhow::Result<()> {
    if program.rotate_right >= 32 || program.shift_left >= 32 || program.shift_right >= 32 {
        anyhow::bail!("FName {role:?} decoder has an unrepresentable 32-bit rotate or shift count");
    }
    Ok(())
}

fn add_runtime_constant(
    record: &RuntimeDiscoveryRecord,
    output: &mut BTreeMap<String, GeneratedConstant>,
) -> anyhow::Result<()> {
    let value = require_unique(
        &record.outcome,
        &format!("runtime discovery {:?}", record.id),
    )?;
    if let (
        RuntimeOffsetId::ActorsArray,
        RuntimeDiscoveryValue::ActorArrayPath {
            level_to_container_offset,
            array_field_offset,
            data_member_offset,
            count_member_offset,
            capacity_member_offset,
        },
    ) = (record.id, value)
    {
        for (name, value) in [
            ("ACTOR_CONTAINER", *level_to_container_offset),
            ("ACTORS_ARRAY", *array_field_offset),
            ("ACTORS_ARRAY_DATA", *data_member_offset),
            ("ACTORS_ARRAY_COUNT", *count_member_offset),
            ("ACTORS_ARRAY_CAPACITY", *capacity_member_offset),
        ] {
            insert_constant(
                output,
                GeneratedConstant {
                    name: name.into(),
                    value: GeneratedValue::U64(u64::from(value)),
                    provenance: GeneratedProvenance::RuntimeDiscovery {
                        id: record.id,
                        accounting: record.accounting,
                        anchors: record.anchors.clone(),
                        validations: record.validations.clone(),
                        dependencies: record.dependencies.clone(),
                    },
                },
            )?;
        }
        return Ok(());
    }
    let (name, value) = match (record.id, value) {
        (RuntimeOffsetId::GWorld, RuntimeDiscoveryValue::StorageRva { rva }) => {
            ("UWORLD", GeneratedValue::U64(u64::from(*rva)))
        }
        (RuntimeOffsetId::GameInstance, RuntimeDiscoveryValue::MemberOffset { offset }) => {
            ("GAME_INSTANCE", GeneratedValue::U64(u64::from(*offset)))
        }
        (RuntimeOffsetId::LocalPlayers, RuntimeDiscoveryValue::ArrayField { field_offset, .. }) => {
            (
                "LOCAL_PLAYER",
                GeneratedValue::U64(u64::from(*field_offset)),
            )
        }
        (RuntimeOffsetId::PlayerController, RuntimeDiscoveryValue::MemberOffset { offset }) => {
            ("PLAYER_CONTROLLER", GeneratedValue::U64(u64::from(*offset)))
        }
        (
            RuntimeOffsetId::ComponentToWorld,
            RuntimeDiscoveryValue::TransformField {
                transform_offset, ..
            },
        ) => (
            "COMPONENT_TO_WORLD",
            GeneratedValue::U64(u64::from(*transform_offset)),
        ),
        (
            RuntimeOffsetId::RootComponentTranslation,
            RuntimeDiscoveryValue::TransformField {
                transform_offset,
                translation_member_offset,
            },
        ) => (
            "ACTOR_ROOT_COMPONENT_POSITION",
            GeneratedValue::U64(
                u64::from(*transform_offset)
                    .checked_add(u64::from(*translation_member_offset))
                    .context("root-component translation offset overflow")?,
            ),
        ),
        (RuntimeOffsetId::ComponentVelocity, RuntimeDiscoveryValue::MemberOffset { offset }) => (
            "LAST_UPDATE_VELOCITY",
            GeneratedValue::U64(u64::from(*offset)),
        ),
        (RuntimeOffsetId::BoneArray, RuntimeDiscoveryValue::MemberOffset { offset }) => {
            ("BONE_ARRAY", GeneratedValue::U64(u64::from(*offset)))
        }
        (RuntimeOffsetId::TrajectoryGravityZ, RuntimeDiscoveryValue::MemberOffset { offset }) => (
            "TRAJECTORY_GRAVITY_Z",
            GeneratedValue::U64(u64::from(*offset)),
        ),
        (
            RuntimeOffsetId::ProjectileExplodeState,
            RuntimeDiscoveryValue::MemberOffset { offset },
        ) => ("EXPLODE_STATE", GeneratedValue::U64(u64::from(*offset))),
        (RuntimeOffsetId::ItemDefinition, RuntimeDiscoveryValue::MemberOffset { offset }) => {
            ("ITEM_DEFINITION", GeneratedValue::U64(u64::from(*offset)))
        }
        _ => anyhow::bail!(
            "runtime discovery {:?} contained an incompatible typed value",
            record.id
        ),
    };
    insert_constant(
        output,
        GeneratedConstant {
            name: name.into(),
            value,
            provenance: GeneratedProvenance::RuntimeDiscovery {
                id: record.id,
                accounting: record.accounting,
                anchors: record.anchors.clone(),
                validations: record.validations.clone(),
                dependencies: record.dependencies.clone(),
            },
        },
    )
}

fn require_unique<'a, T>(outcome: &'a DiscoveryOutcome<T>, label: &str) -> anyhow::Result<&'a T> {
    match outcome {
        DiscoveryOutcome::Unique { value } => Ok(value),
        DiscoveryOutcome::Missing { diagnostic } => {
            anyhow::bail!("required {label} is missing: {diagnostic}")
        }
        DiscoveryOutcome::Ambiguous { diagnostic } => {
            anyhow::bail!("required {label} is ambiguous: {diagnostic}")
        }
        DiscoveryOutcome::Unsupported { diagnostic } => {
            anyhow::bail!("required {label} is unsupported: {diagnostic}")
        }
        DiscoveryOutcome::ReadFailed { diagnostic } => {
            anyhow::bail!("required {label} could not be read: {diagnostic}")
        }
    }
}

fn insert_constant(
    output: &mut BTreeMap<String, GeneratedConstant>,
    constant: GeneratedConstant,
) -> anyhow::Result<()> {
    validate_alias(&constant.name)?;
    if output.insert(constant.name.clone(), constant).is_some() {
        anyhow::bail!("generated constant name is duplicated");
    }
    Ok(())
}

pub fn validate_catalog(catalog: &GeneratedOffsetCatalog) -> anyhow::Result<()> {
    if catalog.schema_version != OFFSETS_PROVENANCE_SCHEMA_VERSION {
        anyhow::bail!(
            "unsupported offsets provenance schema {} (expected {})",
            catalog.schema_version,
            OFFSETS_PROVENANCE_SCHEMA_VERSION
        );
    }
    if catalog.build.game_version.trim().is_empty()
        || catalog.build.module.timestamp == 0
        || catalog.build.module.image_size == 0
        || catalog.capture_id.as_str().trim().is_empty()
    {
        anyhow::bail!("generated offset catalog has an incomplete build/capture identity");
    }
    let mut names = BTreeMap::<&str, &GeneratedValue>::new();
    for constant in &catalog.constants {
        validate_alias(&constant.name)?;
        if names.insert(&constant.name, &constant.value).is_some() {
            anyhow::bail!(
                "generated offset catalog does not have a name/value bijection: duplicate {}",
                constant.name
            );
        }
    }
    if catalog.constants.is_empty() {
        anyhow::bail!("generated offset catalog cannot be empty");
    }
    if names.contains_key("OBJECT_ID_2") || names.contains_key("ENABLE_DECRYPT_C_INDEX_2") {
        anyhow::bail!(
            "first-milestone generated catalog must not emit OBJECT_ID_2 or an FName-number compatibility alias"
        );
    }
    let object_id = names.get("OBJECT_ID").context(
        "generated offset catalog is missing OBJECT_ID from accepted FName-index evidence",
    )?;
    let GeneratedValue::U64(object_id) = object_id else {
        anyhow::bail!("generated OBJECT_ID must be a u64 member offset");
    };
    let object_id = u32::try_from(*object_id)
        .context("generated OBJECT_ID does not fit the accepted u32 UObject member width")?;

    let mut function_names = BTreeMap::<&str, &GeneratedDecoderFunction>::new();
    for function in &catalog.functions {
        if function_names.insert(&function.name, function).is_some() {
            anyhow::bail!(
                "generated offset catalog does not have a function/provenance bijection: duplicate {}",
                function.name
            );
        }
        if function.name != function.input_role.function_name() {
            anyhow::bail!(
                "generated decoder function '{}' has an incompatible FName input role",
                function.name
            );
        }
        validate_decoder_program(function.program, function.input_role)?;
        if function.provenance.id != BootstrapDiscoveryId::UObjectLayout
            || function.provenance.input_role != function.input_role
            || function.provenance.input_offset != function.input_offset
            || function.provenance.program != function.program
        {
            anyhow::bail!(
                "generated decoder function '{}' does not have complete matching UObject-layout provenance",
                function.name
            );
        }
        if function.provenance.anchors.is_empty() || function.provenance.validations.is_empty() {
            anyhow::bail!(
                "generated decoder function '{}' has incomplete semantic provenance",
                function.name
            );
        }
    }
    let index = function_names
        .get("DecryptNameIndex")
        .context("generated offset catalog is missing DecryptNameIndex")?;
    let number = function_names
        .get("DecryptNameNumber")
        .context("generated offset catalog is missing DecryptNameNumber")?;
    if index.input_role != FNameDecoderRole::Index || index.input_offset != object_id {
        anyhow::bail!(
            "DecryptNameIndex must use the accepted FName-index member emitted as OBJECT_ID"
        );
    }
    if number.input_role != FNameDecoderRole::Number {
        anyhow::bail!("DecryptNameNumber must use independent FName-number evidence");
    }
    if function_names.len() != 2 {
        anyhow::bail!(
            "first-milestone generated catalog must contain exactly the two accepted FName decoder functions"
        );
    }
    Ok(())
}

pub fn render_rust(catalog: &GeneratedOffsetCatalog) -> anyhow::Result<String> {
    validate_catalog(catalog)?;
    let mut output = String::new();
    writeln!(
        output,
        "// Generated by Dumper from TslGame {}.",
        catalog.build.game_version
    )?;
    writeln!(
        output,
        "// Source module: timestamp 0x{:08X}, image size 0x{:08X}.",
        catalog.build.module.timestamp, catalog.build.module.image_size
    )?;
    writeln!(output, "// Capture ID: {}.\n", catalog.capture_id.as_str())?;

    for constant in &catalog.constants {
        let (label, detail) = provenance_comment(&constant.provenance);
        match constant.value {
            GeneratedValue::U64(value) => {
                writeln!(
                    output,
                    "pub const {}: u64 = 0x{value:X}; // {label}: {detail}",
                    constant.name
                )?;
            }
            GeneratedValue::Bool(value) => {
                writeln!(
                    output,
                    "pub const {}: bool = {value}; // {label}: {detail}",
                    constant.name
                )?;
            }
        }
    }
    if !catalog.functions.is_empty() {
        writeln!(output)?;
    }
    for function in &catalog.functions {
        let (label, detail) = decoder_provenance_comment(&function.provenance);
        let input_member = match function.input_role {
            FNameDecoderRole::Index => "OBJECT_ID",
            FNameDecoderRole::Number => "the accepted FName-number",
        };
        writeln!(
            output,
            "// {label}: {detail}; input {:?} at {input_member} member 0x{:X}.",
            function.input_role, function.input_offset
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
        writeln!(output, "}}\n")?;
    }
    validate_rendered_rust(&output, catalog)?;
    Ok(output)
}

fn decoder_provenance_comment(provenance: &GeneratedDecoderProvenance) -> (&'static str, String) {
    (
        "Bootstrap semantic discovery",
        format!("{:?} {:?} decoder", provenance.id, provenance.input_role),
    )
}

fn provenance_comment(provenance: &GeneratedProvenance) -> (&'static str, String) {
    match provenance {
        GeneratedProvenance::Reflection {
            path,
            component_offsets,
        } => {
            let path = path
                .iter()
                .map(|step| format!("{}::{}::{}", step.package, step.owner, step.property))
                .collect::<Vec<_>>()
                .join(" -> ");
            let addition = if component_offsets.len() > 1 {
                format!(
                    " [{}]",
                    component_offsets
                        .iter()
                        .map(|value| format!("0x{value:X}"))
                        .collect::<Vec<_>>()
                        .join(" + ")
                )
            } else {
                String::new()
            };
            ("GObjects reflection", format!("{path}{addition}"))
        }
        GeneratedProvenance::RuntimeDiscovery { id, .. } => {
            ("Runtime semantic discovery", format!("{id:?}"))
        }
        GeneratedProvenance::Bootstrap { id, .. } => {
            ("Bootstrap semantic discovery", format!("{id:?}"))
        }
    }
}

fn validate_rendered_rust(output: &str, catalog: &GeneratedOffsetCatalog) -> anyhow::Result<()> {
    if !output.ends_with('\n') {
        anyhow::bail!("generated Rust must end with a newline");
    }
    let constant_lines = output
        .lines()
        .filter(|line| line.starts_with("pub const "))
        .collect::<Vec<_>>();
    if constant_lines.len() != catalog.constants.len() {
        anyhow::bail!("generated Rust and provenance do not have a name/value bijection");
    }
    for constant in &catalog.constants {
        let declaration = match constant.value {
            GeneratedValue::U64(value) => {
                format!("pub const {}: u64 = 0x{value:X};", constant.name)
            }
            GeneratedValue::Bool(value) => {
                format!("pub const {}: bool = {value};", constant.name)
            }
        };
        let matching = constant_lines
            .iter()
            .filter(|line| line.starts_with(&declaration))
            .count();
        if matching != 1 {
            anyhow::bail!(
                "generated Rust does not contain exactly one name/value declaration for {}",
                constant.name
            );
        }
    }
    for line in constant_lines {
        let valid = [
            "// GObjects reflection:",
            "// Runtime semantic discovery:",
            "// Bootstrap semantic discovery:",
        ]
        .iter()
        .any(|label| line.contains(label));
        if !valid {
            anyhow::bail!("generated Rust contains a forbidden or unknown provenance label");
        }
    }
    let function_lines = output
        .lines()
        .filter(|line| line.starts_with("pub fn "))
        .collect::<Vec<_>>();
    if function_lines.len() != catalog.functions.len() {
        anyhow::bail!("generated Rust and provenance do not have a function bijection");
    }
    for function in &catalog.functions {
        let declaration = format!("pub fn {}(raw: u32) -> u32 {{", function.name);
        if function_lines
            .iter()
            .filter(|line| **line == declaration)
            .count()
            != 1
        {
            anyhow::bail!(
                "generated Rust does not contain exactly one decoder function for {}",
                function.name
            );
        }
    }
    Ok(())
}

pub fn render_provenance_json(catalog: &GeneratedOffsetCatalog) -> anyhow::Result<Vec<u8>> {
    validate_catalog(catalog)?;
    serde_json::to_vec_pretty(catalog).context("serialize offsets provenance catalog")
}

pub fn provenance_path_for(output_path: &Path) -> PathBuf {
    let stem = output_path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("offsets");
    output_path.with_file_name(format!("{stem}-provenance.json"))
}

pub fn generate_artifacts(
    index: &SdkSnapshot,
    manifest: &SelectionManifest,
    output_path: &Path,
) -> anyhow::Result<PathBuf> {
    let catalog = resolve_catalog(index, manifest)?;
    let rust = render_rust(&catalog)?;
    let rust = crate::generated_format::format_rust(rust.as_bytes())
        .context("format generated Rust offsets")?;
    let provenance = render_provenance_json(&catalog)?;
    let provenance_path = provenance_path_for(output_path);
    write_artifact_pair(output_path, &rust, &provenance_path, &provenance)?;
    Ok(provenance_path)
}

pub fn save_and_generate(
    index: &SdkSnapshot,
    manifest: &SelectionManifest,
    manifest_path: &Path,
    output_path: &Path,
) -> anyhow::Result<PathBuf> {
    let manifest_contents = serialize_manifest(manifest)?;
    save_manifest_bytes(manifest_path, manifest_contents.as_bytes())?;
    generate_artifacts(index, manifest, output_path)
}

fn save_manifest_bytes(path: &Path, contents: &[u8]) -> anyhow::Result<()> {
    crate::sdk_snapshot::atomic_write(path, contents)
        .with_context(|| format!("write selection manifest {}", path.display()))
}

fn write_artifact_pair(
    rust_path: &Path,
    rust: &[u8],
    provenance_path: &Path,
    provenance: &[u8],
) -> anyhow::Result<()> {
    let old_rust = std::fs::read(rust_path).ok();
    crate::sdk_snapshot::atomic_write(rust_path, rust)
        .with_context(|| format!("atomically replace Rust constants {}", rust_path.display()))?;
    if let Err(error) = crate::sdk_snapshot::atomic_write(provenance_path, provenance) {
        let rollback = match old_rust {
            Some(bytes) => crate::sdk_snapshot::atomic_write(rust_path, &bytes),
            None => std::fs::remove_file(rust_path).map_err(anyhow::Error::from),
        };
        if let Err(rollback_error) = rollback {
            return Err(error).with_context(|| {
                format!(
                    "write provenance {} and roll back Rust {} ({rollback_error})",
                    provenance_path.display(),
                    rust_path.display()
                )
            });
        }
        return Err(error).with_context(|| {
            format!(
                "atomically replace provenance {}",
                provenance_path.display()
            )
        });
    }
    Ok(())
}

pub fn suggested_alias(property: &str) -> String {
    let mut alias = String::new();
    let mut previous_was_lower = false;
    for character in property.chars() {
        if character.is_ascii_alphanumeric() {
            if character.is_ascii_uppercase() && previous_was_lower && !alias.ends_with('_') {
                alias.push('_');
            }
            alias.push(character.to_ascii_uppercase());
            previous_was_lower = character.is_ascii_lowercase();
        } else if !alias.is_empty() && !alias.ends_with('_') {
            alias.push('_');
            previous_was_lower = false;
        }
    }
    alias.trim_matches('_').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk_snapshot::{
        AggregateKind, NormalizedType, SdkAggregate, SdkPackage, SdkProperty,
    };

    fn property(
        name: &str,
        offset: u32,
        boundary: BoundaryKind,
        target: Option<AggregateIdentity>,
    ) -> SdkProperty {
        SdkProperty {
            name: name.into(),
            property_class: "FixtureProperty".into(),
            cpp_type: "fixture".into(),
            offset,
            element_size: 8,
            array_dim: 1,
            size: 8,
            flags: 0,
            bool_mask: None,
            normalized_type: NormalizedType { boundary, target },
        }
    }

    fn tarray_property(name: &str, offset: u32) -> SdkProperty {
        SdkProperty {
            name: name.into(),
            property_class: "ArrayProperty".into(),
            cpp_type: "TArray<UObject*>".into(),
            offset,
            element_size: 16,
            array_dim: 1,
            size: TARRAY_HEADER_SIZE,
            flags: 0,
            bool_mask: None,
            normalized_type: NormalizedType {
                boundary: BoundaryKind::Array,
                target: None,
            },
        }
    }

    fn aggregate(
        package: &str,
        kind: AggregateKind,
        name: &str,
        properties: Vec<SdkProperty>,
    ) -> SdkAggregate {
        SdkAggregate {
            kind,
            metaclass: match kind {
                AggregateKind::Class => "Class",
                AggregateKind::Struct => "ScriptStruct",
            }
            .into(),
            package: package.into(),
            name: name.into(),
            cpp_name: name.into(),
            super_cpp_name: None,
            super_size: 0,
            size: 0x100,
            alignment: 8,
            properties,
            functions: vec![],
        }
    }

    fn fixture() -> SdkSnapshot {
        let vector_id = AggregateIdentity {
            package: "Core".into(),
            owner_kind: AggregateKind::Struct,
            owner: "Vector".into(),
        };
        let provenance = crate::sdk_snapshot::test_provenance("v2", 0x12, 0x2000_0000);
        let (bootstrap_discoveries, runtime_discoveries) =
            crate::sdk_snapshot::test_required_discoveries(
                &provenance,
                0x1000,
                0x2000,
                0x3000,
                0x4000,
            );
        let mut snapshot = SdkSnapshot {
            schema_version: crate::sdk_snapshot::SDK_INDEX_SCHEMA_VERSION,
            authority_model: crate::sdk_snapshot::SdkAuthorityModel::CurrentInvocationSemantic,
            provenance,
            runtime_refresh_id: Some(
                crate::sdk_snapshot::RuntimeRefreshId::new("runtime-refresh-generator-v1").unwrap(),
            ),
            declaration_relationships: Vec::new(),
            enum_references: Vec::new(),
            registry_walks: SdkSnapshot::default().registry_walks,
            packages: BTreeMap::from([
                (
                    "Engine".into(),
                    SdkPackage {
                        classes: vec![aggregate(
                            "Engine",
                            AggregateKind::Class,
                            "Actor",
                            vec![
                                property(
                                    "Location",
                                    0x20,
                                    BoundaryKind::InlineStruct,
                                    Some(vector_id),
                                ),
                                property("Owner", 0x30, BoundaryKind::UObjectReference, None),
                            ],
                        )],
                        ..SdkPackage::default()
                    },
                ),
                (
                    "Core".into(),
                    SdkPackage {
                        structs: vec![aggregate(
                            "Core",
                            AggregateKind::Struct,
                            "Vector",
                            vec![property("X", 0x8, BoundaryKind::Scalar, None)],
                        )],
                        ..SdkPackage::default()
                    },
                ),
            ]),
            bootstrap_discoveries,
            runtime_discoveries,
            runtime_request: crate::runtime_selection::RuntimeDiscoveryRequest::empty(),
            runtime_target_outcomes: Vec::new(),
        };
        snapshot.bind_runtime_refresh_epoch(
            crate::sdk_snapshot::RuntimeRefreshId::new("runtime-refresh-generator-v1").unwrap(),
        );
        snapshot.populate_test_declaration_relationships();
        snapshot
    }

    fn step(package: &str, kind: AggregateKind, owner: &str, property: &str) -> SdkSelector {
        SdkSelector {
            package: package.into(),
            owner_kind: kind,
            owner: owner.into(),
            property: property.into(),
        }
    }

    fn selection(name: &str, path: Vec<SdkSelector>) -> ReflectionSelection {
        ReflectionSelection {
            name: name.into(),
            bool_mask: None,
            selector: ReflectionSelector::ExactPath { path },
        }
    }

    fn reviewed_manifest(mut manifest: SelectionManifest) -> SelectionManifest {
        manifest.reconcile_layout().unwrap();
        let unassigned = manifest
            .layout
            .groups
            .iter()
            .find(|group| group.name == crate::selected_layout::UNASSIGNED_GROUP)
            .unwrap()
            .items
            .clone();
        if !unassigned.is_empty() {
            manifest
                .layout
                .add_group("Selected Offsets".into())
                .unwrap();
            for item in unassigned {
                manifest
                    .layout
                    .assign_to_group(&item, "Selected Offsets")
                    .unwrap();
            }
        }
        manifest
    }

    #[test]
    fn semantic_manifest_rejects_every_legacy_numeric_authority_shape() {
        assert_eq!(SELECTION_SCHEMA_VERSION, 12);
        let current = serialize_manifest(&SelectionManifest::default()).unwrap();
        for legacy in [
            "verified_offsets:\n  - name: MANUAL\n    value: 16",
            "last_generated_sdk:\n  game_version: old",
            "offsets:\n  - name: OLD\n    accepted_offset: 16",
            "fallback: manual",
        ] {
            let source = format!("{current}{legacy}\n");
            assert!(deserialize_manifest(&source).is_err(), "{source}");
        }
    }

    #[test]
    fn schema_eleven_manifest_round_trips_closed_targets_layout_and_compatibility() {
        let manifest = reviewed_manifest(SelectionManifest {
            runtime_targets: [
                crate::runtime_selection::RuntimeDiscoveryTargetId::LocalPawn,
                crate::runtime_selection::RuntimeDiscoveryTargetId::RootComponent,
            ]
            .into_iter()
            .collect(),
            compatibility: crate::runtime_selection::RuntimeCompatibilityOptions {
                local_player_alias: true,
            },
            ..SelectionManifest::default()
        });
        validate_manifest(&manifest).unwrap();
        let encoded = serialize_manifest(&manifest).unwrap();
        let decoded = deserialize_manifest(&encoded).unwrap();
        assert_eq!(decoded, manifest);
        let request = decoded.runtime_request().unwrap();
        assert!(
            request.includes(crate::runtime_selection::RuntimeDiscoveryTargetId::PlayerController)
        );
        assert!(request.includes(crate::runtime_selection::RuntimeDiscoveryTargetId::ActorList));
        assert!(request.compatibility.local_player_alias);

        let unknown = encoded.replace("local_pawn", "future_unknown_target");
        assert!(deserialize_manifest(&unknown).is_err());
    }

    #[test]
    fn reflected_trajectory_gravity_can_replace_the_deferred_runtime_alias() {
        let manifest = reviewed_manifest(SelectionManifest {
            reflection: vec![selection(
                "TRAJECTORY_GRAVITY_Z",
                vec![step("Engine", AggregateKind::Class, "Actor", "Location")],
            )],
            ..SelectionManifest::default()
        });

        validate_manifest(&manifest).unwrap();
    }

    #[test]
    fn yaml_manifest_parser_rejects_ambiguous_yaml_features() {
        let encoded = serialize_manifest(&SelectionManifest::default()).unwrap();
        assert!(
            deserialize_manifest(&format!("schema_version: 11\n{encoded}")).is_err(),
            "duplicate mapping keys must be rejected"
        );
        assert!(
            deserialize_manifest(&format!("{encoded}<<: {{}}\n")).is_err(),
            "YAML merge keys must be rejected"
        );
        assert!(
            deserialize_manifest(&format!("{encoded}---\n{encoded}")).is_err(),
            "multiple YAML documents must be rejected"
        );
        assert!(
            deserialize_manifest(
                &encoded.replace("local_player_alias: false", "local_player_alias: yes")
            )
            .is_err(),
            "YAML 1.1 boolean spellings must be rejected"
        );
    }

    #[test]
    fn checked_in_manifest_is_canonical_yaml() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("offset-selections.yaml");
        let contents = std::fs::read_to_string(&path)
            .unwrap()
            .replace("\r\n", "\n");
        let manifest = load_manifest(&path).unwrap();
        assert_eq!(serialize_manifest(&manifest).unwrap(), contents);
    }

    #[test]
    fn schema_eleven_rejects_disabled_required_publication_rows() {
        let mut manifest = SelectionManifest::default();
        manifest.layout.item_settings.insert(
            DECRYPT_NAME_INDEX.into(),
            crate::selected_layout::SelectedOffsetItemSettings {
                enabled: false,
                output_name: None,
            },
        );

        let error = validate_manifest(&manifest).unwrap_err().to_string();
        assert!(error.contains("required publication items"), "{error}");
        assert!(error.contains(DECRYPT_NAME_INDEX), "{error}");
    }

    #[test]
    fn external_consumer_coverage_publishes_exact_adaptive_inventory_names() {
        let contract = ExternalConsumerCoverageContract::external_address_table_v5();
        assert_eq!(contract.entries.len(), 85);
        validate_external_consumer_coverage(&contract).unwrap();
        for exact_name in [
            "INVENTORY_FACADE",
            "INVENTORY",
            "INVENTORY_ITEMS",
            "EQUIPMENT",
            "EQUIPMENT_ITEMS",
            "ITEM_STACK_COUNT",
        ] {
            assert!(
                contract.entries.iter().any(|entry| {
                    entry.external_name == exact_name
                        && matches!(
                            &entry.mapping,
                            ExternalConsumerCoverageMapping::CanonicalItem {
                                item,
                                authority: ExternalConsumerAuthorityClass::GObjectsReflection,
                                bool_mask: None,
                            } if item == exact_name
                        )
                }),
                "missing exact adaptive consumer publication {exact_name}"
            );
        }
        assert_eq!(
            contract
                .entries
                .iter()
                .filter(|entry| matches!(
                    entry.mapping,
                    ExternalConsumerCoverageMapping::Unresolved { .. }
                ))
                .count(),
            7
        );
        assert_eq!(
            contract
                .entries
                .iter()
                .filter(|entry| matches!(
                    entry.mapping,
                    ExternalConsumerCoverageMapping::SuspiciousCandidate { .. }
                ))
                .count(),
            0
        );
        let trajectory = contract
            .entries
            .iter()
            .find(|entry| entry.external_name == "TRAJECTORY_GRAVITY_Z")
            .unwrap();
        assert!(matches!(
            &trajectory.mapping,
            ExternalConsumerCoverageMapping::CanonicalItem {
                item,
                authority: ExternalConsumerAuthorityClass::GObjectsReflection,
                ..
            } if item == "TRAJECTORY_GRAVITY_Z"
        ));

        let mut duplicate = contract.clone();
        duplicate.entries.push(duplicate.entries[0].clone());
        assert!(
            validate_external_consumer_coverage(&duplicate)
                .unwrap_err()
                .to_string()
                .contains("duplicate mapping")
        );

        let mut unknown = contract.clone();
        unknown.entries[0].external_name = "UNKNOWN_EXTERNAL_SYMBOL".into();
        assert!(
            validate_external_consumer_coverage(&unknown)
                .unwrap_err()
                .to_string()
                .contains("unknown external symbols")
        );

        let mut changed = contract.clone();
        changed.entries[0].mapping = ExternalConsumerCoverageMapping::CanonicalItem {
            item: "UWORLD".into(),
            authority: ExternalConsumerAuthorityClass::Core,
            bool_mask: None,
        };
        assert!(
            validate_external_consumer_coverage(&changed)
                .unwrap_err()
                .to_string()
                .contains("does not match the reviewed semantic mapping")
        );

        let mut unknown_field = serde_json::to_value(&contract).unwrap();
        unknown_field["entries"][0]["historical_value"] = serde_json::json!("0x1234");
        assert!(
            serde_json::from_value::<ExternalConsumerCoverageContract>(unknown_field).is_err(),
            "the numeric-free coverage wire contract must reject unknown fields"
        );

        let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("offset-selections.yaml");
        let manifest = load_manifest(&manifest_path).unwrap();
        assert_eq!(manifest.external_consumer_coverage, Some(contract));
        validate_manifest_for_generation(&manifest).unwrap();
    }

    #[test]
    fn schema_eleven_save_only_round_trips_layout_review_errors() {
        let root = std::env::temp_dir().join(format!(
            "offset_manifest_review_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = root.join("selection.yaml");
        std::fs::create_dir_all(&root).unwrap();
        let mut manifest = SelectionManifest::default();
        let decoder = manifest
            .layout
            .groups
            .iter()
            .position(|group| group.name == crate::selected_layout::DECODER_GROUP)
            .unwrap();
        manifest.layout.groups[decoder]
            .items
            .push(crate::selected_layout::DECRYPT_NAME_INDEX.into());
        manifest.layout.groups[decoder].items.push("ORPHAN".into());

        save_manifest(&path, &manifest).unwrap();
        assert_eq!(load_manifest(&path).unwrap(), manifest);
        assert!(validate_manifest_for_generation(&manifest).is_err());

        manifest.layout.groups[decoder].items.remove(2);
        assert!(
            validate_manifest_for_generation(&manifest)
                .unwrap_err()
                .to_string()
                .contains("orphaned")
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn toml_selection_manifests_are_not_supported() {
        let root = std::env::temp_dir().join(format!(
            "offset_manifest_toml_rejection_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("selection.yaml");
        std::fs::write(
            &path,
            "schema_version=11\nprofile='first_milestone'\nreflection=[]\n",
        )
        .unwrap();
        let error = load_manifest(&path).unwrap_err();
        assert!(
            error.to_string().contains("parse YAML selection manifest"),
            "{error:#}"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn noncurrent_yaml_schemas_are_rejected_without_compatibility() {
        for legacy_schema in [4, 5, 7, 8, 10] {
            let root = std::env::temp_dir().join(format!(
                "offset_manifest_schema{legacy_schema}_{}_{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir_all(&root).unwrap();
            let path = root.join("selection.yaml");
            let legacy = reviewed_manifest(SelectionManifest {
                schema_version: legacy_schema,
                runtime_targets: [crate::runtime_selection::RuntimeDiscoveryTargetId::ActorList]
                    .into_iter()
                    .collect(),
                ..SelectionManifest::default()
            });
            std::fs::write(&path, serialize_manifest(&legacy).unwrap()).unwrap();

            let error = load_manifest(&path).unwrap_err();
            assert_eq!(
                error.to_string(),
                format!(
                    "unsupported selection manifest schema {legacy_schema} (expected {SELECTION_SCHEMA_VERSION}); create a schema-{SELECTION_SCHEMA_VERSION} YAML manifest"
                )
            );
            let _ = std::fs::remove_dir_all(root);
        }
    }

    #[test]
    fn relocated_exact_reflection_values_generate_without_numeric_acceptance() {
        let mut index = fixture();
        let manifest = reviewed_manifest(SelectionManifest {
            schema_version: SELECTION_SCHEMA_VERSION,
            profile: OutputProfile::FirstMilestone,
            reflection: vec![selection(
                "LOCATION_X",
                vec![
                    step("Engine", AggregateKind::Class, "Actor", "Location"),
                    step("Core", AggregateKind::Struct, "Vector", "X"),
                ],
            )],
            ..SelectionManifest::default()
        });
        assert_eq!(
            resolve_selection(&index, &manifest.reflection[0]).current_offset,
            Some(0x28)
        );
        index.packages.get_mut("Engine").unwrap().classes[0].properties[0].offset = 0x90;
        assert_eq!(
            resolve_selection(&index, &manifest.reflection[0]).current_offset,
            Some(0x98)
        );
        assert!(resolve_catalog(&index, &manifest).is_ok());
    }

    #[test]
    fn tarray_count_projection_tracks_the_exact_array_declaration_without_manifest_numbers() {
        let mut index = fixture();
        index
            .packages
            .entry("TslGame".into())
            .or_default()
            .classes
            .push(aggregate(
                "TslGame",
                AggregateKind::Class,
                "Inventory",
                vec![tarray_property("Items", 0x618)],
            ));
        let entry = ReflectionSelection {
            name: "INVENTORY_ITEM_COUNT".into(),
            bool_mask: None,
            selector: ReflectionSelector::TArrayMember {
                path: vec![step("TslGame", AggregateKind::Class, "Inventory", "Items")],
                member: TArrayMember::Count,
            },
        };
        let resolution = resolve_selection(&index, &entry);
        assert_eq!(resolution.status, SelectionStatus::New);
        assert_eq!(resolution.current_offset, Some(0x620));
        assert_eq!(resolution.component_offsets, vec![0x618, 0x8]);

        index.packages.get_mut("TslGame").unwrap().classes[0].properties[0].offset = 0x700;
        let relocated = resolve_selection(&index, &entry);
        assert_eq!(relocated.current_offset, Some(0x708));

        let mut wrong_kind = entry.clone();
        wrong_kind.selector = ReflectionSelector::TArrayMember {
            path: vec![step("Engine", AggregateKind::Class, "Actor", "Owner")],
            member: TArrayMember::Count,
        };
        let rejected = resolve_selection(&index, &wrong_kind);
        assert_eq!(rejected.status, SelectionStatus::Invalid);
        assert!(rejected.reason.unwrap().contains("TArray"));

        let mut invalid_mask = entry;
        invalid_mask.bool_mask = Some("INVENTORY_ITEM_COUNT_MASK".into());
        let manifest = SelectionManifest {
            reflection: vec![invalid_mask],
            ..SelectionManifest::default()
        };
        assert!(
            validate_manifest(&manifest)
                .unwrap_err()
                .to_string()
                .contains("cannot publish a packed-bool mask")
        );
    }

    #[test]
    fn aggregate_identity_selection_is_exact_and_non_emitting() {
        let mut index = fixture();
        index
            .packages
            .entry("TslGame".into())
            .or_default()
            .classes
            .push(aggregate(
                "TslGame",
                AggregateKind::Class,
                "TslMortarPawn",
                Vec::new(),
            ));
        let manifest = SelectionManifest {
            aggregate_identities: vec![ReflectedAggregateSelection {
                name: "MORTAR_PAWN".into(),
                selector: AggregateIdentity {
                    package: "TslGame".into(),
                    owner_kind: AggregateKind::Class,
                    owner: "TslMortarPawn".into(),
                },
            }],
            ..SelectionManifest::default()
        };

        validate_manifest(&manifest).unwrap();
        validate_aggregate_identities(&index, &manifest).unwrap();
        assert!(
            !manifest
                .planned_output_symbols()
                .unwrap()
                .contains("MORTAR_PAWN")
        );

        let mut missing = manifest.clone();
        missing.aggregate_identities[0].selector.owner = "MissingMortarPawn".into();
        let error = validate_aggregate_identities(&index, &missing).unwrap_err();
        assert!(error.to_string().contains("MissingMortarPawn"));
    }

    #[test]
    fn duplicate_exact_declarations_are_ambiguous_even_when_numbers_match() {
        let mut index = fixture();
        let duplicate = index.packages["Engine"].classes[0].properties[0].clone();
        index.packages.get_mut("Engine").unwrap().classes[0]
            .properties
            .push(duplicate);
        index.verify().unwrap();
        let entry = selection(
            "LOCATION",
            vec![step("Engine", AggregateKind::Class, "Actor", "Location")],
        );
        let resolution = resolve_selection(&index, &entry);
        assert_eq!(resolution.status, SelectionStatus::Ambiguous);
        assert!(
            resolve_catalog(
                &index,
                &reviewed_manifest(SelectionManifest {
                    schema_version: SELECTION_SCHEMA_VERSION,
                    profile: OutputProfile::FirstMilestone,
                    reflection: vec![entry],
                    ..SelectionManifest::default()
                })
            )
            .is_err()
        );
    }

    #[test]
    fn semantic_alias_framework_is_typed_and_fails_closed_without_runtime_validator() {
        let entry = ReflectionSelection {
            name: "VELOCITY_ALIAS".into(),
            bool_mask: None,
            selector: ReflectionSelector::SemanticAlias {
                selector: SemanticAliasSelector {
                    owner: AggregateIdentity {
                        package: "Engine".into(),
                        owner_kind: AggregateKind::Class,
                        owner: "SceneComponent".into(),
                    },
                    reflected_type: TypePredicate::CppType {
                        exact: "FVector".into(),
                    },
                    size: Some(12),
                    required_flags: 0,
                    neighborhood: vec![],
                    runtime_validator: RuntimeInvariantId::TemporalVelocity,
                },
            },
        };
        let resolution = resolve_selection(&fixture(), &entry);
        assert_eq!(resolution.status, SelectionStatus::Unsupported);
        assert!(resolution.reason.unwrap().contains("fail closed"));
    }

    #[test]
    fn stale_build_capture_and_ambiguous_required_discoveries_preserve_old_artifacts() {
        let manifest = SelectionManifest::default();
        let root = std::env::temp_dir().join(format!(
            "offset_generator_preserve_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let output = root.join("offsets.rs");
        let provenance = provenance_path_for(&output);
        std::fs::write(&output, b"old rust\n").unwrap();
        std::fs::write(&provenance, b"old provenance\n").unwrap();

        let mut stale = fixture();
        match &mut stale.bootstrap_discoveries[0] {
            BootstrapDiscoveryRecord::Decrypt(record) => {
                record.capture_id = CaptureId::new("stale").unwrap()
            }
            _ => unreachable!(),
        }
        assert!(generate_artifacts(&stale, &manifest, &output).is_err());
        assert_eq!(std::fs::read(&output).unwrap(), b"old rust\n");
        assert_eq!(std::fs::read(&provenance).unwrap(), b"old provenance\n");

        let mut ambiguous = fixture();
        ambiguous.runtime_discoveries[0].outcome = DiscoveryOutcome::Ambiguous {
            diagnostic: "two live worlds survived".into(),
        };
        ambiguous.runtime_discoveries[0].accounting = CandidateAccounting {
            examined: 2,
            viable: 2,
            accepted: 0,
        };
        assert!(generate_artifacts(&ambiguous, &manifest, &output).is_err());
        assert_eq!(std::fs::read(&output).unwrap(), b"old rust\n");
        assert_eq!(std::fs::read(&provenance).unwrap(), b"old provenance\n");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn failed_interactive_generation_still_preserves_the_manifest_draft() {
        let root = std::env::temp_dir().join(format!(
            "offset_generator_draft_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let manifest_path = root.join("selections.yaml");
        let output = root.join("offsets.rs");
        std::fs::write(&output, b"old rust\n").unwrap();
        let manifest = reviewed_manifest(SelectionManifest {
            schema_version: SELECTION_SCHEMA_VERSION,
            profile: OutputProfile::FirstMilestone,
            reflection: vec![selection(
                "MISSING_FIELD",
                vec![step(
                    "Engine",
                    AggregateKind::Class,
                    "Actor",
                    "DoesNotExist",
                )],
            )],
            ..SelectionManifest::default()
        });

        assert!(save_and_generate(&fixture(), &manifest, &manifest_path, &output).is_err());
        assert_eq!(load_manifest(&manifest_path).unwrap(), manifest);
        assert_eq!(std::fs::read(&output).unwrap(), b"old rust\n");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn catalog_and_rust_have_exact_name_value_bijection_and_fixed_labels() {
        let manifest = reviewed_manifest(SelectionManifest {
            schema_version: SELECTION_SCHEMA_VERSION,
            profile: OutputProfile::FirstMilestone,
            reflection: vec![selection(
                "LOCATION_X",
                vec![
                    step("Engine", AggregateKind::Class, "Actor", "Location"),
                    step("Core", AggregateKind::Struct, "Vector", "X"),
                ],
            )],
            ..SelectionManifest::default()
        });
        let catalog = resolve_catalog(&fixture(), &manifest).unwrap();
        let json = render_provenance_json(&catalog).unwrap();
        let decoded: GeneratedOffsetCatalog = serde_json::from_slice(&json).unwrap();
        assert_eq!(decoded, catalog);
        let rust = render_rust(&catalog).unwrap();
        assert_eq!(
            rust.lines()
                .filter(|line| line.starts_with("pub const "))
                .count(),
            catalog.constants.len()
        );
        for constant in &catalog.constants {
            assert_eq!(
                rust.matches(&format!("pub const {}:", constant.name))
                    .count(),
                1
            );
        }
        for line in rust.lines().filter(|line| line.starts_with("pub const ")) {
            assert!(
                line.contains("// GObjects reflection:")
                    || line.contains("// Runtime semantic discovery:")
                    || line.contains("// Bootstrap semantic discovery:")
            );
            let lower = line.to_ascii_lowercase();
            assert!(!lower.contains("build-verified:"));
            assert!(!lower.contains("manual:"));
            assert!(!lower.contains("aob:"));
        }
    }

    #[test]
    fn rendered_fname_decoders_compile_and_preserve_exact_wrapping_bitmix_semantics() {
        fn decode(program: WordDecoder32, raw: u32) -> u32 {
            let value = raw ^ program.xor_key;
            let mixed = value.rotate_right(program.rotate_right)
                ^ ((value.wrapping_shl(program.shift_left) & program.left_mask)
                    | (value.wrapping_shr(program.shift_right) & program.right_mask));
            mixed ^ program.final_xor
        }

        let catalog = resolve_catalog(&fixture(), &SelectionManifest::default()).unwrap();
        let rendered = render_rust(&catalog).unwrap();
        assert!(rendered.contains("input Index at OBJECT_ID member"));
        assert!(rendered.contains("input Number at the accepted FName-number member"));
        assert!(!rendered.contains("OBJECT_ID_2"));

        let root = std::env::temp_dir().join(format!(
            "dumper_generated_decoder_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let source = root.join("generated.rs");
        let executable = root.join("generated-decoder-test.exe");
        let index = catalog
            .functions
            .iter()
            .find(|function| function.input_role == FNameDecoderRole::Index)
            .unwrap();
        let number = catalog
            .functions
            .iter()
            .find(|function| function.input_role == FNameDecoderRole::Number)
            .unwrap();
        let samples = [0, 1, 0x0102_0304, 0x89AB_CDEF, u32::MAX];
        let assertions = samples
            .iter()
            .map(|raw| {
                format!(
                    "assert_eq!(DecryptNameIndex(0x{raw:08X}), 0x{:08X}); assert_eq!(DecryptNameNumber(0x{raw:08X}), 0x{:08X});",
                    decode(index.program, *raw),
                    decode(number.program, *raw),
                )
            })
            .collect::<String>();
        std::fs::write(
            &source,
            format!("{rendered}\nfn main() {{ {assertions} }}\n"),
        )
        .unwrap();
        let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
        let compilation = std::process::Command::new(rustc)
            .arg(&source)
            .arg("-o")
            .arg(&executable)
            .output()
            .expect("run rustc for rendered decoder contract");
        assert!(
            compilation.status.success(),
            "generated decoder artifact did not compile: {}",
            String::from_utf8_lossy(&compilation.stderr)
        );
        let run = std::process::Command::new(&executable)
            .output()
            .expect("run rendered decoder artifact");
        assert!(
            run.status.success(),
            "rendered decoder artifact rejected accepted samples: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn actor_array_path_generates_separate_pointer_and_array_components() {
        let catalog = resolve_catalog(&fixture(), &SelectionManifest::default()).unwrap();
        let values = catalog
            .constants
            .iter()
            .filter_map(|constant| match constant.value {
                GeneratedValue::U64(value) => Some((constant.name.as_str(), value)),
                GeneratedValue::Bool(_) => None,
            })
            .collect::<BTreeMap<_, _>>();

        assert_eq!(values["ACTOR_CONTAINER"], 0x80);
        assert_eq!(values["ACTORS_ARRAY"], 0x20);
        assert_eq!(values["ACTORS_ARRAY_DATA"], 0);
        assert_eq!(values["ACTORS_ARRAY_COUNT"], 8);
        assert_eq!(values["ACTORS_ARRAY_CAPACITY"], 12);
        assert_ne!(values["ACTORS_ARRAY"], 0xA0);
    }

    #[test]
    fn generated_offsets_are_rustfmt_clean_and_provenance_json_is_pretty() {
        let root = std::env::temp_dir().join(format!(
            "offset_generator_format_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let output = root.join("offsets.rs");
        let snapshot = fixture();
        let manifest = SelectionManifest::default();
        let catalog = resolve_catalog(&snapshot, &manifest).unwrap();

        let provenance_path = generate_artifacts(&snapshot, &manifest, &output).unwrap();
        let rust = std::fs::read(&output).unwrap();
        assert_eq!(
            crate::generated_format::format_rust(&rust).unwrap(),
            rust,
            "published Rust must already be rustfmt-clean"
        );

        let provenance = std::fs::read(&provenance_path).unwrap();
        assert_eq!(provenance, render_provenance_json(&catalog).unwrap());
        assert!(
            String::from_utf8_lossy(&provenance).contains("\n  \"schema_version\""),
            "published provenance must use pretty JSON indentation"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn second_artifact_failure_rolls_back_rust() {
        let root = std::env::temp_dir().join(format!(
            "offset_generator_rollback_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let output = root.join("offsets.rs");
        let provenance = provenance_path_for(&output);
        std::fs::write(&output, b"old rust\n").unwrap();
        std::fs::create_dir_all(&provenance).unwrap();

        assert!(generate_artifacts(&fixture(), &SelectionManifest::default(), &output).is_err());
        assert_eq!(std::fs::read(&output).unwrap(), b"old rust\n");
        assert!(provenance.is_dir());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn runtime_review_pair_validates_first_and_rolls_back_the_index_on_manifest_failure() {
        let root = std::env::temp_dir().join(format!(
            "runtime_review_pair_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let index_path = root.join("sdk-index.json");
        let manifest_path = root.join("manifest.yaml");
        let mut accepted = fixture();
        accepted.runtime_request =
            crate::runtime_selection::RuntimeDiscoveryRequest::all_supported();
        for discovery in crate::runtime_selection::RuntimeDiscoveryTargetId::ALL
            .into_iter()
            .flat_map(crate::runtime_selection::RuntimeDiscoveryTargetId::required_discoveries)
            .copied()
            .collect::<BTreeSet<_>>()
        {
            if accepted
                .runtime_discoveries
                .iter()
                .all(|record| record.id != discovery)
            {
                accepted.runtime_discoveries.push(
                    crate::capture_profile::unsupported_optional_record(
                        discovery,
                        accepted.provenance.build.clone(),
                        accepted.provenance.capture_id.clone(),
                        "runtime review pair fixture omission",
                    ),
                );
            }
        }
        accepted.bind_runtime_refresh_epoch(
            accepted
                .runtime_refresh_id
                .clone()
                .expect("fixture has a refresh identity"),
        );
        accepted.runtime_target_outcomes = crate::live_capture::build_target_outcomes(&accepted);
        accepted.verify_eager_runtime_accounting().unwrap();
        let manifest = SelectionManifest::default();
        save_runtime_review_pair(&index_path, &accepted, &manifest_path, &manifest).unwrap();
        let loaded = SdkSnapshot::load(&index_path).unwrap();
        assert_eq!(loaded.provenance, accepted.provenance);
        assert_eq!(loaded.runtime_refresh_id, accepted.runtime_refresh_id);
        assert_eq!(loaded.runtime_request, accepted.runtime_request);
        assert_eq!(
            loaded.runtime_target_outcomes,
            accepted.runtime_target_outcomes
        );
        assert_eq!(load_manifest(&manifest_path).unwrap(), manifest);

        let prior_index = std::fs::read(&index_path).unwrap();
        let mut invalid = accepted.clone();
        invalid.runtime_refresh_id = None;
        assert!(
            save_runtime_review_pair(&index_path, &invalid, &manifest_path, &manifest).is_err()
        );
        assert_eq!(std::fs::read(&index_path).unwrap(), prior_index);

        std::fs::remove_file(&manifest_path).unwrap();
        std::fs::create_dir(&manifest_path).unwrap();
        let mut next = accepted;
        next.bind_runtime_refresh_epoch(
            crate::sdk_snapshot::RuntimeRefreshId::new("runtime-refresh-pair-next").unwrap(),
        );
        assert!(save_runtime_review_pair(&index_path, &next, &manifest_path, &manifest).is_err());
        assert_eq!(std::fs::read(&index_path).unwrap(), prior_index);
        assert!(manifest_path.is_dir());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn aliases_are_validated_and_suggested_without_silent_deduplication() {
        assert!(validate_alias("ROOT_COMPONENT").is_ok());
        assert!(validate_alias("root").is_err());
        assert_eq!(suggested_alias("RootComponent"), "ROOT_COMPONENT");
        assert_eq!(suggested_alias("bIsAlive"), "B_IS_ALIVE");
    }
}
