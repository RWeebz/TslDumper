use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Schema 18 makes registry roles/layouts, coordinate kinds, probe scope, and
/// complete-walk accounting explicit. Earlier schemas cannot express those
/// independent dimensions and are never promoted by inference.
pub const SDK_INDEX_SCHEMA_VERSION: u32 = 19;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SdkLoadStage {
    Reading,
    Deserializing,
    Normalizing,
    Verifying,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildIdentity {
    pub game_version: String,
    pub module: crate::engine::ModuleIdentity,
}

impl BuildIdentity {
    fn validate(&self) -> anyhow::Result<()> {
        if self.game_version.trim().is_empty()
            || self.module.timestamp == 0
            || self.module.image_size == 0
        {
            anyhow::bail!("SDK index build identity is incomplete");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CaptureId(String);

impl CaptureId {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn new(value: impl Into<String>) -> anyhow::Result<Self> {
        let value = value.into();
        if value.trim().is_empty() {
            anyhow::bail!("capture ID cannot be empty");
        }
        Ok(Self(value))
    }

    pub fn for_current_invocation() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        Self(format!("capture-{}-{nanos}", std::process::id()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn validate(&self) -> anyhow::Result<()> {
        if self.0.trim().is_empty() {
            anyhow::bail!("SDK index capture ID is empty");
        }
        Ok(())
    }
}

impl Default for CaptureId {
    fn default() -> Self {
        Self("unbound".into())
    }
}

/// Identifies one complete Runtime Catalog Refresh attempt within a root SDK
/// capture. Unlike [`CaptureId`], this identity changes on every refresh and
/// binds the complete runtime outcome epoch that replaces prior runtime data.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RuntimeRefreshId(String);

impl RuntimeRefreshId {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn new(value: impl Into<String>) -> anyhow::Result<Self> {
        let value = value.into();
        if value.trim().is_empty() {
            anyhow::bail!("runtime refresh ID cannot be empty");
        }
        Ok(Self(value))
    }

    pub fn for_current_attempt() -> Self {
        static ATTEMPT_SEQUENCE: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(1);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let sequence = ATTEMPT_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Self(format!(
            "runtime-refresh-{}-{nanos}-{sequence}",
            std::process::id()
        ))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn validate(&self) -> anyhow::Result<()> {
        if self.0.trim().is_empty() {
            anyhow::bail!("SDK index runtime refresh ID is empty");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscoveryStatus {
    Unique,
    Missing,
    Ambiguous,
    Unsupported,
    ReadFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CandidateAccounting {
    pub examined: u32,
    pub viable: u32,
    pub accepted: u32,
}

/// The base against which a detached numeric location is interpreted.
///
/// `StorageRva` is deliberately distinct from a general `ModuleRva`: it names
/// a module-resident cell whose contents still require Pointer Decoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoordinateKind {
    ModuleRva,
    StorageRva,
    MemberOffset,
}

/// A module-relative coordinate that names a storage cell, not its contents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StorageRva(u32);

impl StorageRva {
    pub fn new(value: u32) -> Self {
        Self(value)
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

/// An invocation-local absolute pointer. This type intentionally has no Serde
/// implementation so it cannot become detached authority accidentally.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LiveAddress(u64);

impl LiveAddress {
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegistryRole {
    #[serde(rename = "gnames")]
    GNames,
    #[serde(rename = "gobjects")]
    GObjects,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NameRegistryLayout {
    ChunkedNameEntryArray,
    /// Reserved for a future adapter that proves FNamePool block grammar.
    /// It is a known layout name, not an alias for the current target.
    FNamePool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectRegistryInstance {
    #[serde(rename = "gu_object_array")]
    GUObjectArray,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectRegistryLayout {
    #[serde(rename = "fu_object_array")]
    FUObjectArray,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectRegistryItemLayout {
    #[serde(rename = "fu_object_item")]
    FUObjectItem,
}

/// Bootstrap registry validation is a bounded probe and never substitutes for
/// the later complete, accounted registry walk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegistryValidationScope {
    Probe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegistryTraversalCompleteness {
    Probe,
    CompleteWalk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegistryWalkAccounting {
    pub reported: u32,
    pub accounted: u32,
    pub accepted: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegistryWalkRecord {
    pub role: RegistryRole,
    pub completeness: RegistryTraversalCompleteness,
    pub accounting: RegistryWalkAccounting,
}

impl CandidateAccounting {
    pub(crate) fn validate(self, status: DiscoveryStatus, label: &str) -> anyhow::Result<()> {
        if self.viable > self.examined || self.accepted > self.viable {
            anyhow::bail!(
                "{label} candidate accounting is inconsistent: examined={}, viable={}, accepted={}",
                self.examined,
                self.viable,
                self.accepted
            );
        }
        match status {
            DiscoveryStatus::Unique if self.viable != 1 || self.accepted != 1 => {
                anyhow::bail!(
                    "{label} unique outcome requires exactly one viable and accepted candidate"
                );
            }
            DiscoveryStatus::Missing if self.viable != 0 || self.accepted != 0 => {
                anyhow::bail!("{label} missing outcome must have no viable or accepted candidate");
            }
            DiscoveryStatus::Ambiguous if self.viable < 2 || self.accepted != 0 => {
                anyhow::bail!(
                    "{label} ambiguous outcome requires at least two viable and no accepted candidates"
                );
            }
            DiscoveryStatus::Unsupported | DiscoveryStatus::ReadFailed if self.accepted != 0 => {
                anyhow::bail!("{label} unresolved outcome cannot accept a candidate");
            }
            _ => {}
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SemanticAnchor {
    ExactObjectName {
        full_name: String,
    },
    ExactClassName {
        full_name: String,
    },
    PatternCandidate {
        pattern_id: String,
        raw_match_count: u32,
        decoded_target_count: u32,
    },
    NameRegistryAnchors {
        names: Vec<String>,
    },
    SlotIndexAgreement,
    MetaclassClosure,
    AcyclicOuterChain,
    AggregateGraphConsistency,
    PropertyBoundaryConsistency,
    RuntimeOwnershipChain {
        description: String,
    },
    RuntimeValueInvariant {
        description: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationPredicate {
    CanonicalPointer,
    BoundedCount,
    CandidateExecutableStructure,
    ChildProcessCompleted,
    CrossCandidateConsistency,
    NameAnchorCoverage,
    SlotMatchesInternalIndex,
    ClassClosure,
    OuterChainAcyclic,
    LinkedListAcyclic,
    PropertyInsideAggregate,
    ExactClassMembership,
    TransformTranslationAgreement,
    TemporalAgreement,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValidationEvidence {
    pub predicate: ValidationPredicate,
    pub sample_count: u32,
    pub passed_count: u32,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BootstrapDiscoveryId {
    Decrypt,
    GNames,
    GObjects,
    UObjectLayout,
    ReflectionLayout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeOffsetId {
    GWorld,
    ActorsArray,
    ActorsForGc,
    GameInstance,
    LocalPlayers,
    PlayerController,
    AcknowledgedPawn,
    ControllerPawn,
    PlayerCameraManager,
    RootComponent,
    ComponentToWorld,
    RootComponentTranslation,
    ComponentVelocity,
    BoneArray,
    TrajectoryGravityZ,
    WeaponPrivateField,
    ActiveScopeSide,
    TimeSeconds,
    ProjectileExplodeState,
    MortarRotation,
    MortarEntity,
    ItemDefinition,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "identity",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum DiscoveryReference {
    Bootstrap(BootstrapDiscoveryId),
    Runtime(RuntimeOffsetId),
    ExactDeclaration(SdkSelector),
}

/// Invocation-only diagnostic evidence for one bounded memory candidate.
/// These values may contain ASLR-dependent addresses and therefore travel
/// alongside the in-memory publication result rather than entering the SDK
/// index or authoritative offsets provenance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryDebugCandidate {
    pub discovery: DiscoveryReference,
    pub candidate_index: u32,
    pub storage_rva: Option<u32>,
    pub steps: Vec<DiscoveryDebugPointerStep>,
    pub accepted: bool,
    pub rejection_predicates: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryDebugPointerStep {
    pub label: String,
    pub member_offset: Option<u32>,
    pub raw_values: Vec<u64>,
    pub raw_decoded_values: Vec<u64>,
    pub xe_decoded_values: Vec<u64>,
    pub selected_recipe: Option<RuntimePointerRecipe>,
    pub selected_values: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiscoveryDependency {
    pub discovery: DiscoveryReference,
    pub build: BuildIdentity,
    pub capture_id: CaptureId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "status",
    content = "detail",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum DiscoveryOutcome<T> {
    Unique { value: T },
    Missing { diagnostic: String },
    Ambiguous { diagnostic: String },
    Unsupported { diagnostic: String },
    ReadFailed { diagnostic: String },
}

impl<T> DiscoveryOutcome<T> {
    pub fn status(&self) -> DiscoveryStatus {
        match self {
            Self::Unique { .. } => DiscoveryStatus::Unique,
            Self::Missing { .. } => DiscoveryStatus::Missing,
            Self::Ambiguous { .. } => DiscoveryStatus::Ambiguous,
            Self::Unsupported { .. } => DiscoveryStatus::Unsupported,
            Self::ReadFailed { .. } => DiscoveryStatus::ReadFailed,
        }
    }

    pub fn value(&self) -> Option<&T> {
        match self {
            Self::Unique { value } => Some(value),
            _ => None,
        }
    }

    fn diagnostic(&self) -> Option<&str> {
        match self {
            Self::Unique { .. } => None,
            Self::Missing { diagnostic }
            | Self::Ambiguous { diagnostic }
            | Self::Unsupported { diagnostic }
            | Self::ReadFailed { diagnostic } => Some(diagnostic),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecryptValue {
    pub storage_coordinate: CoordinateKind,
    pub routine_storage_rva: u32,
    #[serde(default)]
    pub routine_storage_aliases: Vec<u32>,
    pub keyed_storage_rva: u32,
    pub secondary_keyed_storage_rva: u32,
    #[serde(default)]
    pub keyed_storage_pair_aliases: Vec<[u32; 2]>,
    pub executable_extent: u32,
    pub supports_primary_keyed: bool,
    pub supports_secondary_keyed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GNamesValue {
    pub registry_role: RegistryRole,
    pub registry_layout: NameRegistryLayout,
    pub validation_scope: RegistryValidationScope,
    pub storage_coordinate: CoordinateKind,
    pub storage_rva: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inner_storage_rva: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inner_resume_operation: Option<u32>,
    pub pointer_read_offset: u32,
    pub chunk_size: u32,
    pub element_count_offset: u32,
    pub chunk_count_offset: u32,
    pub count_width: u8,
    pub counts_encrypted: bool,
    pub chunks_xe_key: Option<crate::engine::GNamesXeKey>,
    pub element_count_xe_key: Option<crate::engine::GNamesXeKey>,
    pub chunk_count_xe_key: Option<crate::engine::GNamesXeKey>,
    pub entry_header_xe_key: Option<crate::engine::GNamesXeKey>,
    pub root_pointer_dereferences: u8,
    pub root_xe_steps: Vec<crate::engine::GNamesXeStep>,
    pub root_steps: Vec<crate::engine::GNamesRootStep>,
    pub entry_xe_keys: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GObjectsValue {
    pub registry_role: RegistryRole,
    pub registry_instance: ObjectRegistryInstance,
    pub registry_layout: ObjectRegistryLayout,
    pub validation_scope: RegistryValidationScope,
    pub storage_coordinate: CoordinateKind,
    pub array_storage_rva: u32,
    pub count_delta: i32,
    pub array_pointer: PointerDecodingValue,
    pub item_layout: GObjectsItemLayoutValue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PointerDecodingValue {
    Raw,
    Xe {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key: Option<u32>,
        secondary: bool,
    },
}

impl From<crate::engine::PointerDecoding> for PointerDecodingValue {
    fn from(value: crate::engine::PointerDecoding) -> Self {
        match value {
            crate::engine::PointerDecoding::Raw => Self::Raw,
            crate::engine::PointerDecoding::Xe { key, secondary } => Self::Xe { key, secondary },
        }
    }
}

impl From<PointerDecodingValue> for crate::engine::PointerDecoding {
    fn from(value: PointerDecodingValue) -> Self {
        match value {
            PointerDecodingValue::Raw => Self::Raw,
            PointerDecodingValue::Xe { key, secondary } => Self::Xe { key, secondary },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GObjectsSlotIdentityValue {
    pub member_offset: u32,
    pub width: crate::engine::SlotIdentityWidth,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GObjectsItemLayoutValue {
    pub concrete_layout: ObjectRegistryItemLayout,
    pub member_coordinate: CoordinateKind,
    pub stride: u32,
    pub object_pointer_offset: u32,
    pub object_pointer: PointerDecodingValue,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot_identity: Option<GObjectsSlotIdentityValue>,
}

impl GObjectsItemLayoutValue {
    pub fn runtime(&self) -> crate::engine::GObjectsItemLayout {
        crate::engine::GObjectsItemLayout {
            stride: u64::from(self.stride),
            object_pointer_offset: u64::from(self.object_pointer_offset),
            object_pointer: self.object_pointer.into(),
            slot_identity: self
                .slot_identity
                .map(|identity| crate::engine::GObjectsSlotIdentity {
                    member_offset: u64::from(identity.member_offset),
                    width: identity.width,
                }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WordDecoder32 {
    pub xor_key: u32,
    pub rotate_right: u32,
    pub shift_left: u32,
    pub left_mask: u32,
    pub shift_right: u32,
    pub right_mask: u32,
    pub final_xor: u32,
}

impl From<crate::engine::BitMix32> for WordDecoder32 {
    fn from(value: crate::engine::BitMix32) -> Self {
        Self {
            xor_key: value.xor_key,
            rotate_right: value.rotate_right,
            shift_left: value.shift_left,
            left_mask: value.left_mask,
            shift_right: value.shift_right,
            right_mask: value.right_mask,
            final_xor: value.final_xor,
        }
    }
}

impl From<WordDecoder32> for crate::engine::BitMix32 {
    fn from(value: WordDecoder32) -> Self {
        Self {
            xor_key: value.xor_key,
            rotate_right: value.rotate_right,
            shift_left: value.shift_left,
            left_mask: value.left_mask,
            shift_right: value.shift_right,
            right_mask: value.right_mask,
            final_xor: value.final_xor,
        }
    }
}

/// A detached, reproducible 64-bit UObject pointer decoder.  Pointer decoder
/// programs are part of the evidence that authorizes a GObjects walk; storing
/// only their resulting invocation-local pointers would be circular.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WordDecoder64 {
    pub xor_key: u64,
    pub rotate_right: u32,
    pub shift_left: u32,
    pub left_mask: u64,
    pub shift_right: u32,
    pub right_mask: u64,
    pub final_xor: u64,
}

impl From<crate::engine::BitMix64> for WordDecoder64 {
    fn from(value: crate::engine::BitMix64) -> Self {
        Self {
            xor_key: value.xor_key,
            rotate_right: value.rotate_right,
            shift_left: value.shift_left,
            left_mask: value.left_mask,
            shift_right: value.shift_right,
            right_mask: value.right_mask,
            final_xor: value.final_xor,
        }
    }
}

impl From<WordDecoder64> for crate::engine::BitMix64 {
    fn from(value: WordDecoder64) -> Self {
        Self {
            xor_key: value.xor_key,
            rotate_right: value.rotate_right,
            shift_left: value.shift_left,
            left_mask: value.left_mask,
            shift_right: value.shift_right,
            right_mask: value.right_mask,
            final_xor: value.final_xor,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UObjectLayoutValue {
    pub member_coordinate: CoordinateKind,
    pub object_size: u32,
    pub internal_index_offset: u32,
    pub class_offset: u32,
    pub name_index_offset: u32,
    pub name_number_offset: u32,
    pub outer_offset: u32,
    pub name_index_high: bool,
    pub secondary_name_enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internal_index_decoder: Option<WordDecoder32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_index_decoder: Option<WordDecoder32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_number_decoder: Option<WordDecoder32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class_decoder: Option<WordDecoder64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outer_decoder: Option<WordDecoder64>,
}

impl UObjectLayoutValue {
    /// Reconstruct only the persisted UObject transforms. Field displacements
    /// are deliberately kept separate from reflection layout discovery.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn transforms(&self) -> crate::engine::UObjectTransforms {
        crate::engine::UObjectTransforms {
            internal_index: self.internal_index_decoder.map(Into::into),
            name_low: if self.name_index_high {
                self.name_number_decoder.map(Into::into)
            } else {
                self.name_index_decoder.map(Into::into)
            },
            name_high: if self.name_index_high {
                self.name_index_decoder.map(Into::into)
            } else {
                self.name_number_decoder.map(Into::into)
            },
            name_index_high: self.name_index_high,
            name_secondary_index: self.secondary_name_enabled,
            class: self.class_decoder.map(Into::into),
            outer: self.outer_decoder.map(Into::into),
            ..crate::engine::UObjectTransforms::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReflectionLayoutValue {
    pub member_coordinate: CoordinateKind,
    /// The accepted representation for reflection declaration nodes.  This is
    /// evidence, not an engine-version assumption: native field nodes are
    /// deliberately not required to be present in the retained GObjects view.
    pub abi: ReflectionAbi,
    pub ufield_next: u32,
    pub ustruct_children: u32,
    pub ustruct_child_properties: u32,
    pub ustruct_properties_size: u32,
    pub ustruct_min_alignment: u32,
    pub ustruct_super: u32,
    pub uproperty_array_dim: u32,
    pub uproperty_element_size: u32,
    pub uproperty_flags: u32,
    pub property_offset_storage: u32,
    pub property_offset_encoding: crate::engine::PropertyOffsetEncoding,
    pub uproperty_type_data: u32,
    pub uproperty_type_data_2: u32,
    pub bool_byte_offset: u32,
    pub bool_byte_mask: u32,
    pub bool_field_mask: u32,
    pub uenum_names: u32,
    pub uenum_name_index: u32,
    pub ufunction_flags: u32,
}

/// Closed reflection-node ownership models supported by declaration capture.
/// A current capture must select one explicitly; a stock UObject layout is
/// never inferred from the game version alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReflectionAbi {
    UObjectBacked,
    NativeField,
    CompatibilityMirror,
    Hybrid,
}

impl ReflectionLayoutValue {
    #[allow(dead_code)]
    pub fn apply_to_uobject(&self, uobject: &UObjectLayoutValue) -> crate::engine::Ue4Layout {
        crate::engine::Ue4Layout {
            gnames_chunks: 0,
            uobject_size: uobject.object_size as usize,
            uobject_internal_index: uobject.internal_index_offset.into(),
            uobject_class: uobject.class_offset.into(),
            uobject_name_number: uobject.name_number_offset.into(),
            uobject_name_index: uobject.name_index_offset.into(),
            uobject_outer: uobject.outer_offset.into(),
            uobject_decrypt: uobject.transforms(),
            ufield_next: self.ufield_next.into(),
            ustruct_children: self.ustruct_children.into(),
            ustruct_child_properties: self.ustruct_child_properties.into(),
            ustruct_properties_size: self.ustruct_properties_size.into(),
            ustruct_min_alignment: self.ustruct_min_alignment.into(),
            ustruct_super: self.ustruct_super.into(),
            uproperty_array_dim: self.uproperty_array_dim.into(),
            uproperty_element_size: self.uproperty_element_size.into(),
            uproperty_flags: self.uproperty_flags.into(),
            uproperty_offset: self.property_offset_storage.into(),
            uproperty_offset_encoding: self.property_offset_encoding,
            uproperty_type_data: self.uproperty_type_data.into(),
            uproperty_type_data_2: self.uproperty_type_data_2.into(),
            bool_byte_offset: self.bool_byte_offset.into(),
            bool_byte_mask: self.bool_byte_mask.into(),
            bool_field_mask: self.bool_field_mask.into(),
            uenum_names: self.uenum_names.into(),
            uenum_name_index: self.uenum_name_index.into(),
            ufunction_flags: self.ufunction_flags.into(),
        }
    }
}

macro_rules! evidence_record {
    ($name:ident, $value:ty) => {
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            pub outcome: DiscoveryOutcome<$value>,
            pub build: BuildIdentity,
            pub capture_id: CaptureId,
            pub accounting: CandidateAccounting,
            pub anchors: Vec<SemanticAnchor>,
            pub validations: Vec<ValidationEvidence>,
            pub dependencies: Vec<DiscoveryDependency>,
        }
    };
}

evidence_record!(DecryptEvidence, DecryptValue);
evidence_record!(GNamesEvidence, GNamesValue);
evidence_record!(GObjectsEvidence, GObjectsValue);
evidence_record!(UObjectLayoutEvidence, UObjectLayoutValue);
evidence_record!(ReflectionLayoutEvidence, ReflectionLayoutValue);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "id",
    content = "evidence",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum BootstrapDiscoveryRecord {
    Decrypt(DecryptEvidence),
    GNames(GNamesEvidence),
    GObjects(GObjectsEvidence),
    UObjectLayout(UObjectLayoutEvidence),
    ReflectionLayout(ReflectionLayoutEvidence),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum RuntimeDiscoveryValue {
    StorageRva {
        rva: u32,
    },
    MemberOffset {
        offset: u32,
    },
    ArrayField {
        field_offset: u32,
        data_member_offset: u32,
        count_member_offset: u32,
        capacity_member_offset: u32,
    },
    /// A pointer-bearing Level member followed by a container-local TArray.
    /// The two offsets are intentionally separate: crossing the UObject
    /// reference is an address-space transition, not inline composition.
    ActorArrayPath {
        level_to_container_offset: u32,
        array_field_offset: u32,
        data_member_offset: u32,
        count_member_offset: u32,
        capacity_member_offset: u32,
    },
    TransformField {
        transform_offset: u32,
        translation_member_offset: u32,
    },
}

/// Semantic endpoints for a detached runtime path.  They name a live role, not
/// an address, so invocation-only object pointers can never leak into an SDK
/// index or generated artifact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimePathRole {
    Module,
    World,
    Level,
    GameInstance,
    LocalPlayers,
    LocalPlayer,
    PlayerController,
    AcknowledgedPawn,
    ControllerPawn,
    Pawn,
    PlayerCameraManager,
    NativeActorContainer,
    ActorArray,
    ActorGcArray,
    Actor,
    RootComponent,
    SceneComponent,
    ComponentTransform,
    RootComponentTranslation,
    ComponentVelocity,
    BoneArray,
    TrajectoryGravityZ,
    ProjectileExplodeState,
    ItemDefinition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum RuntimePathLocation {
    ModuleRva(u32),
    StorageRva(u32),
    MemberOffset(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimePointerRecipe {
    Raw,
    CurrentInvocationXe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeTransitionKind {
    ModuleStorage,
    UObject,
    NativeContainer,
    Inline,
    Pointer,
    Array,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeArrayOwner {
    UObject,
    NativeContainer,
    Inline,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeArrayGeometry {
    pub owner: RuntimeArrayOwner,
    pub field_offset: u32,
    pub data_member_offset: u32,
    pub count_member_offset: u32,
    pub capacity_member_offset: u32,
    #[serde(rename = "data_decoding")]
    pub data_recipe: RuntimePointerRecipe,
    #[serde(rename = "element_decoding")]
    pub element_recipe: RuntimePointerRecipe,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimePathEdge {
    pub source: RuntimePathRole,
    pub destination: RuntimePathRole,
    pub location: RuntimePathLocation,
    #[serde(rename = "pointer_decoding")]
    pub pointer_recipe: RuntimePointerRecipe,
    pub transition: RuntimeTransitionKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimePathRecipe {
    pub edges: Vec<RuntimePathEdge>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub array: Option<RuntimeArrayGeometry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimePathAlternative {
    pub discovery: RuntimeOffsetId,
    pub consumption_order: u8,
    pub path: RuntimePathRecipe,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "target", rename_all = "snake_case", deny_unknown_fields)]
pub enum RuntimeTargetRecipe {
    ActorList {
        path: RuntimePathRecipe,
    },
    ActorGcList {
        actor_list: RuntimePathRecipe,
        path: RuntimePathRecipe,
    },
    PlayerController {
        game_instance: RuntimePathRecipe,
        local_players: RuntimePathRecipe,
        player_controller: RuntimePathRecipe,
    },
    LocalPawn {
        game_instance: RuntimePathRecipe,
        local_players: RuntimePathRecipe,
        player_controller: RuntimePathRecipe,
        alternatives: Vec<RuntimePathAlternative>,
    },
    CameraManager {
        game_instance: RuntimePathRecipe,
        local_players: RuntimePathRecipe,
        player_controller: RuntimePathRecipe,
        path: RuntimePathRecipe,
    },
    RootComponent {
        actor_list: RuntimePathRecipe,
        path: RuntimePathRecipe,
    },
    ComponentTransform {
        actor_list: RuntimePathRecipe,
        component_to_world: RuntimePathRecipe,
        root_component_translation: RuntimePathRecipe,
    },
    ProjectileExplodeState {
        path: RuntimePathRecipe,
    },
    ItemDefinition {
        path: RuntimePathRecipe,
    },
}

impl RuntimeTargetRecipe {
    pub fn discovery_paths(&self) -> Vec<(RuntimeOffsetId, &RuntimePathRecipe)> {
        match self {
            Self::ActorList { path } => vec![(RuntimeOffsetId::ActorsArray, path)],
            Self::ActorGcList { actor_list, path } => vec![
                (RuntimeOffsetId::ActorsArray, actor_list),
                (RuntimeOffsetId::ActorsForGc, path),
            ],
            Self::PlayerController {
                game_instance,
                local_players,
                player_controller,
            } => vec![
                (RuntimeOffsetId::GameInstance, game_instance),
                (RuntimeOffsetId::LocalPlayers, local_players),
                (RuntimeOffsetId::PlayerController, player_controller),
            ],
            Self::LocalPawn {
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
            Self::CameraManager {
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
            Self::RootComponent { actor_list, path } => vec![
                (RuntimeOffsetId::ActorsArray, actor_list),
                (RuntimeOffsetId::RootComponent, path),
            ],
            Self::ComponentTransform {
                actor_list,
                component_to_world,
                root_component_translation,
            } => vec![
                (RuntimeOffsetId::ActorsArray, actor_list),
                (RuntimeOffsetId::ComponentToWorld, component_to_world),
                (
                    RuntimeOffsetId::RootComponentTranslation,
                    root_component_translation,
                ),
            ],
            Self::ProjectileExplodeState { path } => {
                vec![(RuntimeOffsetId::ProjectileExplodeState, path)]
            }
            Self::ItemDefinition { path } => {
                vec![(RuntimeOffsetId::ItemDefinition, path)]
            }
        }
    }

    pub fn validate_for(
        &self,
        target: crate::runtime_selection::RuntimeDiscoveryTargetId,
        build: &BuildIdentity,
    ) -> anyhow::Result<()> {
        use crate::runtime_selection::RuntimeDiscoveryTargetId;
        match (target, self) {
            (RuntimeDiscoveryTargetId::ActorList, Self::ActorList { path }) => {
                path.validate(RuntimeOffsetId::ActorsArray, build)?;
            }
            (RuntimeDiscoveryTargetId::ActorGcList, Self::ActorGcList { actor_list, path }) => {
                actor_list.validate(RuntimeOffsetId::ActorsArray, build)?;
                path.validate(RuntimeOffsetId::ActorsForGc, build)?;
            }
            (
                RuntimeDiscoveryTargetId::PlayerController,
                Self::PlayerController {
                    game_instance,
                    local_players,
                    player_controller,
                },
            ) => {
                game_instance.validate(RuntimeOffsetId::GameInstance, build)?;
                local_players.validate(RuntimeOffsetId::LocalPlayers, build)?;
                player_controller.validate(RuntimeOffsetId::PlayerController, build)?;
            }
            (
                RuntimeDiscoveryTargetId::LocalPawn,
                Self::LocalPawn {
                    game_instance,
                    local_players,
                    player_controller,
                    alternatives,
                },
            ) => {
                game_instance.validate(RuntimeOffsetId::GameInstance, build)?;
                local_players.validate(RuntimeOffsetId::LocalPlayers, build)?;
                player_controller.validate(RuntimeOffsetId::PlayerController, build)?;
                if alternatives.len() != 2
                    || alternatives[0].discovery != RuntimeOffsetId::AcknowledgedPawn
                    || alternatives[0].consumption_order != 0
                    || alternatives[1].discovery != RuntimeOffsetId::ControllerPawn
                    || alternatives[1].consumption_order != 1
                {
                    anyhow::bail!(
                        "Local Pawn target requires ordered, independently accepted AcknowledgedPawn and Controller Pawn alternatives"
                    );
                }
                for alternative in alternatives {
                    alternative.path.validate(alternative.discovery, build)?;
                }
            }
            (
                RuntimeDiscoveryTargetId::CameraManager,
                Self::CameraManager {
                    game_instance,
                    local_players,
                    player_controller,
                    path,
                },
            ) => {
                game_instance.validate(RuntimeOffsetId::GameInstance, build)?;
                local_players.validate(RuntimeOffsetId::LocalPlayers, build)?;
                player_controller.validate(RuntimeOffsetId::PlayerController, build)?;
                path.validate(RuntimeOffsetId::PlayerCameraManager, build)?;
            }
            (RuntimeDiscoveryTargetId::RootComponent, Self::RootComponent { actor_list, path }) => {
                actor_list.validate(RuntimeOffsetId::ActorsArray, build)?;
                path.validate(RuntimeOffsetId::RootComponent, build)?;
            }
            (
                RuntimeDiscoveryTargetId::ComponentTransform,
                Self::ComponentTransform {
                    actor_list,
                    component_to_world,
                    root_component_translation,
                },
            ) => {
                actor_list.validate(RuntimeOffsetId::ActorsArray, build)?;
                component_to_world.validate(RuntimeOffsetId::ComponentToWorld, build)?;
                root_component_translation
                    .validate(RuntimeOffsetId::RootComponentTranslation, build)?;
            }
            (
                RuntimeDiscoveryTargetId::ProjectileExplodeState,
                Self::ProjectileExplodeState { path },
            ) => {
                path.validate(RuntimeOffsetId::ProjectileExplodeState, build)?;
            }
            (RuntimeDiscoveryTargetId::ItemDefinition, Self::ItemDefinition { path }) => {
                path.validate(RuntimeOffsetId::ItemDefinition, build)?;
            }
            _ => anyhow::bail!(
                "Runtime Discovery Target {target:?} contains the wrong target-specific recipe"
            ),
        }
        Ok(())
    }
}

impl RuntimePathRecipe {
    pub fn validate(&self, id: RuntimeOffsetId, build: &BuildIdentity) -> anyhow::Result<()> {
        if self.edges.is_empty() {
            anyhow::bail!("runtime discovery {id:?} has no detached path edges");
        }
        let mut has_array_edge = false;
        for edge in &self.edges {
            if edge.source == edge.destination {
                anyhow::bail!(
                    "runtime discovery {id:?} has a path edge with identical source and destination roles"
                );
            }
            match edge.location {
                RuntimePathLocation::ModuleRva(rva) => {
                    if edge.source != RuntimePathRole::Module {
                        anyhow::bail!(
                            "runtime discovery {id:?} uses a module-relative location from a non-module source"
                        );
                    }
                    validate_rva("runtime path", rva, build)?;
                }
                RuntimePathLocation::StorageRva(rva) => {
                    if edge.source != RuntimePathRole::Module {
                        anyhow::bail!(
                            "runtime discovery {id:?} uses a storage RVA from a non-module source"
                        );
                    }
                    validate_rva("runtime storage path", rva, build)?;
                }
                RuntimePathLocation::MemberOffset(_) if edge.source == RuntimePathRole::Module => {
                    anyhow::bail!(
                        "runtime discovery {id:?} uses a member offset directly from the module"
                    );
                }
                RuntimePathLocation::MemberOffset(_) => {}
            }
            has_array_edge |= edge.transition == RuntimeTransitionKind::Array;
        }
        if has_array_edge != self.array.is_some() {
            anyhow::bail!(
                "runtime discovery {id:?} must retain complete array geometry exactly when its path crosses an array boundary"
            );
        }
        Ok(())
    }

    fn validate_value_shape(
        &self,
        id: RuntimeOffsetId,
        value: &RuntimeDiscoveryValue,
    ) -> anyhow::Result<()> {
        let member = |edge: &RuntimePathEdge| match edge.location {
            RuntimePathLocation::MemberOffset(offset) => Some(offset),
            RuntimePathLocation::ModuleRva(_) | RuntimePathLocation::StorageRva(_) => None,
        };
        let has_edge = |source, destination, offset, transition: Option<RuntimeTransitionKind>| {
            self.edges.iter().any(|edge| {
                edge.source == source
                    && edge.destination == destination
                    && member(edge) == Some(offset)
                    && transition.is_none_or(|expected| edge.transition == expected)
            })
        };
        match (id, value) {
            (RuntimeOffsetId::GWorld, RuntimeDiscoveryValue::StorageRva { rva }) => {
                if !self.edges.iter().any(|edge| {
                    edge.source == RuntimePathRole::Module
                        && edge.destination == RuntimePathRole::World
                        && edge.location == RuntimePathLocation::StorageRva(*rva)
                        && edge.transition == RuntimeTransitionKind::ModuleStorage
                }) {
                    anyhow::bail!("GWorld value does not agree with its module-storage path edge");
                }
            }
            (
                RuntimeOffsetId::ActorsArray,
                RuntimeDiscoveryValue::ActorArrayPath {
                    level_to_container_offset,
                    array_field_offset,
                    data_member_offset,
                    count_member_offset,
                    capacity_member_offset,
                },
            ) => {
                let complete_actor_chain = matches!(
                    self.edges.as_slice(),
                    [
                        RuntimePathEdge {
                            source: RuntimePathRole::World,
                            destination: RuntimePathRole::Level,
                            location: RuntimePathLocation::MemberOffset(_),
                            transition: RuntimeTransitionKind::UObject,
                            ..
                        },
                        RuntimePathEdge {
                            source: RuntimePathRole::Level,
                            destination: RuntimePathRole::NativeActorContainer,
                            location: RuntimePathLocation::MemberOffset(offset),
                            transition:
                                RuntimeTransitionKind::UObject
                                | RuntimeTransitionKind::NativeContainer,
                            ..
                        },
                        RuntimePathEdge {
                            source: RuntimePathRole::NativeActorContainer,
                            destination: RuntimePathRole::ActorArray,
                            location: RuntimePathLocation::MemberOffset(field_offset),
                            transition: RuntimeTransitionKind::Array,
                            ..
                        }
                    ] if offset == level_to_container_offset && field_offset == array_field_offset
                );
                if !complete_actor_chain {
                    anyhow::bail!(
                        "actor-array value does not retain the complete ordered World-to-Level-to-container-to-array path"
                    );
                }
                let Some(array) = &self.array else {
                    anyhow::bail!("actor-array value is missing detached array geometry");
                };
                let array_edge = self.edges.last().expect("complete Actor path has an edge");
                if array.owner != RuntimeArrayOwner::NativeContainer
                    || array_edge.pointer_recipe != array.data_recipe
                    || (
                        array.field_offset,
                        array.data_member_offset,
                        array.count_member_offset,
                        array.capacity_member_offset,
                    ) != (
                        *array_field_offset,
                        *data_member_offset,
                        *count_member_offset,
                        *capacity_member_offset,
                    )
                {
                    anyhow::bail!("actor-array value and detached native array geometry disagree");
                }
            }
            (
                RuntimeOffsetId::LocalPlayers,
                RuntimeDiscoveryValue::ArrayField {
                    field_offset,
                    data_member_offset,
                    count_member_offset,
                    capacity_member_offset,
                },
            ) => {
                if !has_edge(
                    RuntimePathRole::GameInstance,
                    RuntimePathRole::LocalPlayers,
                    *field_offset,
                    Some(RuntimeTransitionKind::Array),
                ) {
                    anyhow::bail!("LocalPlayers value does not agree with its array path edge");
                }
                let Some(array) = &self.array else {
                    anyhow::bail!("LocalPlayers value is missing detached array geometry");
                };
                if array.owner != RuntimeArrayOwner::UObject
                    || (
                        array.field_offset,
                        array.data_member_offset,
                        array.count_member_offset,
                        array.capacity_member_offset,
                    ) != (
                        *field_offset,
                        *data_member_offset,
                        *count_member_offset,
                        *capacity_member_offset,
                    )
                {
                    anyhow::bail!("LocalPlayers value and detached array geometry disagree");
                }
            }
            (
                RuntimeOffsetId::ActorsForGc,
                RuntimeDiscoveryValue::ArrayField {
                    field_offset,
                    data_member_offset,
                    count_member_offset,
                    capacity_member_offset,
                },
            ) => {
                if !has_edge(
                    RuntimePathRole::Level,
                    RuntimePathRole::ActorGcArray,
                    *field_offset,
                    Some(RuntimeTransitionKind::Array),
                ) {
                    anyhow::bail!(
                        "ActorsForGC value does not agree with its inline Level array edge"
                    );
                }
                let Some(array) = &self.array else {
                    anyhow::bail!("ActorsForGC value is missing detached array geometry");
                };
                if array.owner != RuntimeArrayOwner::UObject
                    || (
                        array.field_offset,
                        array.data_member_offset,
                        array.count_member_offset,
                        array.capacity_member_offset,
                    ) != (
                        *field_offset,
                        *data_member_offset,
                        *count_member_offset,
                        *capacity_member_offset,
                    )
                {
                    anyhow::bail!("ActorsForGC value and detached Level array geometry disagree");
                }
            }
            (RuntimeOffsetId::GameInstance, RuntimeDiscoveryValue::MemberOffset { offset }) => {
                if !has_edge(
                    RuntimePathRole::World,
                    RuntimePathRole::GameInstance,
                    *offset,
                    None,
                ) {
                    anyhow::bail!(
                        "GameInstance value does not agree with its World ownership edge"
                    );
                }
            }
            (RuntimeOffsetId::PlayerController, RuntimeDiscoveryValue::MemberOffset { offset }) => {
                if !has_edge(
                    RuntimePathRole::LocalPlayer,
                    RuntimePathRole::PlayerController,
                    *offset,
                    None,
                ) {
                    anyhow::bail!(
                        "PlayerController value does not agree with its LocalPlayer edge"
                    );
                }
            }
            (RuntimeOffsetId::AcknowledgedPawn, RuntimeDiscoveryValue::MemberOffset { offset }) => {
                if !has_edge(
                    RuntimePathRole::PlayerController,
                    RuntimePathRole::AcknowledgedPawn,
                    *offset,
                    Some(RuntimeTransitionKind::UObject),
                ) {
                    anyhow::bail!(
                        "AcknowledgedPawn value does not agree with its PlayerController edge"
                    );
                }
            }
            (RuntimeOffsetId::ControllerPawn, RuntimeDiscoveryValue::MemberOffset { offset }) => {
                if !has_edge(
                    RuntimePathRole::PlayerController,
                    RuntimePathRole::ControllerPawn,
                    *offset,
                    Some(RuntimeTransitionKind::UObject),
                ) {
                    anyhow::bail!(
                        "Controller Pawn value does not agree with its PlayerController edge"
                    );
                }
            }
            (
                RuntimeOffsetId::PlayerCameraManager,
                RuntimeDiscoveryValue::MemberOffset { offset },
            ) => {
                if !has_edge(
                    RuntimePathRole::PlayerController,
                    RuntimePathRole::PlayerCameraManager,
                    *offset,
                    Some(RuntimeTransitionKind::UObject),
                ) {
                    anyhow::bail!(
                        "PlayerCameraManager value does not agree with its PlayerController edge"
                    );
                }
            }
            (RuntimeOffsetId::RootComponent, RuntimeDiscoveryValue::MemberOffset { offset }) => {
                if !has_edge(
                    RuntimePathRole::Actor,
                    RuntimePathRole::RootComponent,
                    *offset,
                    Some(RuntimeTransitionKind::UObject),
                ) {
                    anyhow::bail!("RootComponent value does not agree with its Actor edge");
                }
            }
            (
                RuntimeOffsetId::ComponentToWorld,
                RuntimeDiscoveryValue::TransformField {
                    transform_offset, ..
                },
            ) => {
                if !has_edge(
                    RuntimePathRole::SceneComponent,
                    RuntimePathRole::ComponentTransform,
                    *transform_offset,
                    Some(RuntimeTransitionKind::Inline),
                ) {
                    anyhow::bail!(
                        "ComponentToWorld value does not agree with its inline transform edge"
                    );
                }
            }
            (
                RuntimeOffsetId::RootComponentTranslation,
                RuntimeDiscoveryValue::TransformField {
                    transform_offset,
                    translation_member_offset,
                },
            ) => {
                if !has_edge(
                    RuntimePathRole::SceneComponent,
                    RuntimePathRole::ComponentTransform,
                    *transform_offset,
                    Some(RuntimeTransitionKind::Inline),
                ) || !has_edge(
                    RuntimePathRole::ComponentTransform,
                    RuntimePathRole::RootComponentTranslation,
                    *translation_member_offset,
                    Some(RuntimeTransitionKind::Inline),
                ) {
                    anyhow::bail!(
                        "RootComponentTranslation value does not agree with its complete inline path"
                    );
                }
            }
            (
                RuntimeOffsetId::ComponentVelocity,
                RuntimeDiscoveryValue::MemberOffset { offset },
            ) => {
                if !has_edge(
                    RuntimePathRole::SceneComponent,
                    RuntimePathRole::ComponentVelocity,
                    *offset,
                    Some(RuntimeTransitionKind::Inline),
                ) {
                    anyhow::bail!(
                        "ComponentVelocity value does not agree with its temporal member path"
                    );
                }
            }
            (RuntimeOffsetId::BoneArray, RuntimeDiscoveryValue::MemberOffset { offset }) => {
                if !has_edge(
                    RuntimePathRole::SceneComponent,
                    RuntimePathRole::BoneArray,
                    *offset,
                    Some(RuntimeTransitionKind::Array),
                ) {
                    anyhow::bail!("BoneArray value does not agree with its array path edge");
                }
            }
            (
                RuntimeOffsetId::TrajectoryGravityZ,
                RuntimeDiscoveryValue::MemberOffset { offset },
            ) => {
                if !has_edge(
                    RuntimePathRole::SceneComponent,
                    RuntimePathRole::TrajectoryGravityZ,
                    *offset,
                    Some(RuntimeTransitionKind::Inline),
                ) {
                    anyhow::bail!(
                        "TrajectoryGravityZ value does not agree with its member path edge"
                    );
                }
            }
            (
                RuntimeOffsetId::ProjectileExplodeState,
                RuntimeDiscoveryValue::MemberOffset { offset },
            ) => {
                if !has_edge(
                    RuntimePathRole::Actor,
                    RuntimePathRole::ProjectileExplodeState,
                    *offset,
                    Some(RuntimeTransitionKind::Inline),
                ) {
                    anyhow::bail!(
                        "ProjectileExplodeState value does not agree with its inline Actor-relative member edge"
                    );
                }
            }
            (RuntimeOffsetId::ItemDefinition, RuntimeDiscoveryValue::MemberOffset { offset }) => {
                if !has_edge(
                    RuntimePathRole::Actor,
                    RuntimePathRole::ItemDefinition,
                    *offset,
                    Some(RuntimeTransitionKind::Pointer),
                ) {
                    anyhow::bail!(
                        "ItemDefinition value does not agree with its pointer Actor-relative member edge"
                    );
                }
            }
            _ => anyhow::bail!("runtime path shape is incompatible with its closed runtime value"),
        }
        Ok(())
    }

    #[cfg(test)]
    fn fixture_for(id: RuntimeOffsetId, value: &RuntimeDiscoveryValue) -> Self {
        use RuntimePathLocation::{MemberOffset, StorageRva};
        use RuntimePathRole::*;
        use RuntimeTransitionKind::*;
        let (edges, array) = match (id, value) {
            (RuntimeOffsetId::GWorld, RuntimeDiscoveryValue::StorageRva { rva }) => (
                vec![RuntimePathEdge {
                    source: Module,
                    destination: World,
                    location: StorageRva(*rva),
                    pointer_recipe: RuntimePointerRecipe::CurrentInvocationXe,
                    transition: ModuleStorage,
                }],
                None,
            ),
            (
                RuntimeOffsetId::ActorsArray,
                RuntimeDiscoveryValue::ActorArrayPath {
                    level_to_container_offset,
                    array_field_offset,
                    data_member_offset,
                    count_member_offset,
                    capacity_member_offset,
                },
            ) => (
                vec![
                    RuntimePathEdge {
                        source: World,
                        destination: Level,
                        location: MemberOffset(0x30),
                        pointer_recipe: RuntimePointerRecipe::CurrentInvocationXe,
                        transition: UObject,
                    },
                    RuntimePathEdge {
                        source: Level,
                        destination: NativeActorContainer,
                        location: MemberOffset(*level_to_container_offset),
                        pointer_recipe: RuntimePointerRecipe::CurrentInvocationXe,
                        transition: NativeContainer,
                    },
                    RuntimePathEdge {
                        source: NativeActorContainer,
                        destination: ActorArray,
                        location: MemberOffset(*array_field_offset),
                        pointer_recipe: RuntimePointerRecipe::Raw,
                        transition: Array,
                    },
                ],
                Some(RuntimeArrayGeometry {
                    owner: RuntimeArrayOwner::NativeContainer,
                    field_offset: *array_field_offset,
                    data_member_offset: *data_member_offset,
                    count_member_offset: *count_member_offset,
                    capacity_member_offset: *capacity_member_offset,
                    data_recipe: RuntimePointerRecipe::Raw,
                    element_recipe: RuntimePointerRecipe::Raw,
                }),
            ),
            (
                RuntimeOffsetId::ActorsForGc,
                RuntimeDiscoveryValue::ArrayField {
                    field_offset,
                    data_member_offset,
                    count_member_offset,
                    capacity_member_offset,
                },
            ) => (
                vec![RuntimePathEdge {
                    source: Level,
                    destination: ActorGcArray,
                    location: MemberOffset(*field_offset),
                    pointer_recipe: RuntimePointerRecipe::Raw,
                    transition: Array,
                }],
                Some(RuntimeArrayGeometry {
                    owner: RuntimeArrayOwner::UObject,
                    field_offset: *field_offset,
                    data_member_offset: *data_member_offset,
                    count_member_offset: *count_member_offset,
                    capacity_member_offset: *capacity_member_offset,
                    data_recipe: RuntimePointerRecipe::Raw,
                    element_recipe: RuntimePointerRecipe::Raw,
                }),
            ),
            (RuntimeOffsetId::GameInstance, RuntimeDiscoveryValue::MemberOffset { offset }) => (
                vec![RuntimePathEdge {
                    source: World,
                    destination: GameInstance,
                    location: MemberOffset(*offset),
                    pointer_recipe: RuntimePointerRecipe::CurrentInvocationXe,
                    transition: UObject,
                }],
                None,
            ),
            (
                RuntimeOffsetId::LocalPlayers,
                RuntimeDiscoveryValue::ArrayField {
                    field_offset,
                    data_member_offset,
                    count_member_offset,
                    capacity_member_offset,
                },
            ) => (
                vec![RuntimePathEdge {
                    source: GameInstance,
                    destination: LocalPlayers,
                    location: MemberOffset(*field_offset),
                    pointer_recipe: RuntimePointerRecipe::Raw,
                    transition: Array,
                }],
                Some(RuntimeArrayGeometry {
                    owner: RuntimeArrayOwner::UObject,
                    field_offset: *field_offset,
                    data_member_offset: *data_member_offset,
                    count_member_offset: *count_member_offset,
                    capacity_member_offset: *capacity_member_offset,
                    data_recipe: RuntimePointerRecipe::Raw,
                    element_recipe: RuntimePointerRecipe::CurrentInvocationXe,
                }),
            ),
            (RuntimeOffsetId::PlayerController, RuntimeDiscoveryValue::MemberOffset { offset }) => {
                (
                    vec![RuntimePathEdge {
                        source: LocalPlayer,
                        destination: PlayerController,
                        location: MemberOffset(*offset),
                        pointer_recipe: RuntimePointerRecipe::CurrentInvocationXe,
                        transition: UObject,
                    }],
                    None,
                )
            }
            (RuntimeOffsetId::AcknowledgedPawn, RuntimeDiscoveryValue::MemberOffset { offset }) => {
                (
                    vec![RuntimePathEdge {
                        source: PlayerController,
                        destination: AcknowledgedPawn,
                        location: MemberOffset(*offset),
                        pointer_recipe: RuntimePointerRecipe::CurrentInvocationXe,
                        transition: UObject,
                    }],
                    None,
                )
            }
            (RuntimeOffsetId::ControllerPawn, RuntimeDiscoveryValue::MemberOffset { offset }) => (
                vec![RuntimePathEdge {
                    source: PlayerController,
                    destination: ControllerPawn,
                    location: MemberOffset(*offset),
                    pointer_recipe: RuntimePointerRecipe::CurrentInvocationXe,
                    transition: UObject,
                }],
                None,
            ),
            (
                RuntimeOffsetId::PlayerCameraManager,
                RuntimeDiscoveryValue::MemberOffset { offset },
            ) => (
                vec![RuntimePathEdge {
                    source: PlayerController,
                    destination: PlayerCameraManager,
                    location: MemberOffset(*offset),
                    pointer_recipe: RuntimePointerRecipe::CurrentInvocationXe,
                    transition: UObject,
                }],
                None,
            ),
            (RuntimeOffsetId::RootComponent, RuntimeDiscoveryValue::MemberOffset { offset }) => (
                vec![RuntimePathEdge {
                    source: Actor,
                    destination: RootComponent,
                    location: MemberOffset(*offset),
                    pointer_recipe: RuntimePointerRecipe::CurrentInvocationXe,
                    transition: UObject,
                }],
                None,
            ),
            (
                RuntimeOffsetId::ComponentToWorld,
                RuntimeDiscoveryValue::TransformField {
                    transform_offset, ..
                },
            ) => (
                vec![RuntimePathEdge {
                    source: SceneComponent,
                    destination: ComponentTransform,
                    location: MemberOffset(*transform_offset),
                    pointer_recipe: RuntimePointerRecipe::Raw,
                    transition: Inline,
                }],
                None,
            ),
            (
                RuntimeOffsetId::RootComponentTranslation,
                RuntimeDiscoveryValue::TransformField {
                    transform_offset,
                    translation_member_offset,
                },
            ) => (
                vec![
                    RuntimePathEdge {
                        source: SceneComponent,
                        destination: ComponentTransform,
                        location: MemberOffset(*transform_offset),
                        pointer_recipe: RuntimePointerRecipe::Raw,
                        transition: Inline,
                    },
                    RuntimePathEdge {
                        source: ComponentTransform,
                        destination: RootComponentTranslation,
                        location: MemberOffset(*translation_member_offset),
                        pointer_recipe: RuntimePointerRecipe::Raw,
                        transition: Inline,
                    },
                ],
                None,
            ),
            (
                RuntimeOffsetId::ComponentVelocity,
                RuntimeDiscoveryValue::MemberOffset { offset },
            ) => (
                vec![RuntimePathEdge {
                    source: SceneComponent,
                    destination: ComponentVelocity,
                    location: MemberOffset(*offset),
                    pointer_recipe: RuntimePointerRecipe::Raw,
                    transition: Inline,
                }],
                None,
            ),
            (RuntimeOffsetId::BoneArray, RuntimeDiscoveryValue::MemberOffset { offset }) => (
                vec![RuntimePathEdge {
                    source: SceneComponent,
                    destination: BoneArray,
                    location: MemberOffset(*offset),
                    pointer_recipe: RuntimePointerRecipe::Raw,
                    transition: Array,
                }],
                Some(RuntimeArrayGeometry {
                    owner: RuntimeArrayOwner::UObject,
                    field_offset: *offset,
                    data_member_offset: 0,
                    count_member_offset: 8,
                    capacity_member_offset: 12,
                    data_recipe: RuntimePointerRecipe::Raw,
                    element_recipe: RuntimePointerRecipe::Raw,
                }),
            ),
            (
                RuntimeOffsetId::TrajectoryGravityZ,
                RuntimeDiscoveryValue::MemberOffset { offset },
            ) => (
                vec![RuntimePathEdge {
                    source: SceneComponent,
                    destination: TrajectoryGravityZ,
                    location: MemberOffset(*offset),
                    pointer_recipe: RuntimePointerRecipe::Raw,
                    transition: Inline,
                }],
                None,
            ),
            (
                RuntimeOffsetId::ProjectileExplodeState,
                RuntimeDiscoveryValue::MemberOffset { offset },
            ) => (
                vec![RuntimePathEdge {
                    source: Actor,
                    destination: ProjectileExplodeState,
                    location: MemberOffset(*offset),
                    pointer_recipe: RuntimePointerRecipe::Raw,
                    transition: Inline,
                }],
                None,
            ),
            (RuntimeOffsetId::ItemDefinition, RuntimeDiscoveryValue::MemberOffset { offset }) => (
                vec![RuntimePathEdge {
                    source: Actor,
                    destination: ItemDefinition,
                    location: MemberOffset(*offset),
                    pointer_recipe: RuntimePointerRecipe::Raw,
                    transition: Pointer,
                }],
                None,
            ),
            _ => (Vec::new(), None),
        };
        Self { edges, array }
    }
}

pub type RuntimeDiscoveryOutcome = DiscoveryOutcome<RuntimeDiscoveryValue>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeDiscoveryRecord {
    pub id: RuntimeOffsetId,
    pub outcome: RuntimeDiscoveryOutcome,
    pub build: BuildIdentity,
    pub capture_id: CaptureId,
    /// Identifies the Runtime Catalog Refresh attempt that produced this
    /// outcome. Schema-19 validation requires every accepted runtime record to
    /// match the snapshot's single runtime refresh epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime_refresh_id: Option<RuntimeRefreshId>,
    pub accounting: CandidateAccounting,
    pub anchors: Vec<SemanticAnchor>,
    pub validations: Vec<ValidationEvidence>,
    pub dependencies: Vec<DiscoveryDependency>,
    /// Schema-7 detached traversal semantics.  Non-unique outcomes carry no
    /// selected path; accepted records retain every pointer/array boundary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<RuntimePathRecipe>,
}

// These parameters mirror the closed evidence schema and remain explicit so
// validators cannot accidentally omit an authority-bearing field.
#[allow(clippy::too_many_arguments)]
fn validate_evidence<T>(
    label: &str,
    outcome: &DiscoveryOutcome<T>,
    build: &BuildIdentity,
    capture_id: &CaptureId,
    accounting: CandidateAccounting,
    anchors: &[SemanticAnchor],
    validations: &[ValidationEvidence],
    dependencies: &[DiscoveryDependency],
    root: &SdkProvenance,
) -> anyhow::Result<()> {
    if build != &root.build || capture_id != &root.capture_id {
        anyhow::bail!("{label} build/capture identity does not match the SDK index root");
    }
    accounting.validate(outcome.status(), label)?;
    for dependency in dependencies {
        if dependency.build != root.build || dependency.capture_id != root.capture_id {
            anyhow::bail!("{label} dependency has a stale or mismatched build/capture identity");
        }
    }
    if outcome.status() == DiscoveryStatus::Unique {
        if anchors.is_empty() || validations.is_empty() {
            anyhow::bail!(
                "{label} unique outcome requires semantic anchors and validation evidence"
            );
        }
        for validation in validations {
            if validation.sample_count == 0
                || validation.passed_count != validation.sample_count
                || validation.detail.trim().is_empty()
            {
                anyhow::bail!("{label} contains incomplete or failing validation evidence");
            }
        }
    } else if outcome
        .diagnostic()
        .is_none_or(|diagnostic| diagnostic.trim().is_empty())
    {
        anyhow::bail!("{label} unresolved outcome requires an actionable diagnostic");
    }
    Ok(())
}

fn validate_rva(label: &str, rva: u32, build: &BuildIdentity) -> anyhow::Result<()> {
    if rva == 0 || rva >= build.module.image_size {
        anyhow::bail!(
            "{label} RVA 0x{rva:X} is zero or outside image size 0x{:X}",
            build.module.image_size
        );
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn require_bootstrap_shape(
    label: &str,
    outcome_is_unique: bool,
    anchors: &[SemanticAnchor],
    validations: &[ValidationEvidence],
    dependencies: &[DiscoveryDependency],
    required_anchors: &[fn(&SemanticAnchor) -> bool],
    required_validations: &[ValidationPredicate],
    required_dependencies: &[BootstrapDiscoveryId],
) -> anyhow::Result<()> {
    if !outcome_is_unique {
        return Ok(());
    }
    if required_anchors
        .iter()
        .any(|required| !anchors.iter().any(required))
        || required_validations.iter().any(|required| {
            !validations
                .iter()
                .any(|validation| validation.predicate == *required)
        })
        || dependencies.len() != required_dependencies.len()
        || required_dependencies.iter().any(|required| {
            !dependencies
                .iter()
                .any(|dependency| dependency.discovery == DiscoveryReference::Bootstrap(*required))
        })
    {
        anyhow::bail!(
            "{label} unique evidence does not prove its stage-specific decoded structure, live semantics, and prerequisite set before consumption"
        );
    }
    Ok(())
}

fn pattern_anchor(anchor: &SemanticAnchor) -> bool {
    matches!(
        anchor,
        SemanticAnchor::PatternCandidate {
            pattern_id,
            decoded_target_count,
            ..
        } if !pattern_id.trim().is_empty() && *decoded_target_count > 0
    )
}

impl BootstrapDiscoveryRecord {
    pub fn id(&self) -> BootstrapDiscoveryId {
        match self {
            Self::Decrypt(_) => BootstrapDiscoveryId::Decrypt,
            Self::GNames(_) => BootstrapDiscoveryId::GNames,
            Self::GObjects(_) => BootstrapDiscoveryId::GObjects,
            Self::UObjectLayout(_) => BootstrapDiscoveryId::UObjectLayout,
            Self::ReflectionLayout(_) => BootstrapDiscoveryId::ReflectionLayout,
        }
    }

    pub fn status(&self) -> DiscoveryStatus {
        match self {
            Self::Decrypt(record) => record.outcome.status(),
            Self::GNames(record) => record.outcome.status(),
            Self::GObjects(record) => record.outcome.status(),
            Self::UObjectLayout(record) => record.outcome.status(),
            Self::ReflectionLayout(record) => record.outcome.status(),
        }
    }

    pub fn is_unique(&self) -> bool {
        self.status() == DiscoveryStatus::Unique
    }

    pub fn status_name(&self) -> &'static str {
        match self.status() {
            DiscoveryStatus::Unique => "unique",
            DiscoveryStatus::Missing => "missing",
            DiscoveryStatus::Ambiguous => "ambiguous",
            DiscoveryStatus::Unsupported => "unsupported",
            DiscoveryStatus::ReadFailed => "read_failed",
        }
    }

    fn dependencies(&self) -> &[DiscoveryDependency] {
        match self {
            Self::Decrypt(record) => &record.dependencies,
            Self::GNames(record) => &record.dependencies,
            Self::GObjects(record) => &record.dependencies,
            Self::UObjectLayout(record) => &record.dependencies,
            Self::ReflectionLayout(record) => &record.dependencies,
        }
    }

    fn validate(&self, root: &SdkProvenance) -> anyhow::Result<()> {
        macro_rules! common {
            ($label:literal, $record:expr) => {{
                let record = $record;
                validate_evidence(
                    $label,
                    &record.outcome,
                    &record.build,
                    &record.capture_id,
                    record.accounting,
                    &record.anchors,
                    &record.validations,
                    &record.dependencies,
                    root,
                )?;
                record
            }};
        }
        match self {
            Self::Decrypt(record) => {
                let record = common!("decrypt discovery", record);
                require_bootstrap_shape(
                    "decrypt discovery",
                    record.outcome.value().is_some(),
                    &record.anchors,
                    &record.validations,
                    &record.dependencies,
                    &[pattern_anchor],
                    &[ValidationPredicate::CandidateExecutableStructure],
                    &[],
                )?;
                if let Some(value) = record.outcome.value() {
                    if value.storage_coordinate != CoordinateKind::StorageRva {
                        anyhow::bail!(
                            "decrypt discovery storage must use the Storage RVA coordinate kind"
                        );
                    }
                    validate_rva(
                        "decrypt routine storage",
                        value.routine_storage_rva,
                        &record.build,
                    )?;
                    validate_rva(
                        "decrypt keyed storage",
                        value.keyed_storage_rva,
                        &record.build,
                    )?;
                    validate_rva(
                        "decrypt secondary keyed storage",
                        value.secondary_keyed_storage_rva,
                        &record.build,
                    )?;
                    if !value.routine_storage_aliases.is_empty() {
                        let mut aliases = value.routine_storage_aliases.clone();
                        aliases.sort_unstable();
                        aliases.dedup();
                        if aliases.first().copied() != Some(value.routine_storage_rva)
                            || aliases != value.routine_storage_aliases
                        {
                            anyhow::bail!(
                                "decrypt routine storage aliases must be sorted, unique, and begin with the canonical storage"
                            );
                        }
                        for alias in aliases {
                            validate_rva("decrypt routine storage alias", alias, &record.build)?;
                        }
                    }
                    for [primary, secondary] in &value.keyed_storage_pair_aliases {
                        validate_rva("decrypt keyed storage-pair alias", *primary, &record.build)?;
                        validate_rva(
                            "decrypt secondary keyed storage-pair alias",
                            *secondary,
                            &record.build,
                        )?;
                    }
                    if value.executable_extent < 16 || value.executable_extent > 0x1000 {
                        anyhow::bail!(
                            "decrypt executable extent {} is outside the bounded routine range",
                            value.executable_extent
                        );
                    }
                }
            }
            Self::GNames(record) => {
                let record = common!("GNames discovery", record);
                require_bootstrap_shape(
                    "GNames discovery",
                    record.outcome.value().is_some(),
                    &record.anchors,
                    &record.validations,
                    &record.dependencies,
                    &[
                        |anchor| matches!(anchor, SemanticAnchor::NameRegistryAnchors { names } if !names.is_empty()),
                    ],
                    &[
                        ValidationPredicate::BoundedCount,
                        ValidationPredicate::NameAnchorCoverage,
                    ],
                    &[BootstrapDiscoveryId::Decrypt],
                )?;
                if let Some(value) = record.outcome.value() {
                    if value.registry_layout == NameRegistryLayout::FNamePool {
                        anyhow::bail!(
                            "unsupported Name Registry Layout FNamePool: the current target proves only Chunked Name Entry Array grammar"
                        );
                    }
                    if value.registry_role != RegistryRole::GNames
                        || value.registry_layout != NameRegistryLayout::ChunkedNameEntryArray
                        || value.validation_scope != RegistryValidationScope::Probe
                        || value.storage_coordinate != CoordinateKind::StorageRva
                    {
                        anyhow::bail!(
                            "GNames discovery must identify the GNames role, the proved Chunked Name Entry Array layout, bounded probe scope, and Storage RVA coordinates"
                        );
                    }
                    validate_rva("GNames storage", value.storage_rva, &record.build)?;
                    if value.inner_storage_rva.is_some() != value.inner_resume_operation.is_some() {
                        anyhow::bail!(
                            "GNames discovery must retain both the inner storage checkpoint and its resume operation"
                        );
                    }
                    if let (Some(inner), Some(resume)) =
                        (value.inner_storage_rva, value.inner_resume_operation)
                    {
                        validate_rva("GNames inner storage", inner, &record.build)?;
                        let operation_count = if value.root_xe_steps.is_empty() {
                            1
                        } else {
                            value.root_xe_steps.iter().fold(0u32, |count, step| {
                                count.saturating_add(1 + u32::from(step.dereference_after))
                            })
                        }
                        .saturating_add(u32::from(value.root_pointer_dereferences) * 2);
                        // A 1-step Xe recipe (`resume==1 && operation_count==1`)
                        // is now legal — inner_storage_rva == storage_rva means
                        // "read the storage cell, then apply the single Xe
                        // step". Reject only when the resume operation is
                        // before the first op (0) or beyond the end.
                        if resume == 0 || resume > operation_count {
                            anyhow::bail!(
                                "GNames inner checkpoint resume operation {resume} is outside the complete {operation_count}-operation root recipe"
                            );
                        }
                    }
                    if value.chunk_size == 0 {
                        anyhow::bail!("GNames discovery chunk size cannot be zero");
                    }
                    if !matches!(value.count_width, 4 | 8) {
                        anyhow::bail!(
                            "GNames discovery count width {} is not a supported detached recipe",
                            value.count_width
                        );
                    }
                    if value.root_pointer_dereferences > 8
                        || value.root_xe_steps.len() > 8
                        || value.root_steps.len() > 8
                        || value.entry_xe_keys.len() > 8
                    {
                        anyhow::bail!(
                            "GNames discovery contains an unbounded detached pointer recipe"
                        );
                    }
                }
            }
            Self::GObjects(record) => {
                let record = common!("GObjects discovery", record);
                require_bootstrap_shape(
                    "GObjects discovery",
                    record.outcome.value().is_some(),
                    &record.anchors,
                    &record.validations,
                    &record.dependencies,
                    &[
                        pattern_anchor,
                        |anchor| matches!(anchor, SemanticAnchor::SlotIndexAgreement),
                        |anchor| matches!(anchor, SemanticAnchor::MetaclassClosure),
                        |anchor| matches!(anchor, SemanticAnchor::AcyclicOuterChain),
                    ],
                    &[
                        ValidationPredicate::BoundedCount,
                        ValidationPredicate::ClassClosure,
                    ],
                    &[BootstrapDiscoveryId::Decrypt, BootstrapDiscoveryId::GNames],
                )?;
                if let Some(value) = record.outcome.value() {
                    if value.registry_role != RegistryRole::GObjects
                        || value.registry_instance != ObjectRegistryInstance::GUObjectArray
                        || value.registry_layout != ObjectRegistryLayout::FUObjectArray
                        || value.validation_scope != RegistryValidationScope::Probe
                        || value.storage_coordinate != CoordinateKind::StorageRva
                        || value.item_layout.concrete_layout
                            != ObjectRegistryItemLayout::FUObjectItem
                        || value.item_layout.member_coordinate != CoordinateKind::MemberOffset
                    {
                        anyhow::bail!(
                            "GObjects discovery must keep the GObjects role, GUObjectArray instance, FUObjectArray container, FUObjectItem layout, bounded probe scope, and storage/member coordinates distinct"
                        );
                    }
                    validate_rva(
                        "GObjects array storage",
                        value.array_storage_rva,
                        &record.build,
                    )?;
                    if value.item_layout.stride == 0 {
                        anyhow::bail!("GObjects discovery item stride cannot be zero");
                    }
                    if value.item_layout.object_pointer_offset.saturating_add(8)
                        > value.item_layout.stride
                    {
                        anyhow::bail!(
                            "GObjects object member offset 0x{:X} lies outside item stride 0x{:X}",
                            value.item_layout.object_pointer_offset,
                            value.item_layout.stride
                        );
                    }
                    value
                        .item_layout
                        .runtime()
                        .validate()
                        .context("validate detached GObjects item layout")?;
                }
            }
            Self::UObjectLayout(record) => {
                let record = common!("UObject layout discovery", record);
                require_bootstrap_shape(
                    "UObject layout discovery",
                    record.outcome.value().is_some(),
                    &record.anchors,
                    &record.validations,
                    &record.dependencies,
                    &[
                        |anchor| matches!(anchor, SemanticAnchor::SlotIndexAgreement),
                        |anchor| matches!(anchor, SemanticAnchor::NameRegistryAnchors { names } if !names.is_empty()),
                        |anchor| matches!(anchor, SemanticAnchor::MetaclassClosure),
                        |anchor| matches!(anchor, SemanticAnchor::AcyclicOuterChain),
                    ],
                    &[
                        ValidationPredicate::SlotMatchesInternalIndex,
                        ValidationPredicate::NameAnchorCoverage,
                    ],
                    &[BootstrapDiscoveryId::GNames, BootstrapDiscoveryId::GObjects],
                )?;
                if let Some(value) = record.outcome.value() {
                    if value.member_coordinate != CoordinateKind::MemberOffset {
                        anyhow::bail!("UObject layout fields must use Member Offset coordinates");
                    }
                    if value.object_size == 0 {
                        anyhow::bail!("UObject layout object size cannot be zero");
                    }
                }
            }
            Self::ReflectionLayout(record) => {
                let record = common!("reflection layout discovery", record);
                require_bootstrap_shape(
                    "reflection layout discovery",
                    record.outcome.value().is_some(),
                    &record.anchors,
                    &record.validations,
                    &record.dependencies,
                    &[
                        |anchor| matches!(anchor, SemanticAnchor::AggregateGraphConsistency),
                        |anchor| matches!(anchor, SemanticAnchor::PropertyBoundaryConsistency),
                    ],
                    &[
                        ValidationPredicate::LinkedListAcyclic,
                        ValidationPredicate::PropertyInsideAggregate,
                    ],
                    &[
                        BootstrapDiscoveryId::GObjects,
                        BootstrapDiscoveryId::UObjectLayout,
                    ],
                )?;
                if record
                    .outcome
                    .value()
                    .is_some_and(|value| value.member_coordinate != CoordinateKind::MemberOffset)
                {
                    anyhow::bail!("reflection layout fields must use Member Offset coordinates");
                }
            }
        }
        Ok(())
    }
}

pub(crate) fn validate_preconsumption_bootstrap(
    provenance: &SdkProvenance,
    records: &[BootstrapDiscoveryRecord],
) -> anyhow::Result<()> {
    const REQUIRED_ORDER: [BootstrapDiscoveryId; 5] = [
        BootstrapDiscoveryId::Decrypt,
        BootstrapDiscoveryId::GNames,
        BootstrapDiscoveryId::GObjects,
        BootstrapDiscoveryId::UObjectLayout,
        BootstrapDiscoveryId::ReflectionLayout,
    ];
    if records.len() != REQUIRED_ORDER.len() {
        anyhow::bail!(
            "pre-consumption bootstrap requires exactly {} accepted stages, found {}",
            REQUIRED_ORDER.len(),
            records.len()
        );
    }
    let mut accepted = BTreeSet::new();
    for (record, expected) in records.iter().zip(REQUIRED_ORDER) {
        if record.id() != expected {
            anyhow::bail!(
                "pre-consumption bootstrap stage {:?} appeared where {:?} was required",
                record.id(),
                expected
            );
        }
        for dependency in record.dependencies() {
            match &dependency.discovery {
                DiscoveryReference::Bootstrap(id) if accepted.contains(id) => {}
                _ => anyhow::bail!(
                    "bootstrap discovery {:?} dependency {:?} was not accepted before consumption",
                    record.id(),
                    dependency.discovery
                ),
            }
        }
        record.validate(provenance)?;
        accepted.insert(record.id());
    }
    Ok(())
}

pub(crate) fn validate_pre_gnames_bootstrap(
    provenance: &SdkProvenance,
    records: &[BootstrapDiscoveryRecord],
) -> anyhow::Result<()> {
    const REQUIRED_ORDER: [BootstrapDiscoveryId; 2] =
        [BootstrapDiscoveryId::Decrypt, BootstrapDiscoveryId::GNames];
    if records.len() != REQUIRED_ORDER.len() {
        anyhow::bail!(
            "pre-GNames bootstrap requires exactly {} accepted stages, found {}",
            REQUIRED_ORDER.len(),
            records.len()
        );
    }
    let mut accepted = BTreeSet::new();
    for (record, expected) in records.iter().zip(REQUIRED_ORDER) {
        if record.id() != expected {
            anyhow::bail!(
                "pre-GNames bootstrap stage {:?} appeared where {:?} was required",
                record.id(),
                expected
            );
        }
        for dependency in record.dependencies() {
            match &dependency.discovery {
                DiscoveryReference::Bootstrap(id) if accepted.contains(id) => {}
                _ => anyhow::bail!(
                    "pre-GNames bootstrap discovery {:?} dependency {:?} was not accepted before consumption",
                    record.id(),
                    dependency.discovery
                ),
            }
        }
        record.validate(provenance)?;
        accepted.insert(record.id());
    }
    Ok(())
}

pub(crate) fn validate_pre_gobjects_bootstrap(
    provenance: &SdkProvenance,
    records: &[BootstrapDiscoveryRecord],
) -> anyhow::Result<()> {
    const REQUIRED_ORDER: [BootstrapDiscoveryId; 4] = [
        BootstrapDiscoveryId::Decrypt,
        BootstrapDiscoveryId::GNames,
        BootstrapDiscoveryId::GObjects,
        BootstrapDiscoveryId::UObjectLayout,
    ];
    if records.len() != REQUIRED_ORDER.len() {
        anyhow::bail!(
            "pre-GObjects bootstrap requires exactly {} accepted stages, found {}",
            REQUIRED_ORDER.len(),
            records.len()
        );
    }
    let mut accepted = BTreeSet::new();
    for (record, expected) in records.iter().zip(REQUIRED_ORDER) {
        if record.id() != expected {
            anyhow::bail!(
                "pre-GObjects bootstrap stage {:?} appeared where {:?} was required",
                record.id(),
                expected
            );
        }
        for dependency in record.dependencies() {
            match &dependency.discovery {
                DiscoveryReference::Bootstrap(id) if accepted.contains(id) => {}
                _ => anyhow::bail!(
                    "pre-GObjects bootstrap discovery {:?} dependency {:?} was not accepted before consumption",
                    record.id(),
                    dependency.discovery
                ),
            }
        }
        record.validate(provenance)?;
        accepted.insert(record.id());
    }
    Ok(())
}

impl RuntimeDiscoveryRecord {
    fn validate(&self, root: &SdkProvenance) -> anyhow::Result<()> {
        validate_evidence(
            "runtime discovery",
            &self.outcome,
            &self.build,
            &self.capture_id,
            self.accounting,
            &self.anchors,
            &self.validations,
            &self.dependencies,
            root,
        )?;
        match (&self.outcome, &self.path) {
            (DiscoveryOutcome::Unique { .. }, Some(path)) => {
                path.validate(self.id, &self.build)?;
                path.validate_value_shape(
                    self.id,
                    self.outcome.value().expect("unique outcome has a value"),
                )?;
            }
            (DiscoveryOutcome::Unique { .. }, None) => {
                anyhow::bail!(
                    "unique runtime discovery {:?} is missing its required detached path recipe; run a new live semantic capture",
                    self.id
                );
            }
            (_, Some(_)) => anyhow::bail!(
                "non-unique runtime discovery {:?} cannot serialize a selected path",
                self.id
            ),
            (_, None) => {}
        }
        if self.id == RuntimeOffsetId::GWorld
            && self.outcome.value().is_some()
            && !self.anchors.iter().any(|anchor| {
                matches!(
                    anchor,
                    SemanticAnchor::PatternCandidate {
                        pattern_id,
                        decoded_target_count,
                        ..
                    } if !pattern_id.trim().is_empty() && *decoded_target_count > 0
                )
            })
        {
            anyhow::bail!(
                "unique GWorld discovery requires a decoded current-invocation catalog direct-store pattern candidate"
            );
        }
        if let Some(value) = self.outcome.value() {
            match (self.id, value) {
                (RuntimeOffsetId::GWorld, RuntimeDiscoveryValue::StorageRva { rva }) => {
                    validate_rva("GWorld storage", *rva, &self.build)?;
                }
                (
                    RuntimeOffsetId::LocalPlayers | RuntimeOffsetId::ActorsForGc,
                    RuntimeDiscoveryValue::ArrayField { .. },
                )
                | (
                    RuntimeOffsetId::ComponentToWorld | RuntimeOffsetId::RootComponentTranslation,
                    RuntimeDiscoveryValue::TransformField { .. },
                )
                | (RuntimeOffsetId::ActorsArray, RuntimeDiscoveryValue::ActorArrayPath { .. })
                | (
                    RuntimeOffsetId::GameInstance
                    | RuntimeOffsetId::PlayerController
                    | RuntimeOffsetId::AcknowledgedPawn
                    | RuntimeOffsetId::ControllerPawn
                    | RuntimeOffsetId::PlayerCameraManager
                    | RuntimeOffsetId::RootComponent
                    | RuntimeOffsetId::ComponentVelocity
                    | RuntimeOffsetId::BoneArray
                    | RuntimeOffsetId::TrajectoryGravityZ
                    | RuntimeOffsetId::ProjectileExplodeState
                    | RuntimeOffsetId::ItemDefinition,
                    RuntimeDiscoveryValue::MemberOffset { .. },
                ) => {}
                _ => anyhow::bail!(
                    "runtime discovery {:?} contains a value of the wrong closed variant",
                    self.id
                ),
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AggregateKind {
    Class,
    Struct,
}

impl std::fmt::Display for AggregateKind {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Class => "class",
            Self::Struct => "struct",
        })
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoundaryKind {
    Scalar,
    InlineStruct,
    Pointer,
    UObjectReference,
    Array,
    Collection,
    #[default]
    Unknown,
}

impl BoundaryKind {
    pub fn composition_block_reason(self) -> Option<&'static str> {
        match self {
            Self::InlineStruct => None,
            Self::Pointer => Some("raw or smart pointer boundaries cannot be composed"),
            Self::UObjectReference => Some("UObject/class reference boundaries cannot be composed"),
            Self::Array => Some("array or indexed access cannot be composed"),
            Self::Collection => Some("collection boundaries cannot be composed"),
            Self::Scalar => Some("scalar properties have no reflected child declaration"),
            Self::Unknown => Some("unknown type boundaries cannot be composed"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AggregateIdentity {
    pub package: String,
    pub owner_kind: AggregateKind,
    pub owner: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SdkEnumIdentity {
    pub package: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SdkPropertyIdentity {
    pub owner: AggregateIdentity,
    pub name: String,
    pub offset: u32,
    pub declaration_index: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnumReferenceContainer {
    Direct,
    ArrayElement,
    SetElement,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub enum SdkEnumReferenceOutcome {
    Resolved {
        target: SdkEnumIdentity,
    },
    Missing {
        diagnostic: String,
    },
    Ambiguous {
        candidates: Vec<SdkEnumIdentity>,
        diagnostic: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SdkEnumReference {
    pub source: SdkPropertyIdentity,
    pub container: EnumReferenceContainer,
    pub outcome: SdkEnumReferenceOutcome,
}

impl std::fmt::Display for SdkEnumIdentity {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "enum {}::{}", self.package, self.name)
    }
}

impl std::fmt::Display for AggregateIdentity {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{} {}::{}",
            self.owner_kind, self.package, self.owner
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SdkFunctionIdentity {
    pub owner: AggregateIdentity,
    pub name: String,
}

impl std::fmt::Display for SdkFunctionIdentity {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}::{}", self.owner, self.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(
    tag = "declaration_kind",
    content = "identity",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum SdkDeclarationIdentity {
    Aggregate(AggregateIdentity),
    Function(SdkFunctionIdentity),
}

impl std::fmt::Display for SdkDeclarationIdentity {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Aggregate(identity) => identity.fmt(formatter),
            Self::Function(identity) => identity.fmt(formatter),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SdkDeclarationRelationshipKind {
    Extends,
    Implements,
    Overrides,
}

impl std::fmt::Display for SdkDeclarationRelationshipKind {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Extends => "extends",
            Self::Implements => "implements",
            Self::Overrides => "overrides",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub enum SdkDeclarationRelationshipOutcome {
    Resolved {
        target: SdkDeclarationIdentity,
    },
    Absent,
    Missing {
        diagnostic: String,
    },
    Ambiguous {
        candidates: Vec<SdkDeclarationIdentity>,
        diagnostic: String,
    },
    Unsupported {
        diagnostic: String,
    },
    Cyclic {
        chain: Vec<SdkDeclarationIdentity>,
        diagnostic: String,
    },
}

impl SdkDeclarationRelationshipOutcome {
    pub fn status_name(&self) -> &'static str {
        match self {
            Self::Resolved { .. } => "resolved",
            Self::Absent => "absent",
            Self::Missing { .. } => "missing",
            Self::Ambiguous { .. } => "ambiguous",
            Self::Unsupported { .. } => "unsupported",
            Self::Cyclic { .. } => "cyclic",
        }
    }

    pub fn resolved_target(&self) -> Option<&SdkDeclarationIdentity> {
        match self {
            Self::Resolved { target } => Some(target),
            _ => None,
        }
    }

    pub fn diagnostic(&self) -> Option<&str> {
        match self {
            Self::Missing { diagnostic }
            | Self::Ambiguous { diagnostic, .. }
            | Self::Unsupported { diagnostic }
            | Self::Cyclic { diagnostic, .. } => Some(diagnostic),
            Self::Resolved { .. } | Self::Absent => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SdkDeclarationRelationship {
    pub kind: SdkDeclarationRelationshipKind,
    pub source: SdkDeclarationIdentity,
    pub outcome: SdkDeclarationRelationshipOutcome,
}

impl SdkDeclarationRelationship {
    pub fn resolved(
        kind: SdkDeclarationRelationshipKind,
        source: SdkDeclarationIdentity,
        target: SdkDeclarationIdentity,
    ) -> Self {
        Self {
            kind,
            source,
            outcome: SdkDeclarationRelationshipOutcome::Resolved { target },
        }
    }

    pub fn absent(kind: SdkDeclarationRelationshipKind, source: SdkDeclarationIdentity) -> Self {
        Self {
            kind,
            source,
            outcome: SdkDeclarationRelationshipOutcome::Absent,
        }
    }

    pub fn missing(
        kind: SdkDeclarationRelationshipKind,
        source: SdkDeclarationIdentity,
        diagnostic: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            source,
            outcome: SdkDeclarationRelationshipOutcome::Missing {
                diagnostic: diagnostic.into(),
            },
        }
    }

    pub fn unsupported(
        kind: SdkDeclarationRelationshipKind,
        source: SdkDeclarationIdentity,
        diagnostic: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            source,
            outcome: SdkDeclarationRelationshipOutcome::Unsupported {
                diagnostic: diagnostic.into(),
            },
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedType {
    pub boundary: BoundaryKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<AggregateIdentity>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SdkProperty {
    pub name: String,
    pub property_class: String,
    pub cpp_type: String,
    pub offset: u32,
    pub element_size: u32,
    pub array_dim: u32,
    #[serde(rename = "total_size")]
    pub size: u32,
    pub flags: u64,
    pub bool_mask: Option<u8>,
    #[serde(default)]
    pub normalized_type: NormalizedType,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SdkParam {
    pub property: SdkProperty,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SdkFunction {
    pub name: String,
    pub flags: u32,
    pub params: Vec<SdkParam>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SdkAggregate {
    pub kind: AggregateKind,
    /// Immediate reflection metaclass label, such as `Class`,
    /// `AnimBlueprintGeneratedClass`, or `UserDefinedStruct`.
    pub metaclass: String,
    pub package: String,
    /// Reflection identity without a generated C++ prefix.
    pub name: String,
    pub cpp_name: String,
    pub super_cpp_name: Option<String>,
    pub super_size: u32,
    pub size: u32,
    pub alignment: u32,
    pub properties: Vec<SdkProperty>,
    pub functions: Vec<SdkFunction>,
}

impl SdkAggregate {
    pub fn identity(&self) -> AggregateIdentity {
        AggregateIdentity {
            package: self.package.clone(),
            owner_kind: self.kind,
            owner: self.name.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SdkEnum {
    pub package: String,
    pub name: String,
    pub cpp_name: String,
    pub variants: Vec<(String, i64)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SdkPackage {
    pub classes: Vec<SdkAggregate>,
    pub structs: Vec<SdkAggregate>,
    pub enums: Vec<SdkEnum>,
}

fn default_declaration_relationships(
    packages: &BTreeMap<String, SdkPackage>,
) -> Vec<SdkDeclarationRelationship> {
    let mut relationships = Vec::new();
    for aggregate in packages
        .values()
        .flat_map(|package| package.classes.iter().chain(package.structs.iter()))
    {
        let aggregate_source = SdkDeclarationIdentity::Aggregate(aggregate.identity());
        relationships.push(if aggregate.super_cpp_name.is_none() {
            SdkDeclarationRelationship::absent(
                SdkDeclarationRelationshipKind::Extends,
                aggregate_source.clone(),
            )
        } else {
            SdkDeclarationRelationship::missing(
                SdkDeclarationRelationshipKind::Extends,
                aggregate_source.clone(),
                "non-null immediate super lacks an exact package/kind/reflection-name identity; perform a new live semantic capture",
            )
        });
        relationships.push(match aggregate.kind {
            AggregateKind::Struct => SdkDeclarationRelationship::absent(
                SdkDeclarationRelationshipKind::Implements,
                aggregate_source,
            ),
            AggregateKind::Class => SdkDeclarationRelationship::unsupported(
                SdkDeclarationRelationshipKind::Implements,
                aggregate_source,
                "the active capture authority did not supply admissible UClass interface evidence",
            ),
        });
        for function in &aggregate.functions {
            relationships.push(SdkDeclarationRelationship::unsupported(
                SdkDeclarationRelationshipKind::Overrides,
                SdkDeclarationIdentity::Function(SdkFunctionIdentity {
                    owner: aggregate.identity(),
                    name: function.name.clone(),
                }),
                "the active capture did not supply an exact function-level super relationship",
            ));
        }
    }
    relationships
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdkNameEntry {
    pub index: i32,
    pub name: String,
    pub status: crate::names::NameWalkStatus,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdkObjectEntry {
    pub index: i32,
    pub address: u64,
    pub class: String,
    pub full_name: String,
    pub status: crate::objects::ObjectWalkStatus,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SdkProvenance {
    pub build: BuildIdentity,
    pub capture_id: CaptureId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewedCodeIdentity {
    pub section_name: String,
    pub rva: u32,
    pub size: u32,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewedModuleIdentity {
    pub timestamp: u32,
    pub image_size: u32,
    pub code: ReviewedCodeIdentity,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewedBuildPinnedAuthority {
    pub definition_id: String,
    pub definition_version: u32,
    pub module: ReviewedModuleIdentity,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SdkAuthorityModel {
    #[default]
    CurrentInvocationSemantic,
    ReviewedBuildPinned {
        binding: ReviewedBuildPinnedAuthority,
    },
}

impl SdkAuthorityModel {
    pub fn label(&self) -> &'static str {
        match self {
            Self::CurrentInvocationSemantic => "Current-Invocation Semantic Authority",
            Self::ReviewedBuildPinned { .. } => "Reviewed Build-Pinned SDK Authority",
        }
    }

    pub fn reviewed_build_binding(&self) -> Option<&ReviewedBuildPinnedAuthority> {
        match self {
            Self::CurrentInvocationSemantic => None,
            Self::ReviewedBuildPinned { binding } => Some(binding),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SdkCapabilities {
    pub browse_declarations: bool,
    pub canonical_presentation: bool,
    pub select_reflected_properties: bool,
    pub edit_selected_layout: bool,
    pub save_manifest: bool,
    pub publish_reflected_properties: bool,
    pub publish_bootstrap_outputs: bool,
    pub select_runtime_targets: bool,
    pub publish_runtime_outputs: bool,
}

impl From<&SdkAuthorityModel> for SdkCapabilities {
    fn from(authority: &SdkAuthorityModel) -> Self {
        match authority {
            SdkAuthorityModel::CurrentInvocationSemantic => Self {
                browse_declarations: true,
                canonical_presentation: false,
                select_reflected_properties: true,
                edit_selected_layout: true,
                save_manifest: true,
                publish_reflected_properties: true,
                publish_bootstrap_outputs: true,
                select_runtime_targets: true,
                publish_runtime_outputs: true,
            },
            SdkAuthorityModel::ReviewedBuildPinned { .. } => Self {
                browse_declarations: true,
                canonical_presentation: true,
                select_reflected_properties: true,
                edit_selected_layout: true,
                save_manifest: true,
                publish_reflected_properties: true,
                publish_bootstrap_outputs: false,
                select_runtime_targets: false,
                publish_runtime_outputs: false,
            },
        }
    }
}

impl Default for SdkProvenance {
    fn default() -> Self {
        Self {
            build: BuildIdentity {
                game_version: "unknown".into(),
                module: crate::engine::ModuleIdentity {
                    timestamp: 0,
                    image_size: 0,
                },
            },
            capture_id: CaptureId::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SdkSnapshot {
    pub schema_version: u32,
    pub authority_model: SdkAuthorityModel,
    pub provenance: SdkProvenance,
    /// The accepted runtime epoch. Base SDK checkpoints and reviewed pinned
    /// indexes have no runtime refresh identity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime_refresh_id: Option<RuntimeRefreshId>,
    pub packages: BTreeMap<String, SdkPackage>,
    pub declaration_relationships: Vec<SdkDeclarationRelationship>,
    #[serde(default)]
    pub enum_references: Vec<SdkEnumReference>,
    #[serde(default)]
    pub bootstrap_discoveries: Vec<BootstrapDiscoveryRecord>,
    pub registry_walks: Vec<RegistryWalkRecord>,
    #[serde(default)]
    pub runtime_discoveries: Vec<RuntimeDiscoveryRecord>,
    #[serde(default)]
    pub runtime_request: crate::runtime_selection::RuntimeDiscoveryRequest,
    #[serde(default)]
    pub runtime_target_outcomes: Vec<crate::runtime_selection::RuntimeTargetOutcomeRecord>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SdkSnapshotWire {
    schema_version: u32,
    #[serde(default)]
    authority_model: Option<Box<serde_json::value::RawValue>>,
    #[serde(default)]
    provenance: SdkProvenance,
    #[serde(default)]
    runtime_refresh_id: Option<RuntimeRefreshId>,
    #[serde(default)]
    packages: BTreeMap<String, SdkPackage>,
    #[serde(default)]
    declaration_relationships: Vec<SdkDeclarationRelationship>,
    #[serde(default)]
    enum_references: Vec<SdkEnumReference>,
    #[serde(default)]
    bootstrap_discoveries: Vec<BootstrapDiscoveryRecord>,
    #[serde(default)]
    registry_walks: Vec<RegistryWalkRecord>,
    #[serde(default)]
    runtime_discoveries: Vec<RuntimeDiscoveryRecord>,
    #[serde(default)]
    runtime_request: crate::runtime_selection::RuntimeDiscoveryRequest,
    #[serde(default)]
    runtime_target_outcomes: Vec<crate::runtime_selection::RuntimeTargetOutcomeRecord>,
}

fn registry_count(count: usize) -> u32 {
    count.try_into().unwrap_or(u32::MAX)
}

fn empty_complete_registry_walks() -> Vec<RegistryWalkRecord> {
    [RegistryRole::GNames, RegistryRole::GObjects]
        .into_iter()
        .map(|role| RegistryWalkRecord {
            role,
            completeness: RegistryTraversalCompleteness::CompleteWalk,
            accounting: RegistryWalkAccounting {
                reported: 0,
                accounted: 0,
                accepted: 0,
            },
        })
        .collect()
}

fn complete_registry_walks(registries: &CapturedRegistries) -> Vec<RegistryWalkRecord> {
    vec![
        RegistryWalkRecord {
            role: RegistryRole::GNames,
            completeness: RegistryTraversalCompleteness::CompleteWalk,
            accounting: RegistryWalkAccounting {
                reported: registry_count(registries.names.len()),
                accounted: registry_count(registries.names.len()),
                accepted: registry_count(
                    registries
                        .names
                        .iter()
                        .filter(|entry| entry.status == crate::names::NameWalkStatus::Accepted)
                        .count(),
                ),
            },
        },
        RegistryWalkRecord {
            role: RegistryRole::GObjects,
            completeness: RegistryTraversalCompleteness::CompleteWalk,
            accounting: RegistryWalkAccounting {
                reported: registry_count(registries.objects.len()),
                accounted: registry_count(registries.objects.len()),
                accepted: registry_count(
                    registries
                        .objects
                        .iter()
                        .filter(|entry| entry.status == crate::objects::ObjectWalkStatus::Accepted)
                        .count(),
                ),
            },
        },
    ]
}

impl Default for SdkSnapshot {
    fn default() -> Self {
        Self {
            schema_version: SDK_INDEX_SCHEMA_VERSION,
            authority_model: SdkAuthorityModel::default(),
            provenance: SdkProvenance::default(),
            runtime_refresh_id: None,
            packages: BTreeMap::new(),
            declaration_relationships: Vec::new(),
            enum_references: Vec::new(),
            bootstrap_discoveries: Vec::new(),
            registry_walks: empty_complete_registry_walks(),
            runtime_discoveries: Vec::new(),
            runtime_request: crate::runtime_selection::RuntimeDiscoveryRequest::empty(),
            runtime_target_outcomes: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CapturedRegistries {
    pub names: Vec<SdkNameEntry>,
    pub objects: Vec<SdkObjectEntry>,
}

pub struct CaptureInput {
    pub provenance: SdkProvenance,
    pub packages: BTreeMap<String, SdkPackage>,
    pub bootstrap_discoveries: Vec<BootstrapDiscoveryRecord>,
    pub runtime_discoveries: Vec<RuntimeDiscoveryRecord>,
    pub registries: CapturedRegistries,
}

#[derive(Debug)]
pub struct CaptureResult {
    pub snapshot: SdkSnapshot,
    pub registries: CapturedRegistries,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SdkSelector {
    pub package: String,
    pub owner_kind: AggregateKind,
    pub owner: String,
    pub property: String,
}

#[derive(Debug, Clone, Copy)]
pub struct ResolvedProperty<'a> {
    pub property: &'a SdkProperty,
}

#[derive(Debug, Clone, Default)]
pub struct RequestedOutputs {
    pub cpp_directory: Option<PathBuf>,
    pub index_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Artifacts {
    pub cpp_directory: Option<PathBuf>,
    pub index_path: Option<PathBuf>,
}

#[cfg(test)]
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct SdkDeclarationSection<'a> {
    pub aggregate: &'a SdkAggregate,
    pub inheritance_distance: usize,
    pub ancestor_chain: Vec<AggregateIdentity>,
}

impl SdkSnapshot {
    /// Atomically binds every in-memory runtime outcome to one refresh epoch.
    ///
    /// Capture code normally stamps records as they are produced. This helper
    /// is also used when a complete scripted/test candidate is adopted as one
    /// refresh attempt.
    #[cfg(test)]
    pub(crate) fn bind_runtime_refresh_epoch(&mut self, refresh_id: RuntimeRefreshId) {
        self.runtime_refresh_id = Some(refresh_id.clone());
        for discovery in &mut self.runtime_discoveries {
            discovery.runtime_refresh_id = Some(refresh_id.clone());
        }
        for outcome in &mut self.runtime_target_outcomes {
            outcome.runtime_refresh_id = Some(refresh_id.clone());
        }
    }

    /// Verify the enriched same-attachment checkpoint used by detached
    /// Runtime Publication Selection. The durable base SDK checkpoint remains
    /// valid with an empty request before eager runtime work begins.
    pub fn verify_eager_runtime_accounting(&self) -> anyhow::Result<()> {
        self.verify()?;
        let expected = crate::runtime_selection::RuntimeDiscoveryRequest::all_supported();
        if self.runtime_request != expected {
            anyhow::bail!(
                "enriched SDK index does not retain the canonical all-supported eager runtime capture request"
            );
        }
        let attempted = self
            .runtime_target_outcomes
            .iter()
            .map(|outcome| outcome.target)
            .collect::<BTreeSet<_>>();
        if attempted != expected.selected_targets
            || self.runtime_target_outcomes.len() != expected.selected_targets.len()
        {
            anyhow::bail!(
                "enriched SDK index does not retain exactly one typed outcome for every supported runtime target"
            );
        }
        Ok(())
    }

    pub fn capture(mut input: CaptureInput) -> CaptureResult {
        let mut diagnostics = Vec::new();
        for (package_name, package) in &mut input.packages {
            for aggregate in package.classes.iter_mut().chain(package.structs.iter_mut()) {
                if aggregate.package != *package_name {
                    diagnostics.push(format!(
                        "aggregate {} was regrouped from {} to {}",
                        aggregate.name, aggregate.package, package_name
                    ));
                    aggregate.package = package_name.clone();
                }
                aggregate.properties.sort_by(|left, right| {
                    (left.offset, left.bool_mask.unwrap_or(0), &left.name).cmp(&(
                        right.offset,
                        right.bool_mask.unwrap_or(0),
                        &right.name,
                    ))
                });
            }
            package.classes.sort_by(|a, b| a.cpp_name.cmp(&b.cpp_name));
            package.structs.sort_by(|a, b| a.cpp_name.cmp(&b.cpp_name));
            package.enums.sort_by(|a, b| a.cpp_name.cmp(&b.cpp_name));
        }
        input.registries.names.sort_by_key(|entry| entry.index);
        input.registries.objects.sort_by_key(|entry| entry.index);
        let registry_walks = complete_registry_walks(&input.registries);
        let declaration_relationships = default_declaration_relationships(&input.packages);
        let mut snapshot = Self {
            schema_version: SDK_INDEX_SCHEMA_VERSION,
            authority_model: SdkAuthorityModel::CurrentInvocationSemantic,
            provenance: input.provenance,
            runtime_refresh_id: None,
            packages: input.packages,
            declaration_relationships,
            enum_references: Vec::new(),
            bootstrap_discoveries: input.bootstrap_discoveries,
            registry_walks,
            runtime_discoveries: input.runtime_discoveries,
            runtime_request: crate::runtime_selection::RuntimeDiscoveryRequest::empty(),
            runtime_target_outcomes: Vec::new(),
        };
        snapshot.normalize_property_types();
        snapshot.enum_references = derive_enum_references(&snapshot.packages);
        CaptureResult {
            snapshot,
            registries: input.registries,
            diagnostics,
        }
    }

    fn normalize_property_types(&mut self) {
        let mut by_cpp_name = BTreeMap::<String, Vec<AggregateIdentity>>::new();
        for aggregate in self.aggregates() {
            by_cpp_name
                .entry(aggregate.cpp_name.clone())
                .or_default()
                .push(aggregate.identity());
        }
        for package in self.packages.values_mut() {
            for aggregate in package.classes.iter_mut().chain(package.structs.iter_mut()) {
                for property in &mut aggregate.properties {
                    property.normalized_type = normalize_type(property, &by_cpp_name);
                }
            }
        }
    }

    #[cfg(test)]
    pub fn enum_reference_for(&self, source: &SdkPropertyIdentity) -> Option<SdkEnumReference> {
        if self.schema_version == SDK_INDEX_SCHEMA_VERSION {
            return self
                .enum_references
                .iter()
                .find(|reference| reference.source == *source)
                .cloned();
        }
        None
    }

    pub(crate) fn enum_references_for_navigation(&self) -> Vec<SdkEnumReference> {
        if self.schema_version == SDK_INDEX_SCHEMA_VERSION {
            self.enum_references.clone()
        } else {
            Vec::new()
        }
    }

    pub fn aggregates(&self) -> impl Iterator<Item = &SdkAggregate> {
        self.packages
            .values()
            .flat_map(|package| package.classes.iter().chain(package.structs.iter()))
    }

    pub fn aggregate(&self, identity: &AggregateIdentity) -> Option<&SdkAggregate> {
        let package = self.packages.get(&identity.package)?;
        let aggregates = match identity.owner_kind {
            AggregateKind::Class => &package.classes,
            AggregateKind::Struct => &package.structs,
        };
        aggregates
            .iter()
            .find(|aggregate| aggregate.name == identity.owner)
    }

    pub fn exact_matches(&self, selector: &SdkSelector) -> Vec<ResolvedProperty<'_>> {
        let identity = AggregateIdentity {
            package: selector.package.clone(),
            owner_kind: selector.owner_kind,
            owner: selector.owner.clone(),
        };
        self.aggregate(&identity)
            .into_iter()
            .flat_map(|aggregate| {
                aggregate
                    .properties
                    .iter()
                    .filter(|property| property.name == selector.property)
                    .map(|property| ResolvedProperty { property })
            })
            .collect()
    }

    #[cfg(test)]
    pub fn declaration_sections(
        &self,
        identity: &AggregateIdentity,
    ) -> Vec<SdkDeclarationSection<'_>> {
        let mut sections = Vec::new();
        let mut current = identity.clone();
        let mut chain = Vec::new();
        let mut seen = BTreeSet::new();
        while seen.insert(current.clone()) {
            let Some(aggregate) = self.aggregate(&current) else {
                break;
            };
            chain.push(current.clone());
            sections.push(SdkDeclarationSection {
                aggregate,
                inheritance_distance: chain.len() - 1,
                ancestor_chain: chain.clone(),
            });
            let Some(super_identity) = self.resolved_immediate_super(&current) else {
                break;
            };
            current = super_identity.clone();
        }
        sections
    }

    pub fn relationships(
        &self,
        source: &SdkDeclarationIdentity,
        kind: SdkDeclarationRelationshipKind,
    ) -> Vec<&SdkDeclarationRelationship> {
        self.declaration_relationships
            .iter()
            .filter(|relationship| relationship.source == *source && relationship.kind == kind)
            .collect()
    }

    #[cfg(test)]
    pub fn replace_relationships(
        &mut self,
        source: &SdkDeclarationIdentity,
        kind: SdkDeclarationRelationshipKind,
        replacements: Vec<SdkDeclarationRelationship>,
    ) {
        self.declaration_relationships
            .retain(|relationship| relationship.source != *source || relationship.kind != kind);
        self.declaration_relationships.extend(replacements);
    }

    #[cfg(test)]
    pub(crate) fn populate_test_declaration_relationships(&mut self) {
        self.declaration_relationships = default_declaration_relationships(&self.packages);
    }

    #[cfg(test)]
    pub(crate) fn populate_test_enum_references(&mut self) {
        self.enum_references = derive_enum_references(&self.packages);
    }

    pub fn resolved_immediate_super(
        &self,
        identity: &AggregateIdentity,
    ) -> Option<&AggregateIdentity> {
        let source = SdkDeclarationIdentity::Aggregate(identity.clone());
        let relationship = self
            .relationships(&source, SdkDeclarationRelationshipKind::Extends)
            .into_iter()
            .next()?;
        match relationship.outcome.resolved_target()? {
            SdkDeclarationIdentity::Aggregate(target) => Some(target),
            SdkDeclarationIdentity::Function(_) => None,
        }
    }

    pub(crate) fn finalize_captured_declaration_relationships(&mut self) -> anyhow::Result<()> {
        let declarations = self.declaration_identities()?;
        for relationship in &mut self.declaration_relationships {
            let unresolved = match &relationship.outcome {
                SdkDeclarationRelationshipOutcome::Resolved { target }
                    if !declarations.contains(target) =>
                {
                    Some(target.clone())
                }
                _ => None,
            };
            if let Some(target) = unresolved {
                relationship.outcome = SdkDeclarationRelationshipOutcome::Missing {
                    diagnostic: format!(
                        "captured exact endpoint {target} was omitted from the verified SDK declaration set"
                    ),
                };
            }
        }

        for kind in [
            SdkDeclarationRelationshipKind::Extends,
            SdkDeclarationRelationshipKind::Overrides,
        ] {
            let edges = self
                .declaration_relationships
                .iter()
                .filter(|relationship| relationship.kind == kind)
                .filter_map(|relationship| {
                    relationship
                        .outcome
                        .resolved_target()
                        .cloned()
                        .map(|target| (relationship.source.clone(), target))
                })
                .collect::<BTreeMap<_, _>>();
            let mut cyclic = BTreeMap::<SdkDeclarationIdentity, Vec<SdkDeclarationIdentity>>::new();
            for start in edges.keys() {
                let mut path = Vec::<SdkDeclarationIdentity>::new();
                let mut positions = BTreeMap::<SdkDeclarationIdentity, usize>::new();
                let mut current = start.clone();
                while let Some(next) = edges.get(&current) {
                    if let Some(position) = positions.get(&current).copied() {
                        let chain = path[position..].to_vec();
                        for member in &chain {
                            cyclic.insert(member.clone(), chain.clone());
                        }
                        break;
                    }
                    positions.insert(current.clone(), path.len());
                    path.push(current);
                    current = next.clone();
                }
            }
            for relationship in &mut self.declaration_relationships {
                if relationship.kind == kind
                    && let Some(chain) = cyclic.get(&relationship.source)
                {
                    relationship.outcome = SdkDeclarationRelationshipOutcome::Cyclic {
                        chain: chain.clone(),
                        diagnostic: format!(
                            "captured {kind} relationship contains an exact declaration cycle"
                        ),
                    };
                }
            }
        }
        self.verify_declaration_relationships()
    }

    fn declaration_identities(&self) -> anyhow::Result<BTreeSet<SdkDeclarationIdentity>> {
        let mut declarations = BTreeSet::new();
        for aggregate in self.aggregates() {
            let identity = aggregate.identity();
            if !declarations.insert(SdkDeclarationIdentity::Aggregate(identity.clone())) {
                anyhow::bail!("SDK index contains duplicate owner identity {identity}");
            }
            for function in &aggregate.functions {
                let identity = SdkFunctionIdentity {
                    owner: identity.clone(),
                    name: function.name.clone(),
                };
                if !declarations.insert(SdkDeclarationIdentity::Function(identity.clone())) {
                    anyhow::bail!("SDK index contains duplicate function identity {identity}");
                }
            }
        }
        Ok(declarations)
    }

    fn verify_declaration_relationships(&self) -> anyhow::Result<()> {
        let declarations = self.declaration_identities()?;
        let mut grouped = BTreeMap::<
            (SdkDeclarationIdentity, SdkDeclarationRelationshipKind),
            Vec<&SdkDeclarationRelationship>,
        >::new();
        for relationship in &self.declaration_relationships {
            if !declarations.contains(&relationship.source) {
                anyhow::bail!(
                    "SDK Declaration Relationship has unknown source {}",
                    relationship.source
                );
            }
            validate_relationship_identity_kind(relationship.kind, &relationship.source, true)?;
            validate_relationship_outcome(relationship, &declarations)?;
            grouped
                .entry((relationship.source.clone(), relationship.kind))
                .or_default()
                .push(relationship);
        }

        for declaration in &declarations {
            let required = match declaration {
                SdkDeclarationIdentity::Aggregate(_) => [
                    SdkDeclarationRelationshipKind::Extends,
                    SdkDeclarationRelationshipKind::Implements,
                ]
                .as_slice(),
                SdkDeclarationIdentity::Function(_) => {
                    [SdkDeclarationRelationshipKind::Overrides].as_slice()
                }
            };
            for kind in required {
                let records = grouped
                    .get(&(declaration.clone(), *kind))
                    .map(Vec::as_slice)
                    .unwrap_or_default();
                if records.is_empty() {
                    anyhow::bail!(
                        "SDK index is missing the {kind} relationship state for {declaration}; perform a new live semantic capture"
                    );
                }
                if records.len() > 1
                    && (*kind != SdkDeclarationRelationshipKind::Implements
                        || records.iter().any(|record| {
                            !matches!(
                                record.outcome,
                                SdkDeclarationRelationshipOutcome::Resolved { .. }
                            )
                        }))
                {
                    anyhow::bail!(
                        "SDK index contains incompatible duplicate {kind} relationship states for {declaration}"
                    );
                }
                if records.len() > 1 {
                    let targets = records
                        .iter()
                        .filter_map(|record| record.outcome.resolved_target())
                        .collect::<BTreeSet<_>>();
                    if targets.len() != records.len() {
                        anyhow::bail!(
                            "SDK index contains duplicate {kind} targets for {declaration}"
                        );
                    }
                }
            }
        }

        for aggregate in self.aggregates() {
            let start = aggregate.identity();
            let source = SdkDeclarationIdentity::Aggregate(start.clone());
            if let Some(relationship) = grouped
                .get(&(source, SdkDeclarationRelationshipKind::Extends))
                .and_then(|records| records.first())
            {
                match &relationship.outcome {
                    SdkDeclarationRelationshipOutcome::Resolved {
                        target: SdkDeclarationIdentity::Aggregate(target),
                    } => {
                        let target = self
                            .aggregate(target)
                            .expect("relationship endpoint validation requires exact aggregate");
                        if aggregate.super_cpp_name.as_deref() != Some(target.cpp_name.as_str()) {
                            anyhow::bail!(
                                "aggregate {start} display super {:?} is not bound to exact extends target {} ({})",
                                aggregate.super_cpp_name,
                                target.identity(),
                                target.cpp_name
                            );
                        }
                    }
                    SdkDeclarationRelationshipOutcome::Absent
                        if aggregate.super_cpp_name.is_some() =>
                    {
                        anyhow::bail!(
                            "aggregate {start} records a null root super but retains display super {:?}",
                            aggregate.super_cpp_name
                        );
                    }
                    _ => {}
                }
            }
            let mut current = start.clone();
            let mut seen = BTreeSet::new();
            loop {
                if !seen.insert(current.clone()) {
                    anyhow::bail!(
                        "resolved extends relationships contain a cycle at {current}; capture must store a typed cyclic outcome instead"
                    );
                }
                let Some(next) = self.resolved_immediate_super(&current).cloned() else {
                    break;
                };
                current = next;
            }
        }
        Ok(())
    }

    pub fn write_index(&self, path: &Path) -> anyhow::Result<()> {
        self.verify()?;
        let contents = serde_json::to_vec_pretty(self)?;
        atomic_write(path, &contents).with_context(|| format!("write SDK index {}", path.display()))
    }

    pub fn load(index: &Path) -> anyhow::Result<Self> {
        Self::load_with_stages(index, |_| {})
    }

    pub fn load_with_stages(
        index: &Path,
        mut report: impl FnMut(SdkLoadStage),
    ) -> anyhow::Result<Self> {
        report(SdkLoadStage::Reading);
        let contents =
            std::fs::read(index).with_context(|| format!("read SDK index {}", index.display()))?;
        // Deserialize the wire envelope and all typed data in one pass. Schema
        // and authority validation then run over that exact typed value; no
        // second full JSON DOM is retained alongside the snapshot.
        report(SdkLoadStage::Deserializing);
        let wire: SdkSnapshotWire = serde_json::from_slice(&contents).map_err(|error| {
            let diagnostic = error.to_string();
            if diagnostic.contains("missing field `schema_version`") {
                anyhow::anyhow!("SDK index does not contain a numeric schema_version")
            } else {
                anyhow::anyhow!(error).context(format!("parse SDK index {}", index.display()))
            }
        })?;
        match wire.schema_version {
            2..=11 => anyhow::bail!(
                "SDK index schema {} contains legacy or post-hoc bootstrap evidence and lacks mandatory exact SDK declaration relationships, complete GObjects item pointer decoding, or exact reflected property names/classes; run a new live semantic capture (dumper sdk-dump --sdk-index \"{}\") before offline generation",
                wire.schema_version,
                index.display()
            ),
            12 => anyhow::bail!(
                "SDK index schema 12 predates the required authority_model discriminator and cannot be promoted; recapture with the current Dumper before offline generation (semantic: dumper sdk-dump --sdk-index \"{}\", pinned: dumper run --output <DIRECTORY>)",
                index.display()
            ),
            13 => anyhow::bail!(
                "SDK index schema 13 predates the typed ActorsForGC native-tail runtime target and cannot be promoted; recapture with the current Dumper before offline generation"
            ),
            14..=17 => anyhow::bail!(
                "SDK index schema {} cannot express the required registry roles/layouts, coordinate kinds, bounded-probe scope, and complete-walk accounting; recapture with the current Dumper before offline generation",
                wire.schema_version
            ),
            18 => anyhow::bail!(
                "SDK index schema 18 cannot distinguish the root SDK capture from one coherent Runtime Catalog Refresh epoch; recapture or regenerate with the current Dumper before offline generation"
            ),
            SDK_INDEX_SCHEMA_VERSION => {}
            schema => anyhow::bail!(
                "unsupported SDK index schema {schema} (expected {SDK_INDEX_SCHEMA_VERSION})"
            ),
        }
        let authority_wire = wire.authority_model.as_ref().with_context(|| {
            format!(
                "SDK index schema {SDK_INDEX_SCHEMA_VERSION} is missing the required authority_model discriminator; recapture the managed artifact set"
            )
        })?;
        let authority_model = serde_json::from_str::<SdkAuthorityModel>(authority_wire.get())
            .map_err(|error| {
                anyhow::anyhow!(
                    "SDK index authority_model is unsupported; recapture with a Dumper that emits schema {SDK_INDEX_SCHEMA_VERSION}: {error}"
                )
            })?;
        let mut snapshot = Self {
            schema_version: wire.schema_version,
            authority_model,
            provenance: wire.provenance,
            runtime_refresh_id: wire.runtime_refresh_id,
            packages: wire.packages,
            declaration_relationships: wire.declaration_relationships,
            enum_references: wire.enum_references,
            bootstrap_discoveries: wire.bootstrap_discoveries,
            registry_walks: wire.registry_walks,
            runtime_discoveries: wire.runtime_discoveries,
            runtime_request: wire.runtime_request,
            runtime_target_outcomes: wire.runtime_target_outcomes,
        };
        // Normalized boundaries and targets are derived from the captured C++
        // declarations and aggregate identities. Re-derive them on load so a
        // current-schema index captured by an older normalizer gains fixes
        // without importing any post-capture numeric or pointer-recipe input.
        report(SdkLoadStage::Normalizing);
        snapshot.normalize_property_types();
        report(SdkLoadStage::Verifying);
        snapshot.verify()?;
        Ok(snapshot)
    }

    pub fn verify(&self) -> anyhow::Result<()> {
        if matches!(self.schema_version, 2..=11) {
            anyhow::bail!(
                "SDK index schema {} contains legacy or post-hoc bootstrap evidence and lacks mandatory exact SDK declaration relationships, complete GObjects item pointer decoding, or exact reflected property names/classes; it cannot be promoted and a new live semantic capture is required",
                self.schema_version
            );
        }
        if self.schema_version == 12 {
            anyhow::bail!(
                "SDK index schema 12 predates the required authority_model discriminator; it cannot be promoted and a new capture is required"
            );
        }
        if self.schema_version == 13 {
            anyhow::bail!(
                "SDK index schema 13 predates the typed ActorsForGC native-tail runtime target; it cannot be promoted and a new capture is required"
            );
        }
        if matches!(self.schema_version, 14..=17) {
            anyhow::bail!(
                "SDK index schema {} cannot express the required registry roles/layouts, coordinate kinds, bounded-probe scope, and complete-walk accounting; it cannot be promoted and a new capture is required",
                self.schema_version
            );
        }
        if self.schema_version == 18 {
            anyhow::bail!(
                "SDK index schema 18 cannot distinguish the root SDK capture from one coherent Runtime Catalog Refresh epoch; it cannot be promoted and a new capture is required"
            );
        }
        if self.schema_version != SDK_INDEX_SCHEMA_VERSION {
            anyhow::bail!(
                "unsupported SDK index schema {} (expected {})",
                self.schema_version,
                SDK_INDEX_SCHEMA_VERSION
            );
        }
        self.verify_declaration_relationships()?;
        self.verify_enum_references()?;
        self.provenance.build.validate()?;
        self.provenance.capture_id.validate()?;
        if let Some(refresh_id) = &self.runtime_refresh_id {
            refresh_id.validate()?;
        }
        self.verify_registry_walks()?;
        match &self.authority_model {
            SdkAuthorityModel::CurrentInvocationSemantic => {
                let has_runtime_epoch = !self.runtime_discoveries.is_empty()
                    || !self.runtime_target_outcomes.is_empty();
                if has_runtime_epoch != self.runtime_refresh_id.is_some() {
                    anyhow::bail!(
                        "current-invocation SDK index must bind all accepted runtime records to exactly one runtime refresh identity"
                    );
                }
            }
            SdkAuthorityModel::ReviewedBuildPinned { binding } => {
                crate::pinned_sdk::validate_index_authority_binding(binding, &self.provenance)?;
                if !self.bootstrap_discoveries.is_empty()
                    || !self.runtime_discoveries.is_empty()
                    || self.runtime_request
                        != crate::runtime_selection::RuntimeDiscoveryRequest::empty()
                    || !self.runtime_target_outcomes.is_empty()
                    || self.runtime_refresh_id.is_some()
                {
                    anyhow::bail!(
                        "reviewed_build_pinned SDK index contains forbidden Bootstrap Discovery, Runtime Discovery, runtime refresh identity, runtime request, or runtime outcome records; recapture the pinned managed artifact set"
                    );
                }
            }
        }
        let mut bootstrap_ids = BTreeSet::new();
        for discovery in &self.bootstrap_discoveries {
            if bootstrap_ids.contains(&discovery.id()) {
                anyhow::bail!(
                    "SDK index contains duplicate bootstrap discovery {:?}",
                    discovery.id()
                );
            }
            for dependency in discovery.dependencies() {
                match &dependency.discovery {
                    DiscoveryReference::Bootstrap(id) if bootstrap_ids.contains(id) => {}
                    _ => anyhow::bail!(
                        "bootstrap discovery {:?} dependency {:?} was not accepted before consumption",
                        discovery.id(),
                        dependency.discovery
                    ),
                }
            }
            discovery.validate(&self.provenance)?;
            bootstrap_ids.insert(discovery.id());
        }
        let mut runtime_ids = BTreeSet::new();
        for discovery in &self.runtime_discoveries {
            if discovery.runtime_refresh_id.as_ref() != self.runtime_refresh_id.as_ref() {
                anyhow::bail!(
                    "runtime discovery {:?} has a stale or mismatched runtime refresh identity",
                    discovery.id
                );
            }
            if runtime_ids.contains(&discovery.id) {
                anyhow::bail!(
                    "SDK index contains duplicate runtime discovery {:?}",
                    discovery.id
                );
            }
            for dependency in &discovery.dependencies {
                let available = match &dependency.discovery {
                    DiscoveryReference::Bootstrap(id) => bootstrap_ids.contains(id),
                    DiscoveryReference::Runtime(id) => runtime_ids.contains(id),
                    DiscoveryReference::ExactDeclaration(selector) => {
                        self.exact_matches(selector).len() == 1
                    }
                };
                if !available {
                    anyhow::bail!(
                        "runtime discovery {:?} dependency {:?} was not accepted before consumption",
                        discovery.id,
                        dependency.discovery
                    );
                }
            }
            discovery.validate(&self.provenance)?;
            if let (
                RuntimeOffsetId::ActorsForGc,
                Some(RuntimeDiscoveryValue::ArrayField { field_offset, .. }),
            ) = (discovery.id, discovery.outcome.value())
            {
                let level = self
                    .aggregate(&AggregateIdentity {
                        package: "Engine".into(),
                        owner_kind: AggregateKind::Class,
                        owner: "Level".into(),
                    })
                    .context("ActorsForGC discovery requires the exact Engine.Level aggregate")?;
                let reflected_end = level
                    .size
                    .checked_add(7)
                    .map(|size| size & !7)
                    .context("Engine.Level reflected PropertiesSize alignment overflowed")?;
                if *field_offset < reflected_end || *field_offset % 8 != 0 {
                    anyhow::bail!(
                        "ActorsForGC field offset 0x{field_offset:X} is not an aligned native-tail field at or beyond Engine.Level reflected PropertiesSize 0x{:X}",
                        level.size
                    );
                }
            }
            runtime_ids.insert(discovery.id);
        }
        self.runtime_request.validate()?;
        let mut target_ids = BTreeSet::new();
        for outcome in &self.runtime_target_outcomes {
            if outcome.runtime_refresh_id.as_ref() != self.runtime_refresh_id.as_ref() {
                anyhow::bail!(
                    "Runtime Discovery Target {} has a stale or mismatched runtime refresh identity",
                    outcome.target.label()
                );
            }
            if !target_ids.insert(outcome.target) {
                anyhow::bail!(
                    "SDK index contains duplicate Runtime Discovery Target outcome {:?}",
                    outcome.target
                );
            }
            outcome.validate(
                &self.runtime_request,
                &self.provenance.build,
                &self.provenance.capture_id,
                &target_ids,
            )?;
            let discovery_is_unique = |id: RuntimeOffsetId| {
                self.runtime_discoveries
                    .iter()
                    .find(|record| record.id == id)
                    .is_some_and(|record| record.outcome.value().is_some())
            };
            if outcome.outcome.value().is_none()
                && outcome
                    .target
                    .required_discoveries()
                    .iter()
                    .all(|id| discovery_is_unique(*id))
            {
                anyhow::bail!(
                    "omitted target {:?} has a complete accepted runtime recipe",
                    outcome.target
                );
            }
            for blocker in &outcome.blocked_by {
                let unresolved = match blocker {
                    crate::runtime_selection::RuntimeTargetBlocker::Target(target) => target
                        .required_discoveries()
                        .iter()
                        .any(|id| !discovery_is_unique(*id)),
                    crate::runtime_selection::RuntimeTargetBlocker::Discovery(id) => {
                        !discovery_is_unique(*id)
                    }
                };
                if !unresolved {
                    anyhow::bail!(
                        "target {:?} cites blocker {blocker:?}, but that prerequisite is accepted",
                        outcome.target
                    );
                }
            }
            if let Some(recipe) = outcome.outcome.value() {
                for (id, target_path) in recipe.discovery_paths() {
                    let runtime = self
                        .runtime_discoveries
                        .iter()
                        .find(|record| record.id == id)
                        .ok_or_else(|| {
                            anyhow::anyhow!(
                                "accepted target {:?} cites missing runtime discovery {id:?}",
                                outcome.target
                            )
                        })?;
                    if runtime.outcome.value().is_none()
                        || runtime.path.as_ref() != Some(target_path)
                    {
                        anyhow::bail!(
                            "accepted target {:?} recipe does not exactly match runtime discovery {id:?}",
                            outcome.target
                        );
                    }
                }
            }
        }
        if !self.runtime_target_outcomes.is_empty()
            && target_ids != self.runtime_request.selected_targets
        {
            anyhow::bail!(
                "completed SDK index target outcomes do not exactly match the retained eager capture request"
            );
        }
        let mut owners = BTreeSet::new();
        let mut enums = BTreeSet::new();
        for (package_name, package) in &self.packages {
            if package_name.trim().is_empty() {
                anyhow::bail!("SDK index contains an empty package name");
            }
            for aggregate in package.classes.iter().chain(package.structs.iter()) {
                if aggregate.package != *package_name {
                    anyhow::bail!("SDK index aggregate package does not match its package key");
                }
                if aggregate.metaclass.trim().is_empty() {
                    anyhow::bail!("SDK index aggregate contains an empty reflection metaclass");
                }
                let identity = aggregate.identity();
                if !owners.insert(identity.clone()) {
                    anyhow::bail!("SDK index contains duplicate owner identity {identity:?}");
                }
                for property in &aggregate.properties {
                    let property_identity = (identity.clone(), property.name.clone());
                    if property.name.trim().is_empty()
                        || property.property_class.trim().is_empty()
                        || property.cpp_type.trim().is_empty()
                        || property.array_dim == 0
                        || property.element_size == 0
                        || property.size == 0
                    {
                        anyhow::bail!(
                            "SDK index contains a malformed property {property_identity:?}"
                        );
                    }
                    let property_end = property.offset.checked_add(property.size).with_context(|| {
                        format!(
                            "SDK index property layout overflows its exact owner for {property_identity:?}"
                        )
                    })?;
                    if property_end > aggregate.size {
                        anyhow::bail!(
                            "SDK index property {property_identity:?} ends at 0x{property_end:X}, beyond exact owner size 0x{:X}",
                            aggregate.size
                        );
                    }
                    if property.normalized_type.boundary == BoundaryKind::InlineStruct
                        && property
                            .normalized_type
                            .target
                            .as_ref()
                            .and_then(|target| self.aggregate(target))
                            .is_none()
                    {
                        anyhow::bail!(
                            "SDK index inline struct target is unresolved for {property_identity:?}"
                        );
                    }
                }
            }
            for enumeration in &package.enums {
                if enumeration.package != *package_name {
                    anyhow::bail!("SDK index enum package does not match its package key");
                }
                if enumeration.name.trim().is_empty() || enumeration.cpp_name.trim().is_empty() {
                    anyhow::bail!("SDK index contains a malformed enum declaration");
                }
                let identity = SdkEnumIdentity {
                    package: enumeration.package.clone(),
                    name: enumeration.name.clone(),
                };
                if !enums.insert(identity.clone()) {
                    anyhow::bail!("SDK index contains duplicate enum identity {identity}");
                }
            }
        }
        Ok(())
    }

    fn verify_registry_walks(&self) -> anyhow::Result<()> {
        let expected = [RegistryRole::GNames, RegistryRole::GObjects];
        if self.registry_walks.len() != expected.len() {
            anyhow::bail!(
                "SDK Snapshot must retain exactly one complete GNames Walk and one complete GObjects Walk"
            );
        }
        for (walk, role) in self.registry_walks.iter().zip(expected) {
            if walk.role != role || walk.completeness != RegistryTraversalCompleteness::CompleteWalk
            {
                anyhow::bail!(
                    "SDK Snapshot registry traversal order must be one complete GNames Walk followed by one complete GObjects Walk; bounded probes cannot satisfy this contract"
                );
            }
            if walk.accounting.accounted != walk.accounting.reported
                || walk.accounting.accepted > walk.accounting.accounted
            {
                anyhow::bail!(
                    "SDK Snapshot {:?} complete-walk accounting is inconsistent: reported={}, accounted={}, accepted={}",
                    role,
                    walk.accounting.reported,
                    walk.accounting.accounted,
                    walk.accounting.accepted
                );
            }
        }
        Ok(())
    }

    fn verify_enum_references(&self) -> anyhow::Result<()> {
        let expected = derive_enum_references(&self.packages);
        if self.enum_references != expected {
            anyhow::bail!(
                "SDK index enum references do not exactly match the captured raw property types and enum declarations; recapture the SDK index"
            );
        }
        let mut sources = BTreeSet::new();
        for reference in &self.enum_references {
            if !sources.insert(reference.source.clone()) {
                anyhow::bail!(
                    "SDK index contains duplicate enum reference evidence for {:?}",
                    reference.source
                );
            }
            match &reference.outcome {
                SdkEnumReferenceOutcome::Resolved { target } => {
                    if !self.packages.get(&target.package).is_some_and(|package| {
                        package
                            .enums
                            .iter()
                            .any(|enumeration| enumeration.name == target.name)
                    }) {
                        anyhow::bail!(
                            "SDK index enum reference resolves to missing exact target {target}"
                        );
                    }
                }
                SdkEnumReferenceOutcome::Missing { diagnostic } => {
                    if diagnostic.trim().is_empty() {
                        anyhow::bail!("missing enum reference outcome requires a diagnostic");
                    }
                }
                SdkEnumReferenceOutcome::Ambiguous {
                    candidates,
                    diagnostic,
                } => {
                    if candidates.len() < 2 || diagnostic.trim().is_empty() {
                        anyhow::bail!(
                            "ambiguous enum reference outcome requires multiple exact candidates and a diagnostic"
                        );
                    }
                }
            }
        }
        Ok(())
    }

    pub fn capabilities(&self) -> SdkCapabilities {
        SdkCapabilities::from(&self.authority_model)
    }

    pub fn emit_with_registries(
        &self,
        requested: RequestedOutputs,
        registries: Option<&CapturedRegistries>,
        canonical_catalog: &crate::canonical_names::ValidatedCanonicalCatalog,
    ) -> anyhow::Result<Artifacts> {
        let resolved_canonical = canonical_catalog
            .resolve(self)
            .context("resolve required Canonical Name Overlay before artifact emission")?;
        let mut artifacts = Artifacts::default();
        if let Some(directory) = requested.cpp_directory {
            crate::sdk_dump::emit_snapshot(self, registries, &directory)?;
            crate::sdk_dump::emit_canonical_snapshot(
                self,
                &resolved_canonical,
                &directory.join("DUMP_CANONICAL"),
            )?;
            resolved_canonical.write_sidecar(&directory.join("canonical-name-overlay.json"))?;
            artifacts.cpp_directory = Some(directory);
        } else {
            anyhow::bail!(
                "SDK artifact emission requires the raw and canonical C++ directories; index-only publication is unsupported"
            );
        }
        if let Some(path) = requested.index_path {
            self.write_index(&path)?;
            artifacts.index_path = Some(path);
        }
        Ok(artifacts)
    }
}

fn validate_relationship_identity_kind(
    kind: SdkDeclarationRelationshipKind,
    identity: &SdkDeclarationIdentity,
    source: bool,
) -> anyhow::Result<()> {
    let compatible = matches!(
        (kind, identity),
        (
            SdkDeclarationRelationshipKind::Extends | SdkDeclarationRelationshipKind::Implements,
            SdkDeclarationIdentity::Aggregate(_)
        ) | (
            SdkDeclarationRelationshipKind::Overrides,
            SdkDeclarationIdentity::Function(_)
        )
    );
    if !compatible {
        anyhow::bail!(
            "{kind} relationship has an incompatible {} identity {identity}",
            if source { "source" } else { "endpoint" }
        );
    }
    Ok(())
}

fn validate_relationship_outcome(
    relationship: &SdkDeclarationRelationship,
    declarations: &BTreeSet<SdkDeclarationIdentity>,
) -> anyhow::Result<()> {
    let validate_endpoint = |endpoint: &SdkDeclarationIdentity| -> anyhow::Result<()> {
        validate_relationship_identity_kind(relationship.kind, endpoint, false)?;
        if !declarations.contains(endpoint) {
            anyhow::bail!(
                "{} relationship from {} has unknown exact endpoint {endpoint}",
                relationship.kind,
                relationship.source
            );
        }
        Ok(())
    };
    let validate_diagnostic = |diagnostic: &str| -> anyhow::Result<()> {
        if diagnostic.trim().is_empty() {
            anyhow::bail!(
                "{} relationship {} outcome requires an actionable diagnostic",
                relationship.kind,
                relationship.outcome.status_name()
            );
        }
        Ok(())
    };
    match &relationship.outcome {
        SdkDeclarationRelationshipOutcome::Resolved { target } => validate_endpoint(target)?,
        SdkDeclarationRelationshipOutcome::Absent => {}
        SdkDeclarationRelationshipOutcome::Missing { diagnostic }
        | SdkDeclarationRelationshipOutcome::Unsupported { diagnostic } => {
            validate_diagnostic(diagnostic)?;
        }
        SdkDeclarationRelationshipOutcome::Ambiguous {
            candidates,
            diagnostic,
        } => {
            validate_diagnostic(diagnostic)?;
            let unique = candidates.iter().collect::<BTreeSet<_>>();
            if candidates.len() < 2 || unique.len() != candidates.len() {
                anyhow::bail!(
                    "ambiguous {} relationship from {} requires at least two distinct exact candidates",
                    relationship.kind,
                    relationship.source
                );
            }
            for candidate in candidates {
                validate_endpoint(candidate)?;
            }
        }
        SdkDeclarationRelationshipOutcome::Cyclic { chain, diagnostic } => {
            validate_diagnostic(diagnostic)?;
            if chain.len() < 2 || !chain.contains(&relationship.source) {
                anyhow::bail!(
                    "cyclic {} relationship from {} requires a closed exact chain containing its source",
                    relationship.kind,
                    relationship.source
                );
            }
            for declaration in chain {
                validate_endpoint(declaration)?;
            }
        }
    }
    Ok(())
}

fn derive_enum_references(packages: &BTreeMap<String, SdkPackage>) -> Vec<SdkEnumReference> {
    let mut enums_by_name = BTreeMap::<String, BTreeSet<SdkEnumIdentity>>::new();
    for enumeration in packages.values().flat_map(|package| package.enums.iter()) {
        let identity = SdkEnumIdentity {
            package: enumeration.package.clone(),
            name: enumeration.name.clone(),
        };
        enums_by_name
            .entry(enumeration.cpp_name.clone())
            .or_default()
            .insert(identity.clone());
        enums_by_name
            .entry(enumeration.name.clone())
            .or_default()
            .insert(identity);
    }

    let mut references = Vec::new();
    for package in packages.values() {
        for aggregate in package.classes.iter().chain(package.structs.iter()) {
            let owner = aggregate.identity();
            for (declaration_index, property) in aggregate.properties.iter().enumerate() {
                let Some((container, leaf)) = enum_reference_leaf(property) else {
                    continue;
                };
                let candidates = enums_by_name
                    .get(leaf)
                    .map(|candidates| candidates.iter().cloned().collect::<Vec<_>>())
                    .unwrap_or_default();
                if candidates.is_empty()
                    && !property
                        .property_class
                        .to_ascii_lowercase()
                        .contains("enum")
                {
                    continue;
                }
                let source = SdkPropertyIdentity {
                    owner: owner.clone(),
                    name: property.name.clone(),
                    offset: property.offset,
                    declaration_index: u32::try_from(declaration_index).unwrap_or(u32::MAX),
                };
                let outcome = match candidates.as_slice() {
                    [target] => SdkEnumReferenceOutcome::Resolved {
                        target: target.clone(),
                    },
                    [] => SdkEnumReferenceOutcome::Missing {
                        diagnostic: format!(
                            "captured enum-typed property {}::{} has no exact enum declaration matching `{leaf}`",
                            owner, property.name
                        ),
                    },
                    _ => SdkEnumReferenceOutcome::Ambiguous {
                        candidates,
                        diagnostic: format!(
                            "captured enum-typed property {}::{} matches multiple exact enum declarations for `{leaf}`",
                            owner, property.name
                        ),
                    },
                };
                references.push(SdkEnumReference {
                    source,
                    container,
                    outcome,
                });
            }
        }
    }
    references
}

fn enum_reference_leaf(property: &SdkProperty) -> Option<(EnumReferenceContainer, &str)> {
    let cpp_type = property.cpp_type.trim();
    if let Some(element) = cpp_type
        .strip_prefix("TArray<")
        .and_then(|value| value.strip_suffix('>'))
        .map(str::trim)
    {
        return Some((EnumReferenceContainer::ArrayElement, element));
    }
    if let Some(element) = cpp_type
        .strip_prefix("TSet<")
        .and_then(|value| value.strip_suffix('>'))
        .map(str::trim)
    {
        return Some((EnumReferenceContainer::SetElement, element));
    }
    (!cpp_type.contains('<') && !cpp_type.ends_with('*'))
        .then_some((EnumReferenceContainer::Direct, cpp_type))
}

fn normalize_type(
    property: &SdkProperty,
    by_cpp_name: &BTreeMap<String, Vec<AggregateIdentity>>,
) -> NormalizedType {
    if property.array_dim > 1 {
        return NormalizedType {
            boundary: BoundaryKind::Array,
            target: None,
        };
    }
    let cpp_type = property.cpp_type.trim();
    if let Some(element_cpp_type) = cpp_type
        .strip_prefix("TArray<")
        .and_then(|value| value.strip_suffix('>'))
        .map(str::trim)
    {
        let element_leaf = element_cpp_type
            .trim_end_matches('*')
            .trim()
            .strip_prefix("struct ")
            .or_else(|| {
                element_cpp_type
                    .trim_end_matches('*')
                    .trim()
                    .strip_prefix("class ")
            })
            .unwrap_or_else(|| element_cpp_type.trim_end_matches('*').trim());
        let target = by_cpp_name
            .get(element_leaf)
            .filter(|targets| targets.len() == 1)
            .map(|targets| targets[0].clone());
        return NormalizedType {
            boundary: BoundaryKind::Array,
            target,
        };
    }
    if cpp_type.starts_with("TSet<") || cpp_type.starts_with("TMap<") {
        return NormalizedType {
            boundary: BoundaryKind::Collection,
            target: None,
        };
    }
    if let Some(wrapped_cpp_type) = [
        "TWeakObjectPtr<",
        "TLazyObjectPtr<",
        "TSoftObjectPtr<",
        "TSoftClassPtr<",
        "TSubclassOf<",
        "TScriptInterface<",
        "TEncryptedObjectPtr<",
    ]
    .into_iter()
    .find_map(|prefix| {
        cpp_type
            .strip_prefix(prefix)
            .and_then(|value| value.strip_suffix('>'))
            .map(str::trim)
    }) {
        let wrapped_leaf = wrapped_cpp_type
            .trim_end_matches('*')
            .trim()
            .strip_prefix("struct ")
            .or_else(|| {
                wrapped_cpp_type
                    .trim_end_matches('*')
                    .trim()
                    .strip_prefix("class ")
            })
            .unwrap_or_else(|| wrapped_cpp_type.trim_end_matches('*').trim());
        let target = by_cpp_name
            .get(wrapped_leaf)
            .filter(|targets| targets.len() == 1)
            .map(|targets| targets[0].clone());
        return NormalizedType {
            boundary: BoundaryKind::UObjectReference,
            target,
        };
    }
    let leaf = cpp_type
        .trim_end_matches('*')
        .trim()
        .strip_prefix("struct ")
        .or_else(|| cpp_type.trim_end_matches('*').trim().strip_prefix("class "))
        .unwrap_or_else(|| cpp_type.trim_end_matches('*').trim());
    if let Some(targets) = by_cpp_name.get(leaf)
        && targets.len() == 1
    {
        let target = targets[0].clone();
        let boundary = if cpp_type.ends_with('*') || target.owner_kind == AggregateKind::Class {
            BoundaryKind::UObjectReference
        } else {
            BoundaryKind::InlineStruct
        };
        return NormalizedType {
            boundary,
            target: Some(target),
        };
    }
    if cpp_type.ends_with('*') {
        return NormalizedType {
            boundary: BoundaryKind::Pointer,
            target: None,
        };
    }
    let boundary = if leaf == "FUnknownStruct" || cpp_type == "uint8_t" && property.element_size > 1
    {
        BoundaryKind::Unknown
    } else {
        BoundaryKind::Scalar
    };
    NormalizedType {
        boundary,
        target: None,
    }
}

pub(crate) fn atomic_write(path: &Path, contents: &[u8]) -> anyhow::Result<()> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)?;
    }
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| format!("{value}.tmp-{}", std::process::id()))
        .unwrap_or_else(|| format!("tmp-{}", std::process::id()));
    let temporary = path.with_extension(extension);
    let result = (|| -> anyhow::Result<()> {
        let mut file = std::fs::File::create(&temporary)?;
        std::io::Write::write_all(&mut file, contents)?;
        file.sync_all()?;
        drop(file);
        replace_file(&temporary, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

pub(crate) fn atomic_write_bundle(artifacts: &[(&Path, &[u8])], label: &str) -> anyhow::Result<()> {
    let previous = artifacts
        .iter()
        .map(|(path, _)| std::fs::read(path).ok())
        .collect::<Vec<_>>();
    for (written, (path, bytes)) in artifacts.iter().enumerate() {
        if let Err(error) = atomic_write(path, bytes) {
            let mut rollback_errors = Vec::new();
            for index in (0..written).rev() {
                let rollback = match &previous[index] {
                    Some(contents) => atomic_write(artifacts[index].0, contents),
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
                return Err(error).context(format!("{label} rolled back cleanly"));
            }
            return Err(error).context(format!(
                "{label} rollback was incomplete: {}",
                rollback_errors.join("; ")
            ));
        }
    }
    Ok(())
}

#[cfg(windows)]
fn replace_file(source: &Path, destination: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Storage::FileSystem::{
        MOVE_FILE_FLAGS, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    use windows::core::PCWSTR;
    let source: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
    let destination: Vec<u16> = destination
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    let flags = MOVE_FILE_FLAGS(MOVEFILE_REPLACE_EXISTING.0 | MOVEFILE_WRITE_THROUGH.0);
    unsafe {
        MoveFileExW(PCWSTR(source.as_ptr()), PCWSTR(destination.as_ptr()), flags)
            .map_err(|error| std::io::Error::other(error.to_string()))
    }
}

#[cfg(not(windows))]
fn replace_file(source: &Path, destination: &Path) -> std::io::Result<()> {
    std::fs::rename(source, destination)
}

#[cfg(test)]
pub(crate) fn test_provenance(
    game_version: &str,
    timestamp: u32,
    image_size: u32,
) -> SdkProvenance {
    SdkProvenance {
        build: BuildIdentity {
            game_version: game_version.into(),
            module: crate::engine::ModuleIdentity {
                timestamp,
                image_size,
            },
        },
        capture_id: CaptureId::new(format!("fixture-{game_version}-{timestamp:x}")).unwrap(),
    }
}

#[cfg(test)]
pub(crate) fn test_required_discoveries(
    provenance: &SdkProvenance,
    decrypt_rva: u32,
    gnames_rva: u32,
    gobjects_rva: u32,
    gworld_rva: u32,
) -> (Vec<BootstrapDiscoveryRecord>, Vec<RuntimeDiscoveryRecord>) {
    fn validation(predicate: ValidationPredicate) -> ValidationEvidence {
        ValidationEvidence {
            predicate,
            sample_count: 1,
            passed_count: 1,
            detail: "test-only semantic fixture passed".into(),
        }
    }
    fn pattern(id: &str) -> SemanticAnchor {
        SemanticAnchor::PatternCandidate {
            pattern_id: id.into(),
            raw_match_count: 1,
            decoded_target_count: 1,
        }
    }
    fn dependency(provenance: &SdkProvenance, id: BootstrapDiscoveryId) -> DiscoveryDependency {
        DiscoveryDependency {
            discovery: DiscoveryReference::Bootstrap(id),
            build: provenance.build.clone(),
            capture_id: provenance.capture_id.clone(),
        }
    }
    let common = CandidateAccounting {
        examined: 1,
        viable: 1,
        accepted: 1,
    };
    let decrypt = BootstrapDiscoveryRecord::Decrypt(DecryptEvidence {
        outcome: DiscoveryOutcome::Unique {
            value: DecryptValue {
                storage_coordinate: CoordinateKind::StorageRva,
                routine_storage_rva: decrypt_rva,
                routine_storage_aliases: vec![decrypt_rva],
                keyed_storage_rva: decrypt_rva,
                secondary_keyed_storage_rva: decrypt_rva,
                keyed_storage_pair_aliases: vec![[decrypt_rva, decrypt_rva]],
                executable_extent: 0x40,
                supports_primary_keyed: true,
                supports_secondary_keyed: false,
            },
        },
        build: provenance.build.clone(),
        capture_id: provenance.capture_id.clone(),
        accounting: common,
        anchors: vec![pattern("fixture-decrypt-v1")],
        validations: vec![validation(
            ValidationPredicate::CandidateExecutableStructure,
        )],
        dependencies: vec![],
    });
    let gnames = BootstrapDiscoveryRecord::GNames(GNamesEvidence {
        outcome: DiscoveryOutcome::Unique {
            value: GNamesValue {
                registry_role: RegistryRole::GNames,
                registry_layout: NameRegistryLayout::ChunkedNameEntryArray,
                validation_scope: RegistryValidationScope::Probe,
                storage_coordinate: CoordinateKind::StorageRva,
                storage_rva: gnames_rva,
                inner_storage_rva: None,
                inner_resume_operation: None,
                pointer_read_offset: 0x10,
                chunk_size: 0x3f30,
                element_count_offset: 8,
                chunk_count_offset: 0,
                count_width: 8,
                counts_encrypted: false,
                chunks_xe_key: None,
                element_count_xe_key: None,
                chunk_count_xe_key: None,
                entry_header_xe_key: None,
                root_pointer_dereferences: 0,
                root_xe_steps: Vec::new(),
                root_steps: Vec::new(),
                entry_xe_keys: Vec::new(),
            },
        },
        build: provenance.build.clone(),
        capture_id: provenance.capture_id.clone(),
        accounting: common,
        anchors: vec![
            pattern("fixture-gnames-v1"),
            SemanticAnchor::NameRegistryAnchors {
                names: vec!["None".into()],
            },
        ],
        validations: vec![
            validation(ValidationPredicate::BoundedCount),
            validation(ValidationPredicate::NameAnchorCoverage),
        ],
        dependencies: vec![dependency(provenance, BootstrapDiscoveryId::Decrypt)],
    });
    let gobjects = BootstrapDiscoveryRecord::GObjects(GObjectsEvidence {
        outcome: DiscoveryOutcome::Unique {
            value: GObjectsValue {
                registry_role: RegistryRole::GObjects,
                registry_instance: ObjectRegistryInstance::GUObjectArray,
                registry_layout: ObjectRegistryLayout::FUObjectArray,
                validation_scope: RegistryValidationScope::Probe,
                storage_coordinate: CoordinateKind::StorageRva,
                array_storage_rva: gobjects_rva,
                count_delta: -0x10,
                array_pointer: PointerDecodingValue::Xe {
                    key: Some(0),
                    secondary: false,
                },
                item_layout: GObjectsItemLayoutValue {
                    concrete_layout: ObjectRegistryItemLayout::FUObjectItem,
                    member_coordinate: CoordinateKind::MemberOffset,
                    stride: 8,
                    object_pointer_offset: 0,
                    object_pointer: PointerDecodingValue::Raw,
                    slot_identity: None,
                },
            },
        },
        build: provenance.build.clone(),
        capture_id: provenance.capture_id.clone(),
        accounting: common,
        anchors: vec![
            pattern("fixture-gobjects-v1"),
            SemanticAnchor::SlotIndexAgreement,
            SemanticAnchor::MetaclassClosure,
            SemanticAnchor::AcyclicOuterChain,
        ],
        validations: vec![
            validation(ValidationPredicate::BoundedCount),
            validation(ValidationPredicate::ClassClosure),
        ],
        dependencies: vec![
            dependency(provenance, BootstrapDiscoveryId::Decrypt),
            dependency(provenance, BootstrapDiscoveryId::GNames),
        ],
    });
    let uobject_layout = BootstrapDiscoveryRecord::UObjectLayout(UObjectLayoutEvidence {
        outcome: DiscoveryOutcome::Unique {
            value: UObjectLayoutValue {
                member_coordinate: CoordinateKind::MemberOffset,
                object_size: 0x40,
                internal_index_offset: 0,
                class_offset: 8,
                name_index_offset: 0x10,
                name_number_offset: 0x14,
                outer_offset: 0x20,
                name_index_high: false,
                secondary_name_enabled: false,
                internal_index_decoder: None,
                name_index_decoder: Some(WordDecoder32 {
                    xor_key: 0xA1B2_C3D4,
                    rotate_right: 7,
                    shift_left: 3,
                    left_mask: 0x0000_00F8,
                    shift_right: 5,
                    right_mask: 0x0000_0007,
                    final_xor: 0x1122_3344,
                }),
                name_number_decoder: Some(WordDecoder32 {
                    xor_key: 0x5A6B_7C8D,
                    rotate_right: 11,
                    shift_left: 2,
                    left_mask: 0x0000_001C,
                    shift_right: 4,
                    right_mask: 0x0000_0003,
                    final_xor: 0x5566_7788,
                }),
                class_decoder: None,
                outer_decoder: None,
            },
        },
        build: provenance.build.clone(),
        capture_id: provenance.capture_id.clone(),
        accounting: common,
        anchors: vec![
            pattern("fixture-uobject-v1"),
            SemanticAnchor::SlotIndexAgreement,
            SemanticAnchor::NameRegistryAnchors {
                names: vec!["Class".into()],
            },
            SemanticAnchor::MetaclassClosure,
            SemanticAnchor::AcyclicOuterChain,
        ],
        validations: vec![
            validation(ValidationPredicate::SlotMatchesInternalIndex),
            validation(ValidationPredicate::NameAnchorCoverage),
        ],
        dependencies: vec![
            dependency(provenance, BootstrapDiscoveryId::GNames),
            dependency(provenance, BootstrapDiscoveryId::GObjects),
        ],
    });
    let reflection_layout = BootstrapDiscoveryRecord::ReflectionLayout(ReflectionLayoutEvidence {
        outcome: DiscoveryOutcome::Unique {
            value: ReflectionLayoutValue {
                member_coordinate: CoordinateKind::MemberOffset,
                abi: ReflectionAbi::NativeField,
                ufield_next: 0x28,
                ustruct_children: 0x40,
                ustruct_child_properties: 0x48,
                ustruct_properties_size: 0x58,
                ustruct_min_alignment: 0x5c,
                ustruct_super: 0x30,
                uproperty_array_dim: 0x38,
                uproperty_element_size: 0x3c,
                uproperty_flags: 0x40,
                property_offset_storage: 0x4c,
                property_offset_encoding: crate::engine::PropertyOffsetEncoding::Plain,
                uproperty_type_data: 0x70,
                uproperty_type_data_2: 0x78,
                bool_byte_offset: 0x70,
                bool_byte_mask: 0x71,
                bool_field_mask: 0x72,
                uenum_names: 0x48,
                uenum_name_index: 4,
                ufunction_flags: 0x124,
            },
        },
        build: provenance.build.clone(),
        capture_id: provenance.capture_id.clone(),
        accounting: common,
        anchors: vec![
            SemanticAnchor::AggregateGraphConsistency,
            SemanticAnchor::PropertyBoundaryConsistency,
        ],
        validations: vec![
            validation(ValidationPredicate::LinkedListAcyclic),
            validation(ValidationPredicate::PropertyInsideAggregate),
        ],
        dependencies: vec![
            dependency(provenance, BootstrapDiscoveryId::GObjects),
            dependency(provenance, BootstrapDiscoveryId::UObjectLayout),
        ],
    });
    let runtime = |id, value| {
        let mut record_anchors = vec![SemanticAnchor::RuntimeValueInvariant {
            description: "test-only semantic fixture".into(),
        }];
        if id == RuntimeOffsetId::GWorld {
            record_anchors.push(SemanticAnchor::PatternCandidate {
                pattern_id: crate::bootstrap::GWORLD_STORE_PATTERN_ID.into(),
                raw_match_count: 1,
                decoded_target_count: 1,
            });
        }
        let path = RuntimePathRecipe::fixture_for(id, &value);
        RuntimeDiscoveryRecord {
            id,
            outcome: DiscoveryOutcome::Unique { value },
            build: provenance.build.clone(),
            capture_id: provenance.capture_id.clone(),
            runtime_refresh_id: None,
            accounting: common,
            anchors: record_anchors,
            validations: vec![validation(ValidationPredicate::CrossCandidateConsistency)],
            dependencies: vec![],
            path: Some(path),
        }
    };
    let runtime_discoveries = vec![
        runtime(
            RuntimeOffsetId::GWorld,
            RuntimeDiscoveryValue::StorageRva { rva: gworld_rva },
        ),
        runtime(
            RuntimeOffsetId::ActorsArray,
            RuntimeDiscoveryValue::ActorArrayPath {
                level_to_container_offset: 0x80,
                array_field_offset: 0x20,
                data_member_offset: 0,
                count_member_offset: 8,
                capacity_member_offset: 12,
            },
        ),
        runtime(
            RuntimeOffsetId::GameInstance,
            RuntimeDiscoveryValue::MemberOffset { offset: 0x90 },
        ),
        runtime(
            RuntimeOffsetId::LocalPlayers,
            RuntimeDiscoveryValue::ArrayField {
                field_offset: 0xa0,
                data_member_offset: 0,
                count_member_offset: 8,
                capacity_member_offset: 12,
            },
        ),
        runtime(
            RuntimeOffsetId::PlayerController,
            RuntimeDiscoveryValue::MemberOffset { offset: 0xb0 },
        ),
        runtime(
            RuntimeOffsetId::ComponentToWorld,
            RuntimeDiscoveryValue::TransformField {
                transform_offset: 0xc0,
                translation_member_offset: 0x10,
            },
        ),
        runtime(
            RuntimeOffsetId::RootComponentTranslation,
            RuntimeDiscoveryValue::TransformField {
                transform_offset: 0xc0,
                translation_member_offset: 0x10,
            },
        ),
        runtime(
            RuntimeOffsetId::ComponentVelocity,
            RuntimeDiscoveryValue::MemberOffset { offset: 0xe0 },
        ),
        runtime(
            RuntimeOffsetId::BoneArray,
            RuntimeDiscoveryValue::MemberOffset { offset: 0xf0 },
        ),
        runtime(
            RuntimeOffsetId::TrajectoryGravityZ,
            RuntimeDiscoveryValue::MemberOffset { offset: 0x100 },
        ),
    ];
    (
        vec![decrypt, gnames, gobjects, uobject_layout, reflection_layout],
        runtime_discoveries,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn property(name: &str, cpp_type: &str, offset: u32) -> SdkProperty {
        SdkProperty {
            name: name.into(),
            property_class: "FixtureProperty".into(),
            cpp_type: cpp_type.into(),
            offset,
            element_size: 8,
            array_dim: 1,
            size: 8,
            flags: 0,
            bool_mask: None,
            normalized_type: NormalizedType::default(),
        }
    }

    fn provenance() -> SdkProvenance {
        SdkProvenance {
            build: BuildIdentity {
                game_version: "v1".into(),
                module: crate::engine::ModuleIdentity {
                    timestamp: 1,
                    image_size: 0x10000,
                },
            },
            capture_id: CaptureId::new("capture-v1").unwrap(),
        }
    }

    fn validation() -> ValidationEvidence {
        ValidationEvidence {
            predicate: ValidationPredicate::ExactClassMembership,
            sample_count: 1,
            passed_count: 1,
            detail: "one exact current-capture sample passed".into(),
        }
    }

    fn runtime_record(
        provenance: &SdkProvenance,
        id: RuntimeOffsetId,
        outcome: RuntimeDiscoveryOutcome,
        accounting: CandidateAccounting,
    ) -> RuntimeDiscoveryRecord {
        let path = outcome
            .value()
            .map(|value| RuntimePathRecipe::fixture_for(id, value));
        RuntimeDiscoveryRecord {
            id,
            outcome,
            build: provenance.build.clone(),
            capture_id: provenance.capture_id.clone(),
            runtime_refresh_id: None,
            accounting,
            anchors: vec![SemanticAnchor::RuntimeValueInvariant {
                description: "fixture semantic invariant".into(),
            }],
            validations: vec![validation()],
            dependencies: vec![],
            path,
        }
    }

    fn fixture() -> SdkSnapshot {
        let vector = SdkAggregate {
            kind: AggregateKind::Struct,
            metaclass: "ScriptStruct".into(),
            package: "Core".into(),
            name: "Vector".into(),
            cpp_name: "FVector".into(),
            super_cpp_name: None,
            super_size: 0,
            size: 0xC,
            alignment: 4,
            properties: vec![property("X", "float", 0)],
            functions: vec![],
        };
        let actor = SdkAggregate {
            kind: AggregateKind::Class,
            metaclass: "Class".into(),
            package: "Engine".into(),
            name: "Actor".into(),
            cpp_name: "AActor".into(),
            super_cpp_name: None,
            super_size: 0,
            size: 0x40,
            alignment: 8,
            properties: vec![
                property("Location", "FVector", 0x20),
                property("Owner", "AActor*", 0x30),
            ],
            functions: vec![],
        };
        let provenance = provenance();
        let mut snapshot = SdkSnapshot::capture(CaptureInput {
            provenance: provenance.clone(),
            packages: BTreeMap::from([
                (
                    "Core".into(),
                    SdkPackage {
                        structs: vec![vector],
                        ..SdkPackage::default()
                    },
                ),
                (
                    "Engine".into(),
                    SdkPackage {
                        classes: vec![actor],
                        ..SdkPackage::default()
                    },
                ),
            ]),
            bootstrap_discoveries: vec![],
            runtime_discoveries: vec![runtime_record(
                &provenance,
                RuntimeOffsetId::ComponentVelocity,
                DiscoveryOutcome::Unique {
                    value: RuntimeDiscoveryValue::MemberOffset { offset: 0 },
                },
                CandidateAccounting {
                    examined: 1,
                    viable: 1,
                    accepted: 1,
                },
            )],
            registries: CapturedRegistries::default(),
        })
        .snapshot;
        snapshot.bind_runtime_refresh_epoch(RuntimeRefreshId::new("runtime-refresh-v1").unwrap());
        snapshot
    }

    #[test]
    fn enriched_eager_accounting_requires_every_supported_target_exactly_once() {
        let mut snapshot = fixture();
        snapshot.runtime_request =
            crate::runtime_selection::RuntimeDiscoveryRequest::all_supported();
        snapshot.runtime_target_outcomes = crate::live_capture::build_target_outcomes(&snapshot);
        snapshot.verify_eager_runtime_accounting().unwrap();

        let mut missing = snapshot.clone();
        missing.runtime_target_outcomes.pop();
        let error = missing
            .verify_eager_runtime_accounting()
            .unwrap_err()
            .to_string();
        assert!(error.contains("do not exactly match"), "{error}");

        let mut subset = snapshot;
        subset.runtime_request =
            crate::runtime_selection::RuntimeDiscoveryRequest::fixed_first_milestone();
        subset.runtime_target_outcomes = crate::live_capture::build_target_outcomes(&subset);
        let error = subset
            .verify_eager_runtime_accounting()
            .unwrap_err()
            .to_string();
        assert!(error.contains("all-supported eager"), "{error}");
    }

    #[test]
    fn current_capture_retains_exact_direct_array_and_set_enum_references() {
        let mut direct = property("Mode", "EMode", 0x10);
        direct.property_class = "EnumProperty".into();
        let mut array = property("Modes", "TArray<EMode>", 0x20);
        array.property_class = "ArrayProperty".into();
        let mut set = property("ModeSet", "TSet<EMode>", 0x30);
        set.property_class = "SetProperty".into();
        let owner = SdkAggregate {
            kind: AggregateKind::Class,
            metaclass: "Class".into(),
            package: "Game".into(),
            name: "UsesMode".into(),
            cpp_name: "AUsesMode".into(),
            super_cpp_name: None,
            super_size: 0,
            size: 0x100,
            alignment: 8,
            properties: vec![direct, array, set],
            functions: Vec::new(),
        };
        let provenance = provenance();
        let snapshot = SdkSnapshot::capture(CaptureInput {
            provenance,
            packages: BTreeMap::from([
                (
                    "Game".into(),
                    SdkPackage {
                        classes: vec![owner],
                        ..SdkPackage::default()
                    },
                ),
                (
                    "Types".into(),
                    SdkPackage {
                        enums: vec![SdkEnum {
                            package: "Types".into(),
                            name: "EMode".into(),
                            cpp_name: "EMode".into(),
                            variants: vec![("Idle".into(), 0)],
                        }],
                        ..SdkPackage::default()
                    },
                ),
            ]),
            bootstrap_discoveries: Vec::new(),
            runtime_discoveries: Vec::new(),
            registries: CapturedRegistries::default(),
        })
        .snapshot;

        assert_eq!(snapshot.schema_version, SDK_INDEX_SCHEMA_VERSION);
        assert_eq!(snapshot.enum_references.len(), 3);
        assert_eq!(
            snapshot
                .enum_references
                .iter()
                .map(|reference| reference.container)
                .collect::<Vec<_>>(),
            [
                EnumReferenceContainer::Direct,
                EnumReferenceContainer::ArrayElement,
                EnumReferenceContainer::SetElement,
            ]
        );
        assert!(snapshot.enum_references.iter().all(|reference| matches!(
            &reference.outcome,
            SdkEnumReferenceOutcome::Resolved { target }
                if target.package == "Types" && target.name == "EMode"
        )));
        let direct_source = snapshot.enum_references[0].source.clone();
        assert_eq!(
            snapshot.enum_reference_for(&direct_source),
            Some(snapshot.enum_references[0].clone())
        );
    }

    #[test]
    fn immediately_preceding_schema_requires_recapture_for_typed_discovery_contract() {
        let mut snapshot = fixture();
        let engine = snapshot.packages.get_mut("Engine").unwrap();
        engine.enums.push(SdkEnum {
            package: "Engine".into(),
            name: "EMode".into(),
            cpp_name: "EMode".into(),
            variants: vec![("Idle".into(), 0)],
        });
        engine.classes[0].properties[0].cpp_type = "EMode".into();
        engine.classes[0].properties[0].property_class = "EnumProperty".into();
        snapshot.schema_version = 17;
        snapshot.populate_test_enum_references();
        let path = write_temp(
            "schema17_typed_discovery_contract",
            &serde_json::to_vec(&snapshot).unwrap(),
        );
        let error = SdkSnapshot::load(&path).unwrap_err().to_string();
        assert!(error.contains("schema 17"), "{error}");
        assert!(error.contains("registry roles/layouts"), "{error}");
        assert!(error.contains("complete-walk accounting"), "{error}");
        let _ = std::fs::remove_file(path);
    }

    fn write_temp(label: &str, bytes: &[u8]) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "dumper_sdk_snapshot_{label}_{}_{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn current_schema_round_trips_identity_evidence_and_zero_member_offset() {
        let snapshot = fixture();
        snapshot.verify().unwrap();
        let json = serde_json::to_vec(&snapshot).unwrap();
        let loaded: SdkSnapshot = serde_json::from_slice(&json).unwrap();
        loaded.verify().unwrap();
        assert_eq!(loaded, snapshot);
        assert_eq!(
            loaded.runtime_discoveries[0].outcome.value(),
            Some(&RuntimeDiscoveryValue::MemberOffset { offset: 0 })
        );
        let location = &loaded.exact_matches(&SdkSelector {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: "Actor".into(),
            property: "Location".into(),
        })[0]
            .property
            .normalized_type;
        assert_eq!(location.boundary, BoundaryKind::InlineStruct);
        assert_eq!(location.target.as_ref().unwrap().owner, "Vector");
    }

    #[test]
    fn schema_ten_round_trips_metaclasses_runtime_request_and_target_outcome() {
        let mut snapshot = fixture();
        let request = crate::runtime_selection::RuntimeDiscoveryRequest::compile(
            [crate::runtime_selection::RuntimeDiscoveryTargetId::RootComponent]
                .into_iter()
                .collect(),
            crate::runtime_selection::RuntimeCompatibilityOptions::default(),
        )
        .unwrap();
        let actor_value = RuntimeDiscoveryValue::ActorArrayPath {
            level_to_container_offset: 0x80,
            array_field_offset: 0x20,
            data_member_offset: 0,
            count_member_offset: 8,
            capacity_member_offset: 12,
        };
        snapshot.runtime_discoveries.push(runtime_record(
            &snapshot.provenance,
            RuntimeOffsetId::ActorsArray,
            DiscoveryOutcome::Unique {
                value: actor_value.clone(),
            },
            CandidateAccounting {
                examined: 1,
                viable: 1,
                accepted: 1,
            },
        ));
        let value = RuntimeDiscoveryValue::MemberOffset { offset: 0x30 };
        snapshot.runtime_discoveries.push(runtime_record(
            &snapshot.provenance,
            RuntimeOffsetId::RootComponent,
            DiscoveryOutcome::Unique {
                value: value.clone(),
            },
            CandidateAccounting {
                examined: 1,
                viable: 1,
                accepted: 1,
            },
        ));
        snapshot.runtime_request = request;
        snapshot.runtime_target_outcomes =
            vec![crate::runtime_selection::RuntimeTargetOutcomeRecord {
                target: crate::runtime_selection::RuntimeDiscoveryTargetId::RootComponent,
                outcome: DiscoveryOutcome::Unique {
                    value: RuntimeTargetRecipe::RootComponent {
                        actor_list: RuntimePathRecipe::fixture_for(
                            RuntimeOffsetId::ActorsArray,
                            &actor_value,
                        ),
                        path: RuntimePathRecipe::fixture_for(
                            RuntimeOffsetId::RootComponent,
                            &value,
                        ),
                    },
                },
                build: snapshot.provenance.build.clone(),
                capture_id: snapshot.provenance.capture_id.clone(),
                runtime_refresh_id: snapshot.runtime_refresh_id.clone(),
                accounting: CandidateAccounting {
                    examined: 1,
                    viable: 1,
                    accepted: 1,
                },
                anchors: vec![SemanticAnchor::RuntimeValueInvariant {
                    description: "bounded exact Actor cohort".into(),
                }],
                validations: vec![validation()],
                dependencies: vec![crate::runtime_selection::RuntimeDiscoveryTargetId::ActorList],
                blocked_by: vec![],
            }];
        snapshot.bind_runtime_refresh_epoch(
            snapshot
                .runtime_refresh_id
                .clone()
                .expect("fixture has a refresh identity"),
        );
        snapshot.verify().unwrap();
        let loaded: SdkSnapshot =
            serde_json::from_slice(&serde_json::to_vec(&snapshot).unwrap()).unwrap();
        loaded.verify().unwrap();
        assert_eq!(loaded.runtime_request, snapshot.runtime_request);
        assert_eq!(
            loaded.runtime_target_outcomes,
            snapshot.runtime_target_outcomes
        );
        assert_eq!(loaded.packages["Engine"].classes[0].metaclass, "Class");
    }

    #[test]
    fn schema_ten_round_trips_exact_declaration_relationships() {
        let mut snapshot = fixture();
        let function = |name: &str| SdkFunction {
            name: name.into(),
            flags: 0,
            params: vec![],
        };
        let aggregate = |package: &str, name: &str, cpp_name: &str| SdkAggregate {
            kind: AggregateKind::Class,
            metaclass: "Class".into(),
            package: package.into(),
            name: name.into(),
            cpp_name: cpp_name.into(),
            super_cpp_name: None,
            super_size: 0,
            size: 0x40,
            alignment: 8,
            properties: vec![],
            functions: vec![function("Tick")],
        };
        snapshot
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes
            .push(aggregate("Engine", "BaseActor", "ABaseActor"));
        snapshot.packages.insert(
            "First".into(),
            SdkPackage {
                classes: vec![aggregate("First", "Duplicate", "UDuplicate")],
                ..SdkPackage::default()
            },
        );
        snapshot.packages.insert(
            "Second".into(),
            SdkPackage {
                classes: vec![aggregate("Second", "Duplicate", "UDuplicate")],
                ..SdkPackage::default()
            },
        );
        let actor_aggregate = &mut snapshot.packages.get_mut("Engine").unwrap().classes[0];
        actor_aggregate.super_cpp_name = Some("ABaseActor".into());
        actor_aggregate.functions.push(function("Tick"));

        snapshot.declaration_relationships = default_declaration_relationships(&snapshot.packages);
        let actor = AggregateIdentity {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: "Actor".into(),
        };
        let base = AggregateIdentity {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: "BaseActor".into(),
        };
        let first = AggregateIdentity {
            package: "First".into(),
            owner_kind: AggregateKind::Class,
            owner: "Duplicate".into(),
        };
        let second = AggregateIdentity {
            package: "Second".into(),
            owner_kind: AggregateKind::Class,
            owner: "Duplicate".into(),
        };
        snapshot.replace_relationships(
            &SdkDeclarationIdentity::Aggregate(actor.clone()),
            SdkDeclarationRelationshipKind::Extends,
            vec![SdkDeclarationRelationship::resolved(
                SdkDeclarationRelationshipKind::Extends,
                SdkDeclarationIdentity::Aggregate(actor.clone()),
                SdkDeclarationIdentity::Aggregate(base.clone()),
            )],
        );
        snapshot.replace_relationships(
            &SdkDeclarationIdentity::Aggregate(actor.clone()),
            SdkDeclarationRelationshipKind::Implements,
            vec![
                SdkDeclarationRelationship::resolved(
                    SdkDeclarationRelationshipKind::Implements,
                    SdkDeclarationIdentity::Aggregate(actor.clone()),
                    SdkDeclarationIdentity::Aggregate(first.clone()),
                ),
                SdkDeclarationRelationship::resolved(
                    SdkDeclarationRelationshipKind::Implements,
                    SdkDeclarationIdentity::Aggregate(actor.clone()),
                    SdkDeclarationIdentity::Aggregate(second.clone()),
                ),
            ],
        );
        let tick = SdkDeclarationIdentity::Function(SdkFunctionIdentity {
            owner: actor,
            name: "Tick".into(),
        });
        snapshot.replace_relationships(
            &tick,
            SdkDeclarationRelationshipKind::Overrides,
            vec![SdkDeclarationRelationship::resolved(
                SdkDeclarationRelationshipKind::Overrides,
                tick.clone(),
                SdkDeclarationIdentity::Function(SdkFunctionIdentity {
                    owner: base,
                    name: "Tick".into(),
                }),
            )],
        );

        snapshot.verify().unwrap();
        let loaded: SdkSnapshot =
            serde_json::from_slice(&serde_json::to_vec(&snapshot).unwrap()).unwrap();
        loaded.verify().unwrap();
        assert_eq!(
            loaded.declaration_relationships,
            snapshot.declaration_relationships
        );
        let implemented = loaded.relationships(
            &SdkDeclarationIdentity::Aggregate(AggregateIdentity {
                package: "Engine".into(),
                owner_kind: AggregateKind::Class,
                owner: "Actor".into(),
            }),
            SdkDeclarationRelationshipKind::Implements,
        );
        assert_eq!(implemented.len(), 2);
        assert_ne!(first.package, second.package);
    }

    #[test]
    fn schema_nine_load_requires_recapture_for_exact_relationship_identities() {
        let path = write_temp("schema9", br#"{"schema_version":9}"#);
        let error = SdkSnapshot::load(&path).unwrap_err().to_string();
        assert!(error.contains("schema 9"));
        assert!(error.contains("exact SDK declaration relationships"));
        assert!(error.contains("new live semantic capture"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn relationship_failure_states_round_trip_without_selecting_an_endpoint() {
        let mut snapshot = fixture();
        let class = |name: &str| SdkAggregate {
            kind: AggregateKind::Class,
            metaclass: "Class".into(),
            package: "Engine".into(),
            name: name.into(),
            cpp_name: format!("U{name}"),
            super_cpp_name: None,
            super_size: 0,
            size: 0x40,
            alignment: 8,
            properties: vec![],
            functions: vec![],
        };
        snapshot
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes
            .extend([class("Broken"), class("CycleA"), class("CycleB")]);
        snapshot.populate_test_declaration_relationships();
        let identity = |owner: &str| {
            SdkDeclarationIdentity::Aggregate(AggregateIdentity {
                package: "Engine".into(),
                owner_kind: AggregateKind::Class,
                owner: owner.into(),
            })
        };
        let broken = identity("Broken");
        let actor = identity("Actor");
        snapshot.replace_relationships(
            &broken,
            SdkDeclarationRelationshipKind::Extends,
            vec![SdkDeclarationRelationship::missing(
                SdkDeclarationRelationshipKind::Extends,
                broken.clone(),
                "non-null immediate super could not be resolved exactly",
            )],
        );
        snapshot.replace_relationships(
            &actor,
            SdkDeclarationRelationshipKind::Implements,
            vec![SdkDeclarationRelationship {
                kind: SdkDeclarationRelationshipKind::Implements,
                source: actor.clone(),
                outcome: SdkDeclarationRelationshipOutcome::Ambiguous {
                    candidates: vec![broken.clone(), identity("CycleA")],
                    diagnostic: "two exact interface endpoints remain viable".into(),
                },
            }],
        );
        let cycle = vec![identity("CycleA"), identity("CycleB")];
        for source in &cycle {
            snapshot.replace_relationships(
                source,
                SdkDeclarationRelationshipKind::Extends,
                vec![SdkDeclarationRelationship {
                    kind: SdkDeclarationRelationshipKind::Extends,
                    source: source.clone(),
                    outcome: SdkDeclarationRelationshipOutcome::Cyclic {
                        chain: cycle.clone(),
                        diagnostic: "captured ancestry is cyclic".into(),
                    },
                }],
            );
        }

        snapshot.verify().unwrap();
        let loaded: SdkSnapshot =
            serde_json::from_slice(&serde_json::to_vec(&snapshot).unwrap()).unwrap();
        loaded.verify().unwrap();
        for status in ["missing", "ambiguous", "unsupported", "cyclic"] {
            assert!(loaded.declaration_relationships.iter().any(|relationship| {
                relationship.outcome.status_name() == status
                    && relationship.outcome.resolved_target().is_none()
            }));
        }

        let relationship =
            loaded.relationships(&actor, SdkDeclarationRelationshipKind::Implements)[0];
        let SdkDeclarationRelationshipOutcome::Ambiguous { candidates, .. } = &relationship.outcome
        else {
            panic!("expected ambiguous relationship");
        };
        assert_eq!(candidates.len(), 2);
    }

    #[test]
    fn closed_models_reject_unknown_fields() {
        let mut value = serde_json::to_value(fixture()).unwrap();
        value
            .as_object_mut()
            .unwrap()
            .insert("fabricated_evidence".into(), serde_json::json!(true));
        assert!(serde_json::from_value::<SdkSnapshot>(value).is_err());

        let mut value = serde_json::to_value(fixture()).unwrap();
        value["provenance"]
            .as_object_mut()
            .unwrap()
            .insert("unknown".into(), serde_json::json!(1));
        assert!(serde_json::from_value::<SdkSnapshot>(value).is_err());

        let mut value = serde_json::to_value(fixture()).unwrap();
        value["declaration_relationships"][0]
            .as_object_mut()
            .unwrap()
            .insert(
                "fabricated_target".into(),
                serde_json::json!("first display match"),
            );
        assert!(serde_json::from_value::<SdkSnapshot>(value).is_err());
    }

    #[test]
    fn schema_two_load_requires_actionable_live_recapture() {
        let path = write_temp("schema2", br#"{"schema_version":2}"#);
        let error = SdkSnapshot::load(&path).unwrap_err().to_string();
        assert!(error.contains("schema 2"));
        assert!(error.contains("new live semantic capture"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn schema_four_load_requires_actionable_live_recapture() {
        let path = write_temp("schema4", br#"{"schema_version":4}"#);
        let error = SdkSnapshot::load(&path).unwrap_err().to_string();
        assert!(error.contains("schema 4"));
        assert!(error.contains("post-hoc bootstrap"));
        assert!(error.contains("new live semantic capture"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn schema_five_load_requires_a_pointer_decoder_recapture() {
        let path = write_temp("schema5", br#"{"schema_version":5}"#);
        let error = SdkSnapshot::load(&path).unwrap_err().to_string();
        assert!(error.contains("schema 5"));
        assert!(error.contains("new live semantic capture"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn schema_eight_load_requires_recapture_for_reflection_metaclasses() {
        let path = write_temp("schema8", br#"{"schema_version":8}"#);
        let error = SdkSnapshot::load(&path).unwrap_err().to_string();
        assert!(error.contains("schema 8"));
        assert!(error.contains("new live semantic capture"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn schema_ten_load_requires_item_pointer_decoder_recapture() {
        let path = write_temp("schema10", br#"{"schema_version":10}"#);
        let error = SdkSnapshot::load(&path).unwrap_err().to_string();
        assert!(error.contains("schema 10"));
        assert!(error.contains("item pointer decoding"));
        assert!(error.contains("new live semantic capture"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn schema_eleven_load_requires_exact_member_identity_recapture() {
        let path = write_temp("schema11", br#"{"schema_version":11}"#);
        let error = SdkSnapshot::load(&path).unwrap_err().to_string();
        assert!(error.contains("schema 11"));
        assert!(error.contains("property names/classes"));
        assert!(error.contains("new live semantic capture"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn gobjects_evidence_round_trips_mandatory_nested_item_decoding() {
        let value = GObjectsValue {
            registry_role: RegistryRole::GObjects,
            registry_instance: ObjectRegistryInstance::GUObjectArray,
            registry_layout: ObjectRegistryLayout::FUObjectArray,
            validation_scope: RegistryValidationScope::Probe,
            storage_coordinate: CoordinateKind::StorageRva,
            array_storage_rva: 0x1234,
            count_delta: 8,
            array_pointer: PointerDecodingValue::Xe {
                key: Some(1),
                secondary: false,
            },
            item_layout: GObjectsItemLayoutValue {
                concrete_layout: ObjectRegistryItemLayout::FUObjectItem,
                member_coordinate: CoordinateKind::MemberOffset,
                stride: 0x18,
                object_pointer_offset: 0,
                object_pointer: PointerDecodingValue::Raw,
                slot_identity: None,
            },
        };
        let json = serde_json::to_value(&value).unwrap();
        assert_eq!(
            serde_json::from_value::<GObjectsValue>(json.clone()).unwrap(),
            value
        );

        let mut missing = json;
        missing["item_layout"]
            .as_object_mut()
            .unwrap()
            .remove("object_pointer");
        assert!(serde_json::from_value::<GObjectsValue>(missing).is_err());
    }

    #[test]
    fn uobject_evidence_round_trips_word_and_pointer_decoders() {
        let value = UObjectLayoutValue {
            member_coordinate: CoordinateKind::MemberOffset,
            object_size: 0x40,
            internal_index_offset: 0x18,
            class_offset: 0x08,
            name_index_offset: 0x14,
            name_number_offset: 0x10,
            outer_offset: 0x20,
            name_index_high: true,
            secondary_name_enabled: true,
            internal_index_decoder: Some(WordDecoder32 {
                xor_key: 1,
                rotate_right: 2,
                shift_left: 3,
                left_mask: 4,
                shift_right: 5,
                right_mask: 6,
                final_xor: 7,
            }),
            name_index_decoder: None,
            name_number_decoder: None,
            class_decoder: Some(WordDecoder64 {
                xor_key: 1,
                rotate_right: 2,
                shift_left: 3,
                left_mask: 4,
                shift_right: 5,
                right_mask: 6,
                final_xor: 7,
            }),
            outer_decoder: None,
        };
        let transforms = value.transforms();
        assert_eq!(transforms.internal_index.unwrap().final_xor, 7);
        assert_eq!(transforms.class.unwrap().final_xor, 7);
        assert!(transforms.name_index_high);
        assert!(transforms.name_secondary_index);
    }

    #[test]
    fn actor_array_path_keeps_the_pointer_boundary_typed() {
        let mut snapshot = fixture();
        snapshot.runtime_discoveries[0].id = RuntimeOffsetId::ActorsArray;
        let value = RuntimeDiscoveryValue::ActorArrayPath {
            level_to_container_offset: 0x40,
            array_field_offset: 0x18,
            data_member_offset: 0,
            count_member_offset: 8,
            capacity_member_offset: 12,
        };
        snapshot.runtime_discoveries[0].outcome = DiscoveryOutcome::Unique {
            value: value.clone(),
        };
        snapshot.runtime_discoveries[0].path = Some(RuntimePathRecipe::fixture_for(
            RuntimeOffsetId::ActorsArray,
            &value,
        ));

        snapshot.verify().unwrap();
        let json = serde_json::to_vec(&snapshot).unwrap();
        let loaded: SdkSnapshot = serde_json::from_slice(&json).unwrap();
        assert_eq!(loaded, snapshot);
    }

    #[test]
    fn typed_discovery_contract_rejects_cross_kind_roles_coordinates_and_probe_walks() {
        fn discovery_fixture() -> SdkSnapshot {
            let mut snapshot = fixture();
            let (bootstrap, runtime) =
                test_required_discoveries(&snapshot.provenance, 0x1000, 0x2000, 0x3000, 0x4000);
            snapshot.bootstrap_discoveries = bootstrap;
            snapshot.runtime_discoveries = runtime;
            snapshot.bind_runtime_refresh_epoch(
                snapshot
                    .runtime_refresh_id
                    .clone()
                    .expect("fixture has a refresh identity"),
            );
            snapshot.verify().unwrap();
            snapshot
        }

        let mut wrong_role = discovery_fixture();
        let BootstrapDiscoveryRecord::GNames(evidence) = &mut wrong_role.bootstrap_discoveries[1]
        else {
            panic!("fixture must keep GNames second");
        };
        let DiscoveryOutcome::Unique { value } = &mut evidence.outcome else {
            panic!("fixture GNames must be unique");
        };
        value.registry_role = RegistryRole::GObjects;
        assert!(
            wrong_role
                .verify()
                .unwrap_err()
                .to_string()
                .contains("GNames role")
        );

        let mut unsupported_layout = serde_json::to_value(discovery_fixture()).unwrap();
        unsupported_layout["bootstrap_discoveries"][1]["evidence"]["outcome"]["detail"]["value"]
            ["registry_layout"] = serde_json::json!("f_name_pool");
        let unsupported_layout: SdkSnapshot = serde_json::from_value(unsupported_layout).unwrap();
        let error = unsupported_layout.verify().unwrap_err().to_string();
        assert!(
            error.contains("unsupported Name Registry Layout FNamePool"),
            "{error}"
        );

        let mut object_member_module_rva = discovery_fixture();
        let BootstrapDiscoveryRecord::GObjects(evidence) =
            &mut object_member_module_rva.bootstrap_discoveries[2]
        else {
            panic!("fixture must keep GObjects third");
        };
        let DiscoveryOutcome::Unique { value } = &mut evidence.outcome else {
            panic!("fixture GObjects must be unique");
        };
        value.item_layout.member_coordinate = CoordinateKind::ModuleRva;
        let error = object_member_module_rva.verify().unwrap_err().to_string();
        assert!(error.contains("storage/member coordinates"), "{error}");

        let mut member_rooted_at_module = discovery_fixture();
        let gworld = &mut member_rooted_at_module.runtime_discoveries[0];
        gworld.path.as_mut().unwrap().edges[0].location = RuntimePathLocation::MemberOffset(0x4000);
        let error = member_rooted_at_module.verify().unwrap_err().to_string();
        assert!(
            error.contains("member offset directly from the module"),
            "{error}"
        );

        let mut module_rva_used_as_member = discovery_fixture();
        let component_velocity = module_rva_used_as_member
            .runtime_discoveries
            .iter_mut()
            .find(|record| record.id == RuntimeOffsetId::ComponentVelocity)
            .unwrap();
        component_velocity.path.as_mut().unwrap().edges[0].location =
            RuntimePathLocation::ModuleRva(0xe0);
        let error = module_rva_used_as_member.verify().unwrap_err().to_string();
        assert!(error.contains("module-relative location"), "{error}");

        let mut mismatched_gworld_storage = discovery_fixture();
        mismatched_gworld_storage.runtime_discoveries[0]
            .path
            .as_mut()
            .unwrap()
            .edges[0]
            .location = RuntimePathLocation::StorageRva(0x4004);
        let error = mismatched_gworld_storage.verify().unwrap_err().to_string();
        assert!(error.contains("does not agree"), "{error}");

        let mut probe_is_not_a_walk = discovery_fixture();
        probe_is_not_a_walk.registry_walks[0].completeness = RegistryTraversalCompleteness::Probe;
        let error = probe_is_not_a_walk.verify().unwrap_err().to_string();
        assert!(error.contains("bounded probes cannot satisfy"), "{error}");
    }

    #[test]
    fn stale_build_and_capture_dependencies_are_rejected() {
        let mut stale_record = fixture();
        stale_record.runtime_discoveries[0].build.module.timestamp ^= 1;
        assert!(
            stale_record
                .verify()
                .unwrap_err()
                .to_string()
                .contains("build/capture")
        );

        let mut stale_dependency = fixture();
        let root = stale_dependency.provenance.clone();
        stale_dependency.runtime_discoveries[0]
            .dependencies
            .push(DiscoveryDependency {
                discovery: DiscoveryReference::Runtime(RuntimeOffsetId::GWorld),
                build: root.build,
                capture_id: CaptureId::new("other-capture").unwrap(),
            });
        assert!(
            stale_dependency
                .verify()
                .unwrap_err()
                .to_string()
                .contains("dependency")
        );
    }

    #[test]
    fn missing_and_ambiguous_outcomes_enforce_exactly_one_semantics() {
        let mut missing = fixture();
        missing.runtime_discoveries[0].outcome = DiscoveryOutcome::Missing {
            diagnostic: "no candidates survived".into(),
        };
        missing.runtime_discoveries[0].path = None;
        missing.runtime_discoveries[0].accounting = CandidateAccounting {
            examined: 4,
            viable: 0,
            accepted: 0,
        };
        missing.verify().unwrap();

        missing.runtime_discoveries[0].accounting.accepted = 1;
        assert!(missing.verify().is_err());

        let mut ambiguous = fixture();
        ambiguous.runtime_discoveries[0].outcome = DiscoveryOutcome::Ambiguous {
            diagnostic: "two semantic candidates survived".into(),
        };
        ambiguous.runtime_discoveries[0].path = None;
        ambiguous.runtime_discoveries[0].accounting = CandidateAccounting {
            examined: 4,
            viable: 2,
            accepted: 0,
        };
        ambiguous.verify().unwrap();
        ambiguous.runtime_discoveries[0].accounting.accepted = 1;
        assert!(ambiguous.verify().is_err());
    }

    #[test]
    fn false_boolean_and_zero_layout_members_are_preserved() {
        let provenance = provenance();
        let (mut records, _) = test_required_discoveries(&provenance, 0x100, 0x200, 0x300, 0x400);
        records.truncate(4);
        let snapshot = SdkSnapshot {
            provenance,
            bootstrap_discoveries: records,
            ..SdkSnapshot::default()
        };
        snapshot.verify().unwrap();
        let json = serde_json::to_string(&snapshot).unwrap();
        assert!(json.contains("\"internal_index_offset\":0"));
        assert!(json.contains("\"secondary_name_enabled\":false"));
    }

    #[test]
    fn later_walk_success_cannot_retroactively_authorize_gnames_bootstrap() {
        let provenance = provenance();
        let (mut bootstrap, _) = test_required_discoveries(&provenance, 0x100, 0x200, 0x300, 0x400);
        let BootstrapDiscoveryRecord::GNames(record) = &mut bootstrap[1] else {
            unreachable!()
        };
        record.dependencies.clear();
        record.anchors = vec![SemanticAnchor::PatternCandidate {
            pattern_id: "fixture-gnames-v1".into(),
            raw_match_count: 1,
            decoded_target_count: 1,
        }];
        record.validations = vec![ValidationEvidence {
            predicate: ValidationPredicate::NameAnchorCoverage,
            sample_count: 100,
            passed_count: 100,
            detail: "a later complete walk happened to resolve names".into(),
        }];
        let mut snapshot = fixture();
        snapshot.bootstrap_discoveries = bootstrap;

        let error = snapshot.verify().unwrap_err().to_string();
        assert!(error.contains("GNames discovery"));
        assert!(error.contains("before consumption"));
    }

    #[test]
    fn preconsumption_bootstrap_rejects_reordered_stages() {
        let provenance = provenance();
        let (mut records, _) = test_required_discoveries(&provenance, 0x100, 0x200, 0x300, 0x400);
        records.swap(0, 1);

        let error = validate_preconsumption_bootstrap(&provenance, &records).unwrap_err();

        assert!(error.to_string().contains("appeared where"));
    }

    #[test]
    fn pre_gnames_bootstrap_accepts_only_the_two_prior_stages() {
        let provenance = provenance();
        let (mut records, _) = test_required_discoveries(&provenance, 0x100, 0x200, 0x300, 0x400);
        records.truncate(2);
        validate_pre_gnames_bootstrap(&provenance, &records).unwrap();

        records.swap(0, 1);
        let error = validate_pre_gnames_bootstrap(&provenance, &records).unwrap_err();
        assert!(error.to_string().contains("appeared where"));
    }

    #[test]
    fn serializable_index_does_not_reload_invocation_only_registries() {
        let provenance = provenance();
        let capture = SdkSnapshot::capture(CaptureInput {
            provenance,
            packages: BTreeMap::new(),
            bootstrap_discoveries: vec![],
            runtime_discoveries: vec![],
            registries: CapturedRegistries {
                names: vec![SdkNameEntry {
                    index: 0,
                    name: "None".into(),
                    status: crate::names::NameWalkStatus::Accepted,
                    detail: None,
                }],
                objects: vec![],
            },
        });
        let json = serde_json::to_string(&capture.snapshot).unwrap();
        assert!(!json.contains("\"names\""));
        assert!(!json.contains("\"objects\""));
        assert_eq!(capture.registries.names.len(), 1);
    }

    #[test]
    fn capture_normalizes_encrypted_object_wrapper_to_its_exact_sdk_target() {
        let aggregate = |name: &str, cpp_name: &str, properties| SdkAggregate {
            kind: AggregateKind::Class,
            metaclass: "Class".into(),
            package: "Engine".into(),
            name: name.into(),
            cpp_name: cpp_name.into(),
            super_cpp_name: None,
            super_size: 0x30,
            size: 0x100,
            alignment: 8,
            properties,
            functions: Vec::new(),
        };
        let current_level = SdkProperty {
            name: "CurrentLevel".into(),
            property_class: "EncryptedObjectProperty".into(),
            cpp_type: "TEncryptedObjectPtr<ULevel>".into(),
            offset: 0x70,
            element_size: 16,
            array_dim: 1,
            size: 16,
            flags: 0,
            bool_mask: None,
            normalized_type: NormalizedType::default(),
        };
        let capture = SdkSnapshot::capture(CaptureInput {
            provenance: provenance(),
            packages: BTreeMap::from([(
                "Engine".into(),
                SdkPackage {
                    classes: vec![
                        aggregate("World", "UWorld", vec![current_level]),
                        aggregate("Level", "ULevel", Vec::new()),
                    ],
                    ..SdkPackage::default()
                },
            )]),
            bootstrap_discoveries: Vec::new(),
            runtime_discoveries: Vec::new(),
            registries: CapturedRegistries::default(),
        });

        let resolved = capture
            .snapshot
            .exact_matches(&SdkSelector {
                package: "Engine".into(),
                owner_kind: AggregateKind::Class,
                owner: "World".into(),
                property: "CurrentLevel".into(),
            })
            .pop()
            .unwrap();
        assert_eq!(
            resolved.property.normalized_type,
            NormalizedType {
                boundary: BoundaryKind::UObjectReference,
                target: Some(AggregateIdentity {
                    package: "Engine".into(),
                    owner_kind: AggregateKind::Class,
                    owner: "Level".into(),
                }),
            }
        );
    }

    #[test]
    fn current_schema_load_rederives_normalized_targets_from_captured_cpp_types() {
        let mut snapshot = fixture();
        let engine = snapshot.packages.get_mut("Engine").unwrap();
        engine.classes.extend([
            SdkAggregate {
                kind: AggregateKind::Class,
                metaclass: "Class".into(),
                package: "Engine".into(),
                name: "World".into(),
                cpp_name: "UWorld".into(),
                super_cpp_name: None,
                super_size: 0x30,
                size: 0x100,
                alignment: 8,
                properties: vec![SdkProperty {
                    name: "CurrentLevel".into(),
                    property_class: "EncryptedObjectProperty".into(),
                    cpp_type: "TEncryptedObjectPtr<ULevel>".into(),
                    offset: 0x70,
                    element_size: 16,
                    array_dim: 1,
                    size: 16,
                    flags: 0,
                    bool_mask: None,
                    normalized_type: NormalizedType {
                        boundary: BoundaryKind::UObjectReference,
                        target: None,
                    },
                }],
                functions: Vec::new(),
            },
            SdkAggregate {
                kind: AggregateKind::Class,
                metaclass: "Class".into(),
                package: "Engine".into(),
                name: "Level".into(),
                cpp_name: "ULevel".into(),
                super_cpp_name: None,
                super_size: 0x30,
                size: 0x80,
                alignment: 8,
                properties: Vec::new(),
                functions: Vec::new(),
            },
        ]);
        snapshot.populate_test_declaration_relationships();
        let path = write_temp(
            "rederive_normalized_target",
            &serde_json::to_vec(&snapshot).unwrap(),
        );

        let loaded = SdkSnapshot::load(&path).unwrap();
        let normalized = &loaded.exact_matches(&SdkSelector {
            package: "Engine".into(),
            owner_kind: AggregateKind::Class,
            owner: "World".into(),
            property: "CurrentLevel".into(),
        })[0]
            .property
            .normalized_type;
        assert_eq!(normalized.target.as_ref().unwrap().owner, "Level");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn malformed_duplicate_identities_and_unsupported_schema_are_rejected() {
        let mut snapshot = fixture();
        snapshot.schema_version = 99;
        assert!(
            snapshot
                .verify()
                .unwrap_err()
                .to_string()
                .contains("unsupported SDK index schema")
        );
        snapshot.schema_version = SDK_INDEX_SCHEMA_VERSION;
        let duplicate = snapshot.packages["Engine"].classes[0].clone();
        snapshot
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes
            .push(duplicate);
        assert!(
            snapshot
                .verify()
                .unwrap_err()
                .to_string()
                .contains("duplicate owner identity")
        );
    }

    fn pinned_fixture() -> SdkSnapshot {
        let binding = crate::pinned_sdk::reviewed_index_authority_binding();
        let mut snapshot = fixture();
        snapshot.authority_model = SdkAuthorityModel::ReviewedBuildPinned {
            binding: binding.clone(),
        };
        snapshot.provenance = SdkProvenance {
            build: BuildIdentity {
                game_version: "build-pinned-6A91588E".into(),
                module: crate::engine::ModuleIdentity {
                    timestamp: binding.module.timestamp,
                    image_size: binding.module.image_size,
                },
            },
            capture_id: CaptureId::new("pinned-index-fixture").unwrap(),
        };
        snapshot.bootstrap_discoveries.clear();
        snapshot.runtime_discoveries.clear();
        snapshot.runtime_request = crate::runtime_selection::RuntimeDiscoveryRequest::empty();
        snapshot.runtime_target_outcomes.clear();
        snapshot.runtime_refresh_id = None;
        snapshot
    }

    #[test]
    fn schema_nineteen_round_trips_both_closed_authority_variants_and_refresh_identity() {
        let semantic = fixture();
        let semantic_json = serde_json::to_value(&semantic).unwrap();
        assert_eq!(
            semantic_json["authority_model"]["kind"],
            "current_invocation_semantic"
        );
        assert_eq!(
            semantic_json["runtime_refresh_id"],
            semantic.runtime_refresh_id.as_ref().unwrap().as_str()
        );

        let pinned = pinned_fixture();
        pinned.verify().unwrap();
        let path = write_temp(
            "pinned_authority_round_trip",
            &serde_json::to_vec(&pinned).unwrap(),
        );
        let loaded = SdkSnapshot::load(&path).unwrap();
        assert_eq!(loaded, pinned);
        assert_eq!(
            serde_json::to_value(&loaded).unwrap()["authority_model"]["kind"],
            "reviewed_build_pinned"
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn runtime_refresh_identity_is_distinct_for_every_attempt() {
        let ids = (0..256)
            .map(|_| RuntimeRefreshId::for_current_attempt())
            .collect::<BTreeSet<_>>();
        assert_eq!(ids.len(), 256);
    }

    #[test]
    fn schema_nineteen_rejects_runtime_records_mixed_across_refresh_epochs() {
        let mut mixed_discovery = fixture();
        mixed_discovery.runtime_discoveries[0].runtime_refresh_id =
            Some(RuntimeRefreshId::new("runtime-refresh-stale-discovery").unwrap());
        let error = mixed_discovery.verify().unwrap_err().to_string();
        assert!(
            error.contains("mismatched runtime refresh identity"),
            "{error}"
        );

        let mut mixed_target = fixture();
        mixed_target.runtime_request = crate::runtime_selection::RuntimeDiscoveryRequest::compile(
            [crate::runtime_selection::RuntimeDiscoveryTargetId::ActorList]
                .into_iter()
                .collect(),
            crate::runtime_selection::RuntimeCompatibilityOptions::default(),
        )
        .unwrap();
        mixed_target.runtime_target_outcomes =
            crate::live_capture::build_target_outcomes(&mixed_target);
        mixed_target.runtime_target_outcomes[0].runtime_refresh_id =
            Some(RuntimeRefreshId::new("runtime-refresh-stale-target").unwrap());
        let error = mixed_target.verify().unwrap_err().to_string();
        assert!(
            error.contains("mismatched runtime refresh identity"),
            "{error}"
        );
    }

    #[test]
    fn schema_nineteen_rejects_missing_unknown_and_legacy_authority() {
        let snapshot = fixture();
        let mut document = serde_json::to_value(&snapshot).unwrap();
        document.as_object_mut().unwrap().remove("authority_model");
        let path = write_temp("missing_authority", &serde_json::to_vec(&document).unwrap());
        let error = SdkSnapshot::load(&path).unwrap_err().to_string();
        assert!(
            error.contains("missing the required authority_model"),
            "{error}"
        );

        document["authority_model"] = serde_json::json!({"kind": "future_authority"});
        let unknown = write_temp("unknown_authority", &serde_json::to_vec(&document).unwrap());
        let error = SdkSnapshot::load(&unknown).unwrap_err().to_string();
        assert!(error.contains("future_authority"), "{error}");

        document["schema_version"] = serde_json::json!(13);
        let schema_thirteen =
            write_temp("schema_thirteen", &serde_json::to_vec(&document).unwrap());
        let error = SdkSnapshot::load(&schema_thirteen).unwrap_err().to_string();
        assert!(error.contains("ActorsForGC"), "{error}");
        assert!(error.contains("recapture"), "{error}");

        document["schema_version"] = serde_json::json!(12);
        document.as_object_mut().unwrap().remove("authority_model");
        let legacy = write_temp("schema_twelve", &serde_json::to_vec(&document).unwrap());
        let error = SdkSnapshot::load(&legacy).unwrap_err().to_string();
        assert!(error.contains("schema 12"), "{error}");
        assert!(error.contains("recapture"), "{error}");
        for path in [path, unknown, schema_thirteen, legacy] {
            let _ = std::fs::remove_file(path);
        }
    }

    #[test]
    fn schema_eighteen_requires_recapture_instead_of_defaulting_a_refresh_identity() {
        let snapshot = fixture();
        let mut document = serde_json::to_value(&snapshot).unwrap();
        document["schema_version"] = serde_json::json!(18);
        document
            .as_object_mut()
            .unwrap()
            .remove("runtime_refresh_id");
        let path = write_temp(
            "schema_eighteen_missing_refresh_identity",
            &serde_json::to_vec(&document).unwrap(),
        );
        let error = SdkSnapshot::load(&path).unwrap_err().to_string();
        assert!(error.contains("schema 18"), "{error}");
        assert!(error.contains("Runtime Catalog Refresh epoch"), "{error}");
        assert!(error.contains("recapture"), "{error}");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn one_pass_loader_reports_typed_startup_stages_in_order() {
        let snapshot = fixture();
        let path = write_temp(
            "one_pass_loader_stages",
            &serde_json::to_vec(&snapshot).unwrap(),
        );
        let mut stages = Vec::new();
        let loaded = SdkSnapshot::load_with_stages(&path, |stage| stages.push(stage)).unwrap();
        assert_eq!(loaded, snapshot);
        assert_eq!(
            stages,
            [
                SdkLoadStage::Reading,
                SdkLoadStage::Deserializing,
                SdkLoadStage::Normalizing,
                SdkLoadStage::Verifying,
            ]
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn pinned_authority_rejects_binding_drift_and_forbidden_semantic_records() {
        let mut snapshot = pinned_fixture();
        let SdkAuthorityModel::ReviewedBuildPinned { binding } = &mut snapshot.authority_model
        else {
            unreachable!()
        };
        binding.definition_version += 1;
        let error = snapshot.verify().unwrap_err().to_string();
        assert!(error.contains("accepted reviewed definition"), "{error}");

        let mut snapshot = pinned_fixture();
        let SdkAuthorityModel::ReviewedBuildPinned { binding } = &mut snapshot.authority_model
        else {
            unreachable!()
        };
        binding.definition_id.clear();
        let error = snapshot.verify().unwrap_err().to_string();
        assert!(error.contains("accepted reviewed definition"), "{error}");

        let mut snapshot = pinned_fixture();
        snapshot.provenance.build.module.timestamp += 1;
        let error = snapshot.verify().unwrap_err().to_string();
        assert!(error.contains("reviewed module identity"), "{error}");

        let mut snapshot = pinned_fixture();
        snapshot.provenance.build.game_version = "wrong-build".into();
        let error = snapshot.verify().unwrap_err().to_string();
        assert!(error.contains("game version"), "{error}");

        let mut snapshot = pinned_fixture();
        snapshot.runtime_request.compatibility.local_player_alias = true;
        let error = snapshot.verify().unwrap_err().to_string();
        assert!(error.contains("forbidden Bootstrap Discovery"), "{error}");

        let mut snapshot = pinned_fixture();
        snapshot.runtime_discoveries.push(runtime_record(
            &snapshot.provenance,
            RuntimeOffsetId::ComponentVelocity,
            DiscoveryOutcome::Unique {
                value: RuntimeDiscoveryValue::MemberOffset { offset: 0x20 },
            },
            CandidateAccounting {
                examined: 1,
                viable: 1,
                accepted: 1,
            },
        ));
        let error = snapshot.verify().unwrap_err().to_string();
        assert!(error.contains("forbidden Bootstrap Discovery"), "{error}");
    }
}
