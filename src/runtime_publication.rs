//! Fixed Core Offset Catalog and optional Runtime Enrichment publication.
//!
//! The selector-driven offset generator remains available for exploratory SDK
//! fields.  This module is the deliberately smaller production boundary: it
//! consumes only accepted current-capture evidence and publishes exactly five
//! core symbols plus the schema-stable optional enrichment tree.

use crate::sdk_snapshot::{
    BootstrapDiscoveryId, BootstrapDiscoveryRecord, CandidateAccounting, CoordinateKind,
    DiscoveryDebugCandidate, DiscoveryDependency, DiscoveryOutcome, DiscoveryReference,
    DiscoveryStatus, NameRegistryLayout, ObjectRegistryInstance, ObjectRegistryItemLayout,
    ObjectRegistryLayout, RegistryRole, RuntimeDiscoveryRecord, RuntimeDiscoveryValue,
    RuntimeOffsetId, RuntimePathEdge, RuntimePathLocation, RuntimePathRole, RuntimePointerRecipe,
    RuntimeRefreshId, RuntimeTransitionKind, SdkSnapshot, SemanticAnchor, ValidationEvidence,
};
use anyhow::Context;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub const OFFSETS_PROVENANCE_SCHEMA_VERSION: u32 = 7;
pub const DISCOVERY_REPORT_SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct HexU8(pub u8);

impl Serialize for HexU8 {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&format!("0x{:X}", self.0))
    }
}

impl<'de> Deserialize<'de> for HexU8 {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let encoded = String::deserialize(deserializer)?;
        let digits = encoded
            .strip_prefix("0x")
            .or_else(|| encoded.strip_prefix("0X"))
            .ok_or_else(|| serde::de::Error::custom("hex value must start with 0x"))?;
        if digits.is_empty()
            || digits.starts_with('+')
            || digits.starts_with('-')
            || digits
                .chars()
                .any(|character| !character.is_ascii_hexdigit())
        {
            return Err(serde::de::Error::custom(
                "hex value must contain unsigned hexadecimal digits",
            ));
        }
        let value = u8::from_str_radix(digits, 16)
            .map_err(|error| serde::de::Error::custom(format!("invalid u8 hex value: {error}")))?;
        Ok(Self(value))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct HexU32(pub u32);

impl Serialize for HexU32 {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&format!("0x{:X}", self.0))
    }
}

impl<'de> Deserialize<'de> for HexU32 {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let encoded = String::deserialize(deserializer)?;
        let digits = encoded.strip_prefix("0x").ok_or_else(|| {
            serde::de::Error::custom("hex value must begin with the lowercase 0x prefix")
        })?;
        if digits.is_empty()
            || !digits
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'A'..=b'F').contains(&byte))
        {
            return Err(serde::de::Error::custom(
                "hex value must contain uppercase hexadecimal digits",
            ));
        }
        let value = u32::from_str_radix(digits, 16)
            .map_err(|_| serde::de::Error::custom("hex value overflows u32"))?;
        if encoded != format!("0x{value:X}") {
            return Err(serde::de::Error::custom(
                "hex value is not in canonical uppercase form",
            ));
        }
        Ok(Self(value))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct HexU64(pub u64);

impl Serialize for HexU64 {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&format!("0x{:X}", self.0))
    }
}

impl<'de> Deserialize<'de> for HexU64 {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let encoded = String::deserialize(deserializer)?;
        let digits = encoded.strip_prefix("0x").ok_or_else(|| {
            serde::de::Error::custom("hex value must begin with the lowercase 0x prefix")
        })?;
        if digits.is_empty()
            || !digits
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'A'..=b'F').contains(&byte))
        {
            return Err(serde::de::Error::custom(
                "hex value must contain uppercase hexadecimal digits",
            ));
        }
        let value = u64::from_str_radix(digits, 16)
            .map_err(|_| serde::de::Error::custom("hex value overflows u64"))?;
        if encoded != format!("0x{value:X}") {
            return Err(serde::de::Error::custom(
                "hex value is not in canonical uppercase form",
            ));
        }
        Ok(Self(value))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublishedBuildIdentity {
    pub game_version: String,
    pub timestamp: HexU32,
    pub image_size: HexU32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthorityKind {
    BootstrapSemantic,
    RuntimeSemantic,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceRecord {
    pub authority: AuthorityKind,
    pub discovery: String,
    pub status: DiscoveryStatus,
    pub accounting: CandidateAccounting,
    pub anchors: Vec<SemanticAnchor>,
    pub validations: Vec<ValidationEvidence>,
    pub dependencies: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuthorityEvidence {
    pub records: Vec<EvidenceRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xe_callable_family: Option<XeCallableFamilyEvidence>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct XeStoragePairAlias {
    pub primary: HexU32,
    pub secondary: HexU32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct XeCallableFamilyEvidence {
    pub routine_storage_aliases: Vec<HexU32>,
    pub keyed_storage_pair_aliases: Vec<XeStoragePairAlias>,
    pub executable_extent: HexU32,
    pub supports_primary_keyed: bool,
    pub supports_secondary_keyed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Published<T> {
    pub representation: DetachedRepresentation,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coordinate: Option<CoordinateKind>,
    pub authority: AuthorityKind,
    pub value: T,
    pub provenance: AuthorityEvidence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DetachedRepresentation {
    StorageRva,
    GNamesRootRecipe,
    RegistryCardinality,
    GObjectsRegistryRecipe,
    RuntimePathRecipe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PointerDecoding {
    Raw,
    Xe {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key: Option<HexU32>,
        secondary: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum RootOperation {
    Decode { pointer: PointerDecoding },
    Dereference,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GNamesRootRecipe {
    pub registry_role: RegistryRole,
    pub registry_layout: NameRegistryLayout,
    pub storage_coordinate: CoordinateKind,
    pub storage_rva: HexU32,
    pub operations: Vec<RootOperation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inner_storage_rva: Option<HexU32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inner_resume_operation: Option<u32>,
    pub chunks_member_offset: HexU32,
    pub element_count_member_offset: HexU32,
    pub chunk_count_member_offset: HexU32,
    pub count_width: HexU32,
    pub chunks_pointer: PointerDecoding,
    pub element_count: PointerDecoding,
    pub chunk_count: PointerDecoding,
    pub entry_pointer_decodings: Vec<PointerDecoding>,
    pub entry_header: PointerDecoding,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GObjectsRegistryRecipe {
    pub registry_role: RegistryRole,
    pub registry_instance: ObjectRegistryInstance,
    pub registry_layout: ObjectRegistryLayout,
    pub storage_coordinate: CoordinateKind,
    pub array_storage_rva: HexU32,
    pub count_storage_rva: HexU32,
    pub count_relation: StorageRelation,
    pub array_pointer: PointerDecoding,
    pub item_layout: GObjectsItemLayoutRecipe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GObjectsSlotIdentityRecipe {
    pub member_offset: HexU32,
    pub width: crate::engine::SlotIdentityWidth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GObjectsItemLayoutRecipe {
    pub concrete_layout: ObjectRegistryItemLayout,
    pub member_coordinate: CoordinateKind,
    pub stride: HexU32,
    pub object_pointer_offset: HexU32,
    pub object_pointer: PointerDecoding,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot_identity: Option<GObjectsSlotIdentityRecipe>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelativeDirection {
    Before,
    Same,
    After,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StorageRelation {
    pub direction: RelativeDirection,
    pub distance: HexU32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PublishedPathRole {
    Module,
    UWorld,
    GameInstance,
    LocalPlayersArray,
    LocalPlayer,
    PlayerController,
    ActorLevel,
    ActorContainer,
    ActorArray,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PublishedTransitionKind {
    ModuleStorage,
    UObject,
    NativeContainer,
    Array,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublishedPathEdge {
    pub source: PublishedPathRole,
    pub destination: PublishedPathRole,
    pub location: PublishedPathLocation,
    #[serde(rename = "pointer_decoding")]
    pub pointer: PointerDecoding,
    pub transition: PublishedTransitionKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublishedArrayGeometry {
    pub field_offset: HexU32,
    pub data_member_offset: HexU32,
    pub count_member_offset: HexU32,
    pub capacity_member_offset: HexU32,
    #[serde(rename = "data_decoding")]
    pub data_pointer: PointerDecoding,
    #[serde(rename = "element_decoding")]
    pub element_pointer: PointerDecoding,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalPlayersPath {
    pub array: PublishedPathEdge,
    pub geometry: PublishedArrayGeometry,
    pub element_index: HexU32,
    pub element_destination: PublishedPathRole,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnershipBranch {
    pub game_instance: PublishedPathEdge,
    pub local_players: LocalPlayersPath,
    pub player_controller: PublishedPathEdge,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActorsBranch {
    pub actor_level: PublishedPathEdge,
    pub actor_container: PublishedPathEdge,
    pub actor_array: PublishedPathEdge,
    pub geometry: PublishedArrayGeometry,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeEnrichment {
    pub uworld: PublishedPathEdge,
    pub ownership: OwnershipBranch,
    pub actors: ActorsBranch,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OffsetsProvenance {
    pub schema_version: u32,
    pub build: PublishedBuildIdentity,
    pub capture_id: String,
    pub runtime_refresh_id: RuntimeRefreshId,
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
    #[serde(rename = "RUNTIME_ENRICHMENT")]
    pub runtime_enrichment: Option<Published<RuntimeEnrichment>>,
}

impl<'de> Deserialize<'de> for OffsetsProvenance {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Wire {
            schema_version: u32,
            build: PublishedBuildIdentity,
            capture_id: String,
            runtime_refresh_id: RuntimeRefreshId,
            #[serde(rename = "XENUINE_DECRYPT")]
            xenuine_decrypt: Published<HexU32>,
            #[serde(rename = "UWORLD")]
            uworld: Published<HexU32>,
            #[serde(rename = "GNAMES")]
            gnames: Published<GNamesRootRecipe>,
            #[serde(rename = "CHUNK_SIZE")]
            chunk_size: Published<HexU32>,
            #[serde(rename = "GOBJECTS")]
            gobjects: Published<GObjectsRegistryRecipe>,
            #[serde(rename = "RUNTIME_ENRICHMENT")]
            runtime_enrichment: serde_json::Value,
        }

        let wire = Wire::deserialize(deserializer)?;
        let runtime_enrichment = if wire.runtime_enrichment.is_null() {
            None
        } else {
            Some(
                serde_json::from_value(wire.runtime_enrichment)
                    .map_err(serde::de::Error::custom)?,
            )
        };
        Ok(Self {
            schema_version: wire.schema_version,
            build: wire.build,
            capture_id: wire.capture_id,
            runtime_refresh_id: wire.runtime_refresh_id,
            xenuine_decrypt: wire.xenuine_decrypt,
            uworld: wire.uworld,
            gnames: wire.gnames,
            chunk_size: wire.chunk_size,
            gobjects: wire.gobjects,
            runtime_enrichment,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreCatalog {
    pub xenuine_decrypt: u32,
    pub uworld: u32,
    pub gnames: GNamesRootRecipe,
    pub chunk_size: u32,
    pub gobjects: GObjectsRegistryRecipe,
    pub runtime_enrichment: Option<RuntimeEnrichment>,
    pub provenance: OffsetsProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DiscoveryReport {
    pub schema_version: u32,
    pub build: PublishedBuildIdentity,
    pub capture_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime_refresh_id: Option<RuntimeRefreshId>,
    pub core_complete: bool,
    pub runtime_enrichment_complete: bool,
    pub detectors: Vec<DetectorReport>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DetectorReport {
    pub discovery: String,
    pub status: DiscoveryStatus,
    pub accounting: CandidateAccounting,
    pub dependencies: Vec<DependencyReport>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocked_by: Vec<String>,
    pub predicates: Vec<ValidationEvidence>,
    pub accepted_evidence: Vec<SemanticAnchor>,
    pub rejection_summary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub debug_candidate_detail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub debug_candidates: Option<Vec<DebugCandidateReport>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DebugCandidateReport {
    pub candidate_index: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storage_rva: Option<HexU32>,
    pub steps: Vec<DebugPointerStepReport>,
    pub accepted: bool,
    pub rejection_predicates: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DebugPointerStepReport {
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub member_offset: Option<HexU32>,
    pub raw_values: Vec<HexU64>,
    pub raw_decoded_values: Vec<HexU64>,
    pub xe_decoded_values: Vec<HexU64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected_recipe: Option<PointerDecoding>,
    pub selected_values: Vec<HexU64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DependencyReport {
    pub discovery: String,
    pub status: &'static str,
}

pub fn resolve_catalog(snapshot: &SdkSnapshot) -> anyhow::Result<CoreCatalog> {
    snapshot.verify()?;
    let decrypt = required_bootstrap(snapshot, BootstrapDiscoveryId::Decrypt)?;
    let gnames = required_bootstrap(snapshot, BootstrapDiscoveryId::GNames)?;
    let gobjects = required_bootstrap(snapshot, BootstrapDiscoveryId::GObjects)?;
    let gworld = required_runtime(snapshot, RuntimeOffsetId::GWorld)?;

    let (decrypt_value, decrypt_evidence) = match decrypt {
        BootstrapDiscoveryRecord::Decrypt(record) => (
            require_unique(&record.outcome, "XENUINE_DECRYPT")?,
            bootstrap_evidence(
                BootstrapDiscoveryId::Decrypt,
                record.outcome.status(),
                record.accounting,
                &record.anchors,
                &record.validations,
                &record.dependencies,
            ),
        ),
        _ => unreachable!("bootstrap lookup returned the requested variant"),
    };
    let (gnames_value, gnames_evidence) = match gnames {
        BootstrapDiscoveryRecord::GNames(record) => (
            require_unique(&record.outcome, "GNAMES")?,
            bootstrap_evidence(
                BootstrapDiscoveryId::GNames,
                record.outcome.status(),
                record.accounting,
                &record.anchors,
                &record.validations,
                &record.dependencies,
            ),
        ),
        _ => unreachable!("bootstrap lookup returned the requested variant"),
    };
    let (gobjects_value, gobjects_evidence) = match gobjects {
        BootstrapDiscoveryRecord::GObjects(record) => (
            require_unique(&record.outcome, "GOBJECTS")?,
            bootstrap_evidence(
                BootstrapDiscoveryId::GObjects,
                record.outcome.status(),
                record.accounting,
                &record.anchors,
                &record.validations,
                &record.dependencies,
            ),
        ),
        _ => unreachable!("bootstrap lookup returned the requested variant"),
    };
    let gworld_rva = match require_unique(&gworld.outcome, "UWORLD")? {
        RuntimeDiscoveryValue::StorageRva { rva } => *rva,
        _ => anyhow::bail!("UWORLD discovery has the wrong closed value type"),
    };

    let gnames_recipe = gnames_recipe(gnames_value)?;
    let gobjects_recipe = gobjects_recipe(gobjects_value, snapshot)?;
    let runtime_enrichment = resolve_runtime_enrichment(snapshot)?;
    let runtime_provenance = runtime_enrichment.as_ref().map(|value| Published {
        representation: DetachedRepresentation::RuntimePathRecipe,
        coordinate: None,
        authority: AuthorityKind::RuntimeSemantic,
        value: value.clone(),
        provenance: AuthorityEvidence {
            records: [
                RuntimeOffsetId::GWorld,
                RuntimeOffsetId::GameInstance,
                RuntimeOffsetId::LocalPlayers,
                RuntimeOffsetId::PlayerController,
                RuntimeOffsetId::ActorsArray,
            ]
            .into_iter()
            .map(|id| {
                runtime_evidence(
                    required_runtime(snapshot, id).expect("accepted enrichment record exists"),
                )
            })
            .collect(),
            xe_callable_family: None,
        },
    });
    let build = published_build(snapshot);
    let provenance = OffsetsProvenance {
        schema_version: OFFSETS_PROVENANCE_SCHEMA_VERSION,
        build,
        capture_id: snapshot.provenance.capture_id.as_str().to_owned(),
        runtime_refresh_id: snapshot
            .runtime_refresh_id
            .clone()
            .context("fixed Offset Catalog requires one accepted runtime refresh identity")?,
        xenuine_decrypt: Published {
            representation: DetachedRepresentation::StorageRva,
            coordinate: Some(CoordinateKind::StorageRva),
            authority: AuthorityKind::BootstrapSemantic,
            value: HexU32(decrypt_value.routine_storage_rva),
            provenance: AuthorityEvidence {
                records: vec![decrypt_evidence],
                xe_callable_family: Some(XeCallableFamilyEvidence {
                    routine_storage_aliases: if decrypt_value.routine_storage_aliases.is_empty() {
                        vec![HexU32(decrypt_value.routine_storage_rva)]
                    } else {
                        decrypt_value
                            .routine_storage_aliases
                            .iter()
                            .copied()
                            .map(HexU32)
                            .collect()
                    },
                    keyed_storage_pair_aliases: decrypt_value
                        .keyed_storage_pair_aliases
                        .iter()
                        .map(|[primary, secondary]| XeStoragePairAlias {
                            primary: HexU32(*primary),
                            secondary: HexU32(*secondary),
                        })
                        .collect(),
                    executable_extent: HexU32(decrypt_value.executable_extent),
                    supports_primary_keyed: decrypt_value.supports_primary_keyed,
                    supports_secondary_keyed: decrypt_value.supports_secondary_keyed,
                }),
            },
        },
        uworld: Published {
            representation: DetachedRepresentation::StorageRva,
            coordinate: Some(CoordinateKind::StorageRva),
            authority: AuthorityKind::RuntimeSemantic,
            value: HexU32(gworld_rva),
            provenance: AuthorityEvidence {
                records: vec![runtime_evidence(gworld)],
                xe_callable_family: None,
            },
        },
        gnames: Published {
            representation: DetachedRepresentation::GNamesRootRecipe,
            coordinate: None,
            authority: AuthorityKind::BootstrapSemantic,
            value: gnames_recipe.clone(),
            provenance: AuthorityEvidence {
                records: vec![gnames_evidence.clone()],
                xe_callable_family: None,
            },
        },
        chunk_size: Published {
            representation: DetachedRepresentation::RegistryCardinality,
            coordinate: None,
            authority: AuthorityKind::BootstrapSemantic,
            value: HexU32(gnames_value.chunk_size),
            provenance: AuthorityEvidence {
                records: vec![gnames_evidence],
                xe_callable_family: None,
            },
        },
        gobjects: Published {
            representation: DetachedRepresentation::GObjectsRegistryRecipe,
            coordinate: None,
            authority: AuthorityKind::BootstrapSemantic,
            value: gobjects_recipe.clone(),
            provenance: AuthorityEvidence {
                records: vec![gobjects_evidence],
                xe_callable_family: None,
            },
        },
        runtime_enrichment: runtime_provenance,
    };
    validate_provenance(&provenance)?;
    Ok(CoreCatalog {
        xenuine_decrypt: decrypt_value.routine_storage_rva,
        uworld: gworld_rva,
        gnames: gnames_recipe,
        chunk_size: gnames_value.chunk_size,
        gobjects: gobjects_recipe,
        runtime_enrichment,
        provenance,
    })
}

fn required_bootstrap(
    snapshot: &SdkSnapshot,
    id: BootstrapDiscoveryId,
) -> anyhow::Result<&BootstrapDiscoveryRecord> {
    snapshot
        .bootstrap_discoveries
        .iter()
        .find(|record| record.id() == id)
        .with_context(|| format!("required core bootstrap discovery {id:?} is missing"))
}

fn required_runtime(
    snapshot: &SdkSnapshot,
    id: RuntimeOffsetId,
) -> anyhow::Result<&RuntimeDiscoveryRecord> {
    snapshot
        .runtime_discoveries
        .iter()
        .find(|record| record.id == id)
        .with_context(|| format!("required runtime discovery {id:?} is missing"))
}

fn require_unique<'a, T>(outcome: &'a DiscoveryOutcome<T>, label: &str) -> anyhow::Result<&'a T> {
    outcome.value().with_context(|| {
        format!(
            "{label} is not uniquely accepted in the current capture ({:?})",
            outcome.status()
        )
    })
}

fn gnames_recipe(value: &crate::sdk_snapshot::GNamesValue) -> anyhow::Result<GNamesRootRecipe> {
    if !value.root_steps.is_empty() {
        anyhow::bail!(
            "GNAMES uses an unpublishable custom root transform; schema 7 accepts only explicit Raw/Xe operations"
        );
    }
    let mut operations = Vec::new();
    if value.root_xe_steps.is_empty() {
        operations.push(RootOperation::Decode {
            pointer: PointerDecoding::Xe {
                key: None,
                secondary: false,
            },
        });
    } else {
        for step in &value.root_xe_steps {
            operations.push(RootOperation::Decode {
                pointer: PointerDecoding::Xe {
                    key: Some(HexU32(step.key)),
                    secondary: step.secondary,
                },
            });
            if step.dereference_after {
                operations.push(RootOperation::Dereference);
            }
        }
    }
    for _ in 0..value.root_pointer_dereferences {
        operations.push(RootOperation::Dereference);
        operations.push(RootOperation::Decode {
            pointer: PointerDecoding::Xe {
                key: None,
                secondary: false,
            },
        });
    }
    let chunks_pointer = value.chunks_xe_key.map_or(
        PointerDecoding::Xe {
            key: None,
            secondary: false,
        },
        |key| PointerDecoding::Xe {
            key: Some(HexU32(key.key)),
            secondary: key.secondary,
        },
    );
    let count_pointer = |key: Option<crate::engine::GNamesXeKey>| {
        key.map_or_else(
            || {
                if value.counts_encrypted {
                    PointerDecoding::Xe {
                        key: None,
                        secondary: false,
                    }
                } else {
                    PointerDecoding::Raw
                }
            },
            |key| PointerDecoding::Xe {
                key: Some(HexU32(key.key)),
                secondary: key.secondary,
            },
        )
    };
    let mut entry_pointer_decodings = vec![PointerDecoding::Raw];
    entry_pointer_decodings.extend(value.entry_xe_keys.iter().map(|key| PointerDecoding::Xe {
        key: Some(HexU32(*key)),
        secondary: false,
    }));
    let entry_header = value.entry_header_xe_key.map_or(
        PointerDecoding::Xe {
            key: None,
            secondary: false,
        },
        |key| PointerDecoding::Xe {
            key: Some(HexU32(key.key)),
            secondary: key.secondary,
        },
    );
    Ok(GNamesRootRecipe {
        registry_role: value.registry_role,
        registry_layout: value.registry_layout,
        storage_coordinate: value.storage_coordinate,
        storage_rva: HexU32(value.storage_rva),
        operations,
        inner_storage_rva: value.inner_storage_rva.map(HexU32),
        inner_resume_operation: value.inner_resume_operation,
        chunks_member_offset: HexU32(value.pointer_read_offset),
        element_count_member_offset: HexU32(value.element_count_offset),
        chunk_count_member_offset: HexU32(value.chunk_count_offset),
        count_width: HexU32(u32::from(value.count_width)),
        chunks_pointer,
        element_count: count_pointer(value.element_count_xe_key),
        chunk_count: count_pointer(value.chunk_count_xe_key),
        entry_pointer_decodings,
        entry_header,
    })
}

fn gobjects_recipe(
    value: &crate::sdk_snapshot::GObjectsValue,
    snapshot: &SdkSnapshot,
) -> anyhow::Result<GObjectsRegistryRecipe> {
    let count_storage = i64::from(value.array_storage_rva) + i64::from(value.count_delta);
    if count_storage <= 0 || count_storage >= i64::from(snapshot.provenance.build.module.image_size)
    {
        anyhow::bail!("GOBJECTS count relation resolves outside the captured module");
    }
    let pointer = |value: crate::sdk_snapshot::PointerDecodingValue| match value {
        crate::sdk_snapshot::PointerDecodingValue::Raw => PointerDecoding::Raw,
        crate::sdk_snapshot::PointerDecodingValue::Xe { key, secondary } => PointerDecoding::Xe {
            key: key.map(HexU32),
            secondary,
        },
    };
    Ok(GObjectsRegistryRecipe {
        registry_role: value.registry_role,
        registry_instance: value.registry_instance,
        registry_layout: value.registry_layout,
        storage_coordinate: value.storage_coordinate,
        array_storage_rva: HexU32(value.array_storage_rva),
        count_storage_rva: HexU32(count_storage as u32),
        count_relation: StorageRelation {
            direction: if value.count_delta < 0 {
                RelativeDirection::Before
            } else if value.count_delta == 0 {
                RelativeDirection::Same
            } else {
                RelativeDirection::After
            },
            distance: HexU32(value.count_delta.unsigned_abs()),
        },
        array_pointer: pointer(value.array_pointer),
        item_layout: GObjectsItemLayoutRecipe {
            concrete_layout: value.item_layout.concrete_layout,
            member_coordinate: value.item_layout.member_coordinate,
            stride: HexU32(value.item_layout.stride),
            object_pointer_offset: HexU32(value.item_layout.object_pointer_offset),
            object_pointer: pointer(value.item_layout.object_pointer),
            slot_identity: value.item_layout.slot_identity.map(|identity| {
                GObjectsSlotIdentityRecipe {
                    member_offset: HexU32(identity.member_offset),
                    width: identity.width,
                }
            }),
        },
    })
}

fn resolve_runtime_enrichment(snapshot: &SdkSnapshot) -> anyhow::Result<Option<RuntimeEnrichment>> {
    match build_runtime_enrichment(snapshot) {
        Ok(enrichment) => Ok(Some(enrichment)),
        // Runtime Enrichment is one optional atomic layer. Any missing edge,
        // validation, dependency, or typed geometry degrades the whole layer
        // to None while leaving the independently complete core usable.
        Err(_) => Ok(None),
    }
}

fn build_runtime_enrichment(snapshot: &SdkSnapshot) -> anyhow::Result<RuntimeEnrichment> {
    let ids = [
        RuntimeOffsetId::GWorld,
        RuntimeOffsetId::GameInstance,
        RuntimeOffsetId::LocalPlayers,
        RuntimeOffsetId::PlayerController,
        RuntimeOffsetId::ActorsArray,
    ];
    let records = ids
        .into_iter()
        .map(|id| required_runtime(snapshot, id))
        .collect::<anyhow::Result<Vec<_>>>()?;
    if records
        .iter()
        .any(|record| record.outcome.status() != DiscoveryStatus::Unique)
    {
        anyhow::bail!("one or more Runtime Enrichment detectors are unresolved");
    }
    let gworld = edge(records[0], RuntimePathRole::Module, RuntimePathRole::World)?;
    let game_instance = edge(
        records[1],
        RuntimePathRole::World,
        RuntimePathRole::GameInstance,
    )?;
    let local_players_edge = edge(
        records[2],
        RuntimePathRole::GameInstance,
        RuntimePathRole::LocalPlayers,
    )?;
    let local_players_geometry = published_array(records[2])?;
    let player_controller = edge(
        records[3],
        RuntimePathRole::LocalPlayer,
        RuntimePathRole::PlayerController,
    )?;
    let actor_level = edge(records[4], RuntimePathRole::World, RuntimePathRole::Level)?;
    let actor_container = edge(
        records[4],
        RuntimePathRole::Level,
        RuntimePathRole::NativeActorContainer,
    )?;
    let actor_array = edge(
        records[4],
        RuntimePathRole::NativeActorContainer,
        RuntimePathRole::ActorArray,
    )?;
    let actor_geometry = published_array(records[4])?;
    for record in [records[2], records[4]] {
        for required in [
            crate::sdk_snapshot::ValidationPredicate::BoundedCount,
            crate::sdk_snapshot::ValidationPredicate::ExactClassMembership,
        ] {
            if !record
                .validations
                .iter()
                .any(|validation| validation.predicate == required)
            {
                anyhow::bail!(
                    "runtime enrichment {:?} lacks required {:?} validation",
                    record.id,
                    required
                );
            }
        }
    }
    Ok(RuntimeEnrichment {
        uworld: publish_edge(gworld, None, None)?,
        ownership: OwnershipBranch {
            game_instance: publish_edge(game_instance, None, None)?,
            local_players: LocalPlayersPath {
                array: publish_edge(local_players_edge, None, None)?,
                geometry: local_players_geometry,
                element_index: HexU32(0),
                element_destination: PublishedPathRole::LocalPlayer,
            },
            player_controller: publish_edge(player_controller, None, None)?,
        },
        actors: ActorsBranch {
            actor_level: publish_edge(
                actor_level,
                Some(PublishedPathRole::UWorld),
                Some(PublishedPathRole::ActorLevel),
            )?,
            actor_container: publish_edge(
                actor_container,
                Some(PublishedPathRole::ActorLevel),
                Some(PublishedPathRole::ActorContainer),
            )?,
            actor_array: publish_edge(
                actor_array,
                Some(PublishedPathRole::ActorContainer),
                Some(PublishedPathRole::ActorArray),
            )?,
            geometry: actor_geometry,
        },
    })
}

fn edge(
    record: &RuntimeDiscoveryRecord,
    source: RuntimePathRole,
    destination: RuntimePathRole,
) -> anyhow::Result<&RuntimePathEdge> {
    let path = record
        .path
        .as_ref()
        .with_context(|| format!("accepted {:?} lacks a detached path", record.id))?;
    let matches = path
        .edges
        .iter()
        .filter(|edge| edge.source == source && edge.destination == destination)
        .collect::<Vec<_>>();
    match matches.as_slice() {
        [edge] => Ok(*edge),
        _ => anyhow::bail!(
            "accepted {:?} contains {} {:?}->{:?} edges",
            record.id,
            matches.len(),
            source,
            destination
        ),
    }
}

fn published_array(record: &RuntimeDiscoveryRecord) -> anyhow::Result<PublishedArrayGeometry> {
    let array = record
        .path
        .as_ref()
        .and_then(|path| path.array.as_ref())
        .with_context(|| format!("accepted {:?} lacks array geometry", record.id))?;
    Ok(PublishedArrayGeometry {
        field_offset: HexU32(array.field_offset),
        data_member_offset: HexU32(array.data_member_offset),
        count_member_offset: HexU32(array.count_member_offset),
        capacity_member_offset: HexU32(array.capacity_member_offset),
        data_pointer: pointer(array.data_recipe),
        element_pointer: pointer(array.element_recipe),
    })
}

fn publish_edge(
    edge: &RuntimePathEdge,
    source: Option<PublishedPathRole>,
    destination: Option<PublishedPathRole>,
) -> anyhow::Result<PublishedPathEdge> {
    let source = source.map_or_else(|| published_role(edge.source), Ok)?;
    let destination = destination.map_or_else(|| published_role(edge.destination), Ok)?;
    let location = match edge.location {
        RuntimePathLocation::ModuleRva(value) => PublishedPathLocation::ModuleRva(HexU32(value)),
        RuntimePathLocation::StorageRva(value) => PublishedPathLocation::StorageRva(HexU32(value)),
        RuntimePathLocation::MemberOffset(value) => {
            PublishedPathLocation::MemberOffset(HexU32(value))
        }
    };
    let transition = match edge.transition {
        RuntimeTransitionKind::ModuleStorage => PublishedTransitionKind::ModuleStorage,
        RuntimeTransitionKind::UObject | RuntimeTransitionKind::Pointer => {
            PublishedTransitionKind::UObject
        }
        RuntimeTransitionKind::NativeContainer => PublishedTransitionKind::NativeContainer,
        RuntimeTransitionKind::Array => PublishedTransitionKind::Array,
        RuntimeTransitionKind::Inline => {
            anyhow::bail!("first-milestone runtime enrichment cannot contain inline edges")
        }
    };
    Ok(PublishedPathEdge {
        source,
        destination,
        location,
        pointer: pointer(edge.pointer_recipe),
        transition,
    })
}

fn published_role(role: RuntimePathRole) -> anyhow::Result<PublishedPathRole> {
    match role {
        RuntimePathRole::Module => Ok(PublishedPathRole::Module),
        RuntimePathRole::World => Ok(PublishedPathRole::UWorld),
        RuntimePathRole::GameInstance => Ok(PublishedPathRole::GameInstance),
        RuntimePathRole::LocalPlayers => Ok(PublishedPathRole::LocalPlayersArray),
        RuntimePathRole::LocalPlayer => Ok(PublishedPathRole::LocalPlayer),
        RuntimePathRole::PlayerController => Ok(PublishedPathRole::PlayerController),
        RuntimePathRole::Level => Ok(PublishedPathRole::ActorLevel),
        RuntimePathRole::NativeActorContainer => Ok(PublishedPathRole::ActorContainer),
        RuntimePathRole::ActorArray => Ok(PublishedPathRole::ActorArray),
        _ => {
            anyhow::bail!("out-of-scope runtime role {role:?} entered first-milestone publication")
        }
    }
}

fn pointer(recipe: RuntimePointerRecipe) -> PointerDecoding {
    match recipe {
        RuntimePointerRecipe::Raw => PointerDecoding::Raw,
        RuntimePointerRecipe::CurrentInvocationXe => PointerDecoding::Xe {
            key: None,
            secondary: false,
        },
    }
}

fn published_build(snapshot: &SdkSnapshot) -> PublishedBuildIdentity {
    PublishedBuildIdentity {
        game_version: snapshot.provenance.build.game_version.clone(),
        timestamp: HexU32(snapshot.provenance.build.module.timestamp),
        image_size: HexU32(snapshot.provenance.build.module.image_size),
    }
}

fn dependencies(values: &[DiscoveryDependency]) -> Vec<String> {
    let mut dependencies = values
        .iter()
        .map(|dependency| discovery_name(&dependency.discovery))
        .collect::<Vec<_>>();
    dependencies.sort();
    dependencies.dedup();
    dependencies
}

fn discovery_name(reference: &DiscoveryReference) -> String {
    match reference {
        DiscoveryReference::Bootstrap(id) => format!("bootstrap::{id:?}"),
        DiscoveryReference::Runtime(id) => format!("runtime::{id:?}"),
        DiscoveryReference::ExactDeclaration(selector) => format!(
            "declaration::{}::{:?}::{}::{}",
            selector.package, selector.owner_kind, selector.owner, selector.property
        ),
    }
}

fn bootstrap_evidence(
    id: BootstrapDiscoveryId,
    status: DiscoveryStatus,
    accounting: CandidateAccounting,
    anchors: &[SemanticAnchor],
    validations: &[ValidationEvidence],
    discovery_dependencies: &[DiscoveryDependency],
) -> EvidenceRecord {
    EvidenceRecord {
        authority: AuthorityKind::BootstrapSemantic,
        discovery: format!("{id:?}"),
        status,
        accounting,
        anchors: canonical_anchors(anchors),
        validations: canonical_validations(validations),
        dependencies: dependencies(discovery_dependencies),
    }
}

fn runtime_evidence(record: &RuntimeDiscoveryRecord) -> EvidenceRecord {
    EvidenceRecord {
        authority: AuthorityKind::RuntimeSemantic,
        discovery: format!("{:?}", record.id),
        status: record.outcome.status(),
        accounting: record.accounting,
        anchors: canonical_anchors(&record.anchors),
        validations: canonical_validations(&record.validations),
        dependencies: dependencies(&record.dependencies),
    }
}

fn canonical_anchors(values: &[SemanticAnchor]) -> Vec<SemanticAnchor> {
    let mut values = values.to_vec();
    values
        .sort_by_key(|value| serde_json::to_string(value).unwrap_or_else(|_| format!("{value:?}")));
    values.dedup();
    values
}

fn canonical_validations(values: &[ValidationEvidence]) -> Vec<ValidationEvidence> {
    let mut values = values.to_vec();
    values
        .sort_by_key(|value| serde_json::to_string(value).unwrap_or_else(|_| format!("{value:?}")));
    values.dedup();
    values
}

pub fn validate_provenance(document: &OffsetsProvenance) -> anyhow::Result<()> {
    if document.schema_version != OFFSETS_PROVENANCE_SCHEMA_VERSION {
        anyhow::bail!(
            "unsupported offsets-provenance schema {} (expected {}); schema 4 scalar catalogs require a new capture and typed generation",
            document.schema_version,
            OFFSETS_PROVENANCE_SCHEMA_VERSION
        );
    }
    if document.capture_id.trim().is_empty() || document.build.game_version.trim().is_empty() {
        anyhow::bail!("offsets provenance identity is incomplete");
    }
    if document.runtime_refresh_id.as_str().trim().is_empty() {
        anyhow::bail!("offsets provenance runtime refresh identity is incomplete");
    }
    if document.build.image_size.0 == 0 {
        anyhow::bail!("offsets provenance build image size cannot be zero");
    }
    validate_published_contract(
        "XENUINE_DECRYPT",
        &document.xenuine_decrypt,
        DetachedRepresentation::StorageRva,
        Some(CoordinateKind::StorageRva),
        AuthorityKind::BootstrapSemantic,
    )?;
    validate_published_contract(
        "UWORLD",
        &document.uworld,
        DetachedRepresentation::StorageRva,
        Some(CoordinateKind::StorageRva),
        AuthorityKind::RuntimeSemantic,
    )?;
    validate_published_contract(
        "GNAMES",
        &document.gnames,
        DetachedRepresentation::GNamesRootRecipe,
        None,
        AuthorityKind::BootstrapSemantic,
    )?;
    validate_published_contract(
        "CHUNK_SIZE",
        &document.chunk_size,
        DetachedRepresentation::RegistryCardinality,
        None,
        AuthorityKind::BootstrapSemantic,
    )?;
    validate_published_contract(
        "GOBJECTS",
        &document.gobjects,
        DetachedRepresentation::GObjectsRegistryRecipe,
        None,
        AuthorityKind::BootstrapSemantic,
    )?;
    for (name, evidence) in [
        ("XENUINE_DECRYPT", &document.xenuine_decrypt.provenance),
        ("UWORLD", &document.uworld.provenance),
        ("GNAMES", &document.gnames.provenance),
        ("CHUNK_SIZE", &document.chunk_size.provenance),
        ("GOBJECTS", &document.gobjects.provenance),
    ] {
        validate_authority(name, evidence)?;
    }
    let family = document
        .xenuine_decrypt
        .provenance
        .xe_callable_family
        .as_ref()
        .context("XENUINE_DECRYPT lacks normalized callable-family evidence")?;
    validate_storage_rva(
        "XENUINE_DECRYPT",
        document.xenuine_decrypt.value,
        document.build.image_size,
    )?;
    validate_storage_rva("UWORLD", document.uworld.value, document.build.image_size)?;
    validate_storage_rva(
        "GNAMES storage",
        document.gnames.value.storage_rva,
        document.build.image_size,
    )?;
    if document.gnames.value.registry_layout == NameRegistryLayout::FNamePool {
        anyhow::bail!(
            "GNAMES uses unsupported Name Registry Layout FNamePool without proved pool grammar"
        );
    }
    if document.gnames.value.registry_role != RegistryRole::GNames
        || document.gnames.value.registry_layout != NameRegistryLayout::ChunkedNameEntryArray
        || document.gnames.value.storage_coordinate != CoordinateKind::StorageRva
    {
        anyhow::bail!(
            "GNAMES must retain the GNames role, Chunked Name Entry Array layout, and Storage RVA coordinate"
        );
    }
    if document.gnames.value.inner_storage_rva.is_some()
        != document.gnames.value.inner_resume_operation.is_some()
    {
        anyhow::bail!(
            "GNAMES inner checkpoint must retain both storage and resume-operation evidence"
        );
    }
    if let (Some(inner), Some(resume)) = (
        document.gnames.value.inner_storage_rva,
        document.gnames.value.inner_resume_operation,
    ) {
        validate_storage_rva("GNAMES inner storage", inner, document.build.image_size)?;
        // Allow `resume == operations.len()` (i.e., "resume after the final
        // op") for 1-step recipes where inner_storage_rva is synthesized to
        // match storage_rva.
        if resume == 0
            || usize::try_from(resume).map_or(true, |resume| {
                resume > document.gnames.value.operations.len()
            })
        {
            anyhow::bail!(
                "GNAMES inner checkpoint resume operation is outside the complete root recipe"
            );
        }
    }
    validate_storage_rva(
        "GOBJECTS array storage",
        document.gobjects.value.array_storage_rva,
        document.build.image_size,
    )?;
    validate_storage_rva(
        "GOBJECTS count storage",
        document.gobjects.value.count_storage_rva,
        document.build.image_size,
    )?;
    if document.gobjects.value.registry_role != RegistryRole::GObjects
        || document.gobjects.value.registry_instance != ObjectRegistryInstance::GUObjectArray
        || document.gobjects.value.registry_layout != ObjectRegistryLayout::FUObjectArray
        || document.gobjects.value.storage_coordinate != CoordinateKind::StorageRva
        || document.gobjects.value.item_layout.concrete_layout
            != ObjectRegistryItemLayout::FUObjectItem
        || document.gobjects.value.item_layout.member_coordinate != CoordinateKind::MemberOffset
    {
        anyhow::bail!(
            "GOBJECTS must keep the GObjects role, GUObjectArray instance, FUObjectArray layout, FUObjectItem layout, and storage/member coordinates distinct"
        );
    }
    if family.routine_storage_aliases.first().copied() != Some(document.xenuine_decrypt.value)
        || family.executable_extent.0 == 0
    {
        anyhow::bail!(
            "XENUINE_DECRYPT callable-family aliases do not begin with the canonical storage"
        );
    }
    if family
        .routine_storage_aliases
        .windows(2)
        .any(|pair| pair[0] >= pair[1])
    {
        anyhow::bail!("XENUINE_DECRYPT routine storage aliases must be sorted and unique");
    }
    for alias in &family.routine_storage_aliases {
        validate_storage_rva(
            "XENUINE_DECRYPT routine storage alias",
            *alias,
            document.build.image_size,
        )?;
    }
    if family.keyed_storage_pair_aliases.windows(2).any(|pair| {
        pair[0].primary > pair[1].primary
            || pair[0].primary == pair[1].primary && pair[0].secondary >= pair[1].secondary
    }) {
        anyhow::bail!("XENUINE_DECRYPT keyed storage-pair aliases must be sorted and unique");
    }
    for pair in &family.keyed_storage_pair_aliases {
        validate_storage_rva(
            "XENUINE_DECRYPT keyed primary storage alias",
            pair.primary,
            document.build.image_size,
        )?;
        validate_storage_rva(
            "XENUINE_DECRYPT keyed secondary storage alias",
            pair.secondary,
            document.build.image_size,
        )?;
    }
    for (name, evidence) in [
        ("UWORLD", &document.uworld.provenance),
        ("GNAMES", &document.gnames.provenance),
        ("CHUNK_SIZE", &document.chunk_size.provenance),
        ("GOBJECTS", &document.gobjects.provenance),
    ] {
        if evidence.xe_callable_family.is_some() {
            anyhow::bail!("{name} unexpectedly contains XeDecrypt callable-family evidence");
        }
    }
    if let Some(enrichment) = &document.runtime_enrichment {
        validate_published_contract(
            "RUNTIME_ENRICHMENT",
            enrichment,
            DetachedRepresentation::RuntimePathRecipe,
            None,
            AuthorityKind::RuntimeSemantic,
        )?;
        validate_authority("RUNTIME_ENRICHMENT", &enrichment.provenance)?;
        let PublishedPathLocation::StorageRva(enrichment_uworld) = enrichment.value.uworld.location
        else {
            anyhow::bail!(
                "Runtime Enrichment UWorld must begin at the matching GWorld Storage RVA"
            );
        };
        if enrichment_uworld != document.uworld.value {
            anyhow::bail!(
                "Runtime Enrichment UWorld root does not match the public UWORLD storage RVA"
            );
        }
    }
    if document.gnames.value.operations.is_empty() {
        anyhow::bail!("GNAMES recipe has no ordered root operations");
    }
    if !matches!(
        document.gnames.value.operations.first(),
        Some(RootOperation::Decode { .. })
    ) || !matches!(
        document.gnames.value.operations.last(),
        Some(RootOperation::Decode { .. })
    ) {
        anyhow::bail!("GNAMES ordered root operations must begin and end with decoding");
    }
    if document
        .gnames
        .value
        .operations
        .windows(2)
        .any(|operations| {
            matches!(
                operations,
                [RootOperation::Dereference, RootOperation::Dereference]
            )
        })
        || document.gnames.value.operations.iter().any(|operation| {
            matches!(
                operation,
                RootOperation::Decode {
                    pointer: PointerDecoding::Raw
                }
            )
        })
    {
        anyhow::bail!("GNAMES root operations do not form an ordered Xe/dereference recipe");
    }
    for operation in &document.gnames.value.operations {
        if let RootOperation::Decode { pointer } = operation {
            validate_pointer_decoding("GNAMES root operation", *pointer)?;
        }
    }
    if !matches!(document.gnames.value.count_width.0, 4 | 8)
        || document.gnames.value.entry_pointer_decodings.is_empty()
    {
        anyhow::bail!("GNAMES recipe has incomplete count or entry decoding geometry");
    }
    validate_pointer_decoding(
        "GNAMES chunks pointer",
        document.gnames.value.chunks_pointer,
    )?;
    validate_pointer_decoding("GNAMES entry header", document.gnames.value.entry_header)?;
    if !matches!(
        document.gnames.value.chunks_pointer,
        PointerDecoding::Xe { .. }
    ) || !matches!(
        document.gnames.value.entry_header,
        PointerDecoding::Xe { .. }
    ) {
        anyhow::bail!("GNAMES chunks and entry-header pointers must retain Xe decoding");
    }
    for pointer in &document.gnames.value.entry_pointer_decodings {
        validate_pointer_decoding("GNAMES entry pointer", *pointer)?;
    }
    for pointer in [
        document.gnames.value.element_count,
        document.gnames.value.chunk_count,
    ] {
        validate_pointer_decoding("GNAMES count", pointer)?;
    }
    let related_count = match document.gobjects.value.count_relation.direction {
        RelativeDirection::Before => document
            .gobjects
            .value
            .array_storage_rva
            .0
            .checked_sub(document.gobjects.value.count_relation.distance.0),
        RelativeDirection::Same => Some(document.gobjects.value.array_storage_rva.0),
        RelativeDirection::After => document
            .gobjects
            .value
            .array_storage_rva
            .0
            .checked_add(document.gobjects.value.count_relation.distance.0),
    };
    if related_count != Some(document.gobjects.value.count_storage_rva.0) {
        anyhow::bail!("GOBJECTS count storage does not agree with its typed relation");
    }
    if document.gobjects.value.count_relation.distance.0 == 0
        && document.gobjects.value.count_relation.direction != RelativeDirection::Same
        || document.gobjects.value.count_relation.distance.0 != 0
            && document.gobjects.value.count_relation.direction == RelativeDirection::Same
    {
        anyhow::bail!("GOBJECTS count relation is not canonically directed");
    }
    validate_pointer_decoding(
        "GOBJECTS array pointer",
        document.gobjects.value.array_pointer,
    )?;
    if !matches!(
        document.gobjects.value.array_pointer,
        PointerDecoding::Xe { .. }
    ) {
        anyhow::bail!("GOBJECTS array storage must retain Xe decoding");
    }
    validate_pointer_decoding(
        "GOBJECTS item UObject pointer",
        document.gobjects.value.item_layout.object_pointer,
    )?;
    if document.gobjects.value.item_layout.slot_identity.is_some() {
        anyhow::bail!("GOBJECTS slot identity is unsupported until serial semantics are proven");
    }
    if document.chunk_size.value.0 == 0
        || document.gobjects.value.item_layout.stride.0 == 0
        || !document
            .gobjects
            .value
            .item_layout
            .stride
            .0
            .is_multiple_of(8)
        || !document
            .gobjects
            .value
            .item_layout
            .object_pointer_offset
            .0
            .is_multiple_of(8)
        || document
            .gobjects
            .value
            .item_layout
            .object_pointer_offset
            .0
            .saturating_add(8)
            > document.gobjects.value.item_layout.stride.0
    {
        anyhow::bail!("core registry recipe geometry is incomplete");
    }
    if let Some(enrichment) = &document.runtime_enrichment {
        validate_runtime_enrichment(&enrichment.value)?;
    }
    Ok(())
}

fn validate_pointer_decoding(name: &str, pointer: PointerDecoding) -> anyhow::Result<()> {
    if matches!(
        pointer,
        PointerDecoding::Xe {
            key: None,
            secondary: true
        }
    ) {
        anyhow::bail!("{name} selects the secondary Xe ABI without a key");
    }
    Ok(())
}

fn validate_storage_rva(name: &str, value: HexU32, image_size: HexU32) -> anyhow::Result<()> {
    if value.0 == 0 || value.0 >= image_size.0 {
        anyhow::bail!(
            "{name} RVA 0x{:X} is outside the captured image size 0x{:X}",
            value.0,
            image_size.0
        );
    }
    Ok(())
}

fn validate_runtime_enrichment(value: &RuntimeEnrichment) -> anyhow::Result<()> {
    validate_path_edge(
        "Runtime Enrichment UWorld",
        &value.uworld,
        PublishedPathRole::Module,
        PublishedPathRole::UWorld,
        PublishedTransitionKind::ModuleStorage,
        true,
    )?;
    if !matches!(value.uworld.location, PublishedPathLocation::StorageRva(_)) {
        anyhow::bail!("Runtime Enrichment UWorld must begin at a GWorld Storage RVA");
    }
    if !matches!(value.uworld.pointer, PointerDecoding::Xe { .. }) {
        anyhow::bail!("Runtime Enrichment UWorld storage must use Xe decoding");
    }

    validate_path_edge(
        "Runtime Enrichment GameInstance",
        &value.ownership.game_instance,
        PublishedPathRole::UWorld,
        PublishedPathRole::GameInstance,
        PublishedTransitionKind::UObject,
        false,
    )?;
    validate_path_edge(
        "Runtime Enrichment LocalPlayers",
        &value.ownership.local_players.array,
        PublishedPathRole::GameInstance,
        PublishedPathRole::LocalPlayersArray,
        PublishedTransitionKind::Array,
        false,
    )?;
    if value.ownership.local_players.element_index != HexU32(0)
        || value.ownership.local_players.element_destination != PublishedPathRole::LocalPlayer
    {
        anyhow::bail!("Runtime Enrichment LocalPlayers must consume element zero as LocalPlayer");
    }
    validate_array_geometry(
        "Runtime Enrichment LocalPlayers",
        &value.ownership.local_players.array,
        &value.ownership.local_players.geometry,
    )?;
    validate_path_edge(
        "Runtime Enrichment PlayerController",
        &value.ownership.player_controller,
        PublishedPathRole::LocalPlayer,
        PublishedPathRole::PlayerController,
        PublishedTransitionKind::UObject,
        false,
    )?;

    validate_path_edge(
        "Runtime Enrichment ActorLevel",
        &value.actors.actor_level,
        PublishedPathRole::UWorld,
        PublishedPathRole::ActorLevel,
        PublishedTransitionKind::UObject,
        false,
    )?;
    if !matches!(
        value.actors.actor_container.transition,
        PublishedTransitionKind::UObject | PublishedTransitionKind::NativeContainer
    ) {
        anyhow::bail!("Runtime Enrichment ActorContainer has an invalid transition");
    }
    validate_path_edge(
        "Runtime Enrichment ActorContainer",
        &value.actors.actor_container,
        PublishedPathRole::ActorLevel,
        PublishedPathRole::ActorContainer,
        value.actors.actor_container.transition,
        false,
    )?;
    validate_path_edge(
        "Runtime Enrichment ActorArray",
        &value.actors.actor_array,
        PublishedPathRole::ActorContainer,
        PublishedPathRole::ActorArray,
        PublishedTransitionKind::Array,
        false,
    )?;
    validate_array_geometry(
        "Runtime Enrichment ActorArray",
        &value.actors.actor_array,
        &value.actors.geometry,
    )?;
    Ok(())
}

fn validate_path_edge(
    name: &str,
    edge: &PublishedPathEdge,
    source: PublishedPathRole,
    destination: PublishedPathRole,
    transition: PublishedTransitionKind,
    module_location: bool,
) -> anyhow::Result<()> {
    if edge.source != source || edge.destination != destination || edge.transition != transition {
        anyhow::bail!("{name} has an invalid source, destination, or transition");
    }
    let location_matches = matches!(
        (module_location, edge.location),
        (true, PublishedPathLocation::StorageRva(_))
            | (false, PublishedPathLocation::MemberOffset(_))
    );
    if !location_matches {
        anyhow::bail!("{name} has the wrong location kind");
    }
    Ok(())
}

fn validate_array_geometry(
    name: &str,
    edge: &PublishedPathEdge,
    geometry: &PublishedArrayGeometry,
) -> anyhow::Result<()> {
    let PublishedPathLocation::MemberOffset(field_offset) = edge.location else {
        anyhow::bail!("{name} array edge is not member-relative");
    };
    if geometry.field_offset != field_offset {
        anyhow::bail!("{name} array edge and geometry disagree on the field offset");
    }
    if geometry.data_pointer != edge.pointer {
        anyhow::bail!("{name} array edge and geometry disagree on data-pointer decoding");
    }
    let data = (geometry.data_member_offset.0, 8u32);
    let count = (geometry.count_member_offset.0, 4u32);
    let capacity = (geometry.capacity_member_offset.0, 4u32);
    let end = |(start, width): (u32, u32)| start.checked_add(width);
    let overlaps = |left: (u32, u32), right: (u32, u32)| {
        let Some(left_end) = end(left) else {
            return true;
        };
        let Some(right_end) = end(right) else {
            return true;
        };
        left.0 < right_end && right.0 < left_end
    };
    if [data, count, capacity]
        .into_iter()
        .filter_map(end)
        .max()
        .is_none_or(|value| value > 64)
        || overlaps(data, count)
        || overlaps(data, capacity)
        || overlaps(count, capacity)
    {
        anyhow::bail!("{name} has incomplete or overlapping array geometry");
    }
    Ok(())
}

fn validate_authority(name: &str, evidence: &AuthorityEvidence) -> anyhow::Result<()> {
    if evidence.records.is_empty() {
        anyhow::bail!("{name} has no typed authority records");
    }
    for record in &evidence.records {
        if record.status != DiscoveryStatus::Unique
            || record.accounting.accepted != 1
            || record.anchors.is_empty()
            || record.validations.is_empty()
        {
            anyhow::bail!("{name} contains incomplete or non-unique authority evidence");
        }
    }
    Ok(())
}

fn validate_published_contract<T>(
    name: &str,
    published: &Published<T>,
    representation: DetachedRepresentation,
    coordinate: Option<CoordinateKind>,
    authority: AuthorityKind,
) -> anyhow::Result<()> {
    if published.representation != representation
        || published.coordinate != coordinate
        || published.authority != authority
        || published
            .provenance
            .records
            .iter()
            .any(|record| record.authority != authority)
    {
        anyhow::bail!(
            "{name} has a representation, coordinate kind, or authority that contradicts its typed Core Offset Catalog role"
        );
    }
    Ok(())
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn load_provenance(path: &Path) -> anyhow::Result<OffsetsProvenance> {
    let bytes = std::fs::read(path)
        .with_context(|| format!("read offsets provenance {}", path.display()))?;
    let schema = serde_json::from_slice::<serde_json::Value>(&bytes)
        .with_context(|| format!("parse offsets provenance {}", path.display()))?
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        .context("offsets provenance lacks a decimal schema_version")?;
    if schema <= 5 {
        anyhow::bail!(
            "offsets-provenance schema {schema} cannot express explicit registry layouts, coordinate kinds, representation kinds, top-level authority, and runtime refresh identity; run a new semantic capture and schema-7 typed generation"
        );
    }
    if schema != u64::from(OFFSETS_PROVENANCE_SCHEMA_VERSION) {
        anyhow::bail!("unsupported offsets-provenance schema {schema}");
    }
    let document: OffsetsProvenance = serde_json::from_slice(&bytes)
        .with_context(|| format!("decode offsets provenance {}", path.display()))?;
    validate_provenance(&document)?;
    Ok(document)
}

pub fn render_provenance(catalog: &CoreCatalog) -> anyhow::Result<Vec<u8>> {
    validate_provenance(&catalog.provenance)?;
    serde_json::to_vec_pretty(&catalog.provenance).context("serialize schema-7 offsets provenance")
}

pub fn render_rust(catalog: &CoreCatalog) -> anyhow::Result<String> {
    validate_provenance(&catalog.provenance)?;
    let mut output = String::new();
    writeln!(
        output,
        "// Generated from current-invocation semantic authority. Do not edit."
    )?;
    writeln!(output, "#![allow(dead_code)]")?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub enum CoordinateKind {{ ModuleRva, StorageRva, MemberOffset }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub enum AuthorityKind {{ BootstrapSemantic, RuntimeSemantic }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub struct StorageRva {{ pub value: u32, pub authority: AuthorityKind }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub struct RegistryCardinality {{ pub value: u32, pub authority: AuthorityKind }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(output, "pub enum RegistryRole {{ GNames, GObjects }}")?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub enum NameRegistryLayout {{ ChunkedNameEntryArray, FNamePool }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub enum ObjectRegistryInstance {{ GUObjectArray }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(output, "pub enum ObjectRegistryLayout {{ FUObjectArray }}")?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub enum ObjectRegistryItemLayout {{ FUObjectItem }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub enum PointerDecoding {{ Raw, Xe {{ key: Option<u32>, secondary: bool }} }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub enum RootOperation {{ Decode(PointerDecoding), Dereference }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub struct GNamesRootRecipe {{ pub authority: AuthorityKind, pub registry_role: RegistryRole, pub registry_layout: NameRegistryLayout, pub storage_coordinate: CoordinateKind, pub storage_rva: u32, pub operations: &'static [RootOperation], pub inner_storage_rva: Option<u32>, pub inner_resume_operation: Option<usize>, pub chunks_member_offset: u32, pub element_count_member_offset: u32, pub chunk_count_member_offset: u32, pub count_width: u32, pub chunks_pointer: PointerDecoding, pub element_count: PointerDecoding, pub chunk_count: PointerDecoding, pub entry_pointer_decodings: &'static [PointerDecoding], pub entry_header: PointerDecoding }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub enum RelativeDirection {{ Before, Same, After }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub struct StorageRelation {{ pub direction: RelativeDirection, pub distance: u32 }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(output, "pub enum SlotIdentityWidth {{ U32, U64 }}")?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub struct GObjectsSlotIdentity {{ pub member_offset: u32, pub width: SlotIdentityWidth }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub struct GObjectsItemLayout {{ pub concrete_layout: ObjectRegistryItemLayout, pub member_coordinate: CoordinateKind, pub stride: u32, pub object_pointer_offset: u32, pub object_pointer: PointerDecoding, pub slot_identity: Option<GObjectsSlotIdentity> }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub struct GObjectsRegistryRecipe {{ pub authority: AuthorityKind, pub registry_role: RegistryRole, pub registry_instance: ObjectRegistryInstance, pub registry_layout: ObjectRegistryLayout, pub storage_coordinate: CoordinateKind, pub array_storage_rva: u32, pub count_storage_rva: u32, pub count_relation: StorageRelation, pub array_pointer: PointerDecoding, pub item_layout: GObjectsItemLayout }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub enum PathRole {{ Module, UWorld, GameInstance, LocalPlayersArray, LocalPlayer, PlayerController, ActorLevel, ActorContainer, ActorArray }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub enum PathLocation {{ ModuleRva(u32), StorageRva(u32), MemberOffset(u32) }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub enum TransitionKind {{ ModuleStorage, UObject, NativeContainer, Array }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub struct PathEdge {{ pub source: PathRole, pub destination: PathRole, pub location: PathLocation, pub pointer_decoding: PointerDecoding, pub transition: TransitionKind }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub struct ArrayGeometry {{ pub field_offset: u32, pub data_member_offset: u32, pub count_member_offset: u32, pub capacity_member_offset: u32, pub data_decoding: PointerDecoding, pub element_decoding: PointerDecoding }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub struct LocalPlayersPath {{ pub array: PathEdge, pub geometry: ArrayGeometry, pub element_index: u32, pub element_destination: PathRole }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub struct OwnershipBranch {{ pub game_instance: PathEdge, pub local_players: LocalPlayersPath, pub player_controller: PathEdge }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub struct ActorsBranch {{ pub actor_level: PathEdge, pub actor_container: PathEdge, pub actor_array: PathEdge, pub geometry: ArrayGeometry }}"
    )?;
    writeln!(output, "#[derive(Debug, Clone, Copy, PartialEq, Eq)]")?;
    writeln!(
        output,
        "pub struct RuntimeEnrichment {{ pub uworld: PathEdge, pub ownership: OwnershipBranch, pub actors: ActorsBranch }}"
    )?;
    writeln!(output)?;
    writeln!(
        output,
        "pub const XENUINE_DECRYPT: StorageRva = StorageRva {{ value: 0x{:X}, authority: AuthorityKind::{:?} }};",
        catalog.xenuine_decrypt, catalog.provenance.xenuine_decrypt.authority
    )?;
    writeln!(
        output,
        "pub const UWORLD: StorageRva = StorageRva {{ value: 0x{:X}, authority: AuthorityKind::{:?} }};",
        catalog.uworld, catalog.provenance.uworld.authority
    )?;
    write!(output, "const GNAMES_OPERATIONS: &[RootOperation] = &[")?;
    for operation in &catalog.gnames.operations {
        match operation {
            RootOperation::Decode { pointer } => {
                write!(output, "RootOperation::Decode({}),", rust_pointer(*pointer))?;
            }
            RootOperation::Dereference => write!(output, "RootOperation::Dereference,")?,
        }
    }
    writeln!(output, "];")?;
    write!(
        output,
        "const GNAMES_ENTRY_POINTER_DECODINGS: &[PointerDecoding] = &["
    )?;
    for decoding in &catalog.gnames.entry_pointer_decodings {
        write!(output, "{},", rust_pointer(*decoding))?;
    }
    writeln!(output, "];")?;
    writeln!(
        output,
        "pub const GNAMES: GNamesRootRecipe = GNamesRootRecipe {{ authority: AuthorityKind::{:?}, registry_role: RegistryRole::{:?}, registry_layout: NameRegistryLayout::{:?}, storage_coordinate: CoordinateKind::{:?}, storage_rva: 0x{:X}, operations: GNAMES_OPERATIONS, inner_storage_rva: {}, inner_resume_operation: {}, chunks_member_offset: 0x{:X}, element_count_member_offset: 0x{:X}, chunk_count_member_offset: 0x{:X}, count_width: 0x{:X}, chunks_pointer: {}, element_count: {}, chunk_count: {}, entry_pointer_decodings: GNAMES_ENTRY_POINTER_DECODINGS, entry_header: {} }};",
        catalog.provenance.gnames.authority,
        catalog.gnames.registry_role,
        catalog.gnames.registry_layout,
        catalog.gnames.storage_coordinate,
        catalog.gnames.storage_rva.0,
        catalog
            .gnames
            .inner_storage_rva
            .map_or_else(|| "None".into(), |value| format!("Some(0x{:X})", value.0)),
        catalog
            .gnames
            .inner_resume_operation
            .map_or_else(|| "None".into(), |value| format!("Some({value})")),
        catalog.gnames.chunks_member_offset.0,
        catalog.gnames.element_count_member_offset.0,
        catalog.gnames.chunk_count_member_offset.0,
        catalog.gnames.count_width.0,
        rust_pointer(catalog.gnames.chunks_pointer),
        rust_pointer(catalog.gnames.element_count),
        rust_pointer(catalog.gnames.chunk_count),
        rust_pointer(catalog.gnames.entry_header)
    )?;
    writeln!(
        output,
        "pub const CHUNK_SIZE: RegistryCardinality = RegistryCardinality {{ value: 0x{:X}, authority: AuthorityKind::{:?} }};",
        catalog.chunk_size, catalog.provenance.chunk_size.authority
    )?;
    writeln!(
        output,
        "pub const GOBJECTS: GObjectsRegistryRecipe = GObjectsRegistryRecipe {{ authority: AuthorityKind::{:?}, registry_role: RegistryRole::{:?}, registry_instance: ObjectRegistryInstance::{:?}, registry_layout: ObjectRegistryLayout::{:?}, storage_coordinate: CoordinateKind::{:?}, array_storage_rva: 0x{:X}, count_storage_rva: 0x{:X}, count_relation: StorageRelation {{ direction: RelativeDirection::{:?}, distance: 0x{:X} }}, array_pointer: {}, item_layout: GObjectsItemLayout {{ concrete_layout: ObjectRegistryItemLayout::{:?}, member_coordinate: CoordinateKind::{:?}, stride: 0x{:X}, object_pointer_offset: 0x{:X}, object_pointer: {}, slot_identity: {} }} }};",
        catalog.provenance.gobjects.authority,
        catalog.gobjects.registry_role,
        catalog.gobjects.registry_instance,
        catalog.gobjects.registry_layout,
        catalog.gobjects.storage_coordinate,
        catalog.gobjects.array_storage_rva.0,
        catalog.gobjects.count_storage_rva.0,
        catalog.gobjects.count_relation.direction,
        catalog.gobjects.count_relation.distance.0,
        rust_pointer(catalog.gobjects.array_pointer),
        catalog.gobjects.item_layout.concrete_layout,
        catalog.gobjects.item_layout.member_coordinate,
        catalog.gobjects.item_layout.stride.0,
        catalog.gobjects.item_layout.object_pointer_offset.0,
        rust_pointer(catalog.gobjects.item_layout.object_pointer),
        catalog.gobjects.item_layout.slot_identity.map_or_else(
            || "None".into(),
            |identity| format!(
                "Some(GObjectsSlotIdentity {{ member_offset: 0x{:X}, width: SlotIdentityWidth::{:?} }})",
                identity.member_offset.0, identity.width
            )
        )
    )?;
    match &catalog.runtime_enrichment {
        Some(enrichment) => writeln!(
            output,
            "pub const RUNTIME_ENRICHMENT: Option<RuntimeEnrichment> = Some({});",
            rust_runtime_enrichment(enrichment)
        )?,
        None => writeln!(
            output,
            "pub const RUNTIME_ENRICHMENT: Option<RuntimeEnrichment> = None;"
        )?,
    }
    validate_rust_symbol_bijection(&output, &catalog.provenance)?;
    Ok(output)
}

fn rust_pointer(pointer: PointerDecoding) -> String {
    match pointer {
        PointerDecoding::Raw => "PointerDecoding::Raw".into(),
        PointerDecoding::Xe { key, secondary } => format!(
            "PointerDecoding::Xe {{ key: {}, secondary: {secondary} }}",
            rust_option_hex(key)
        ),
    }
}

fn rust_option_hex(value: Option<HexU32>) -> String {
    value.map_or_else(|| "None".into(), |value| format!("Some(0x{:X})", value.0))
}

fn rust_edge(edge: &PublishedPathEdge) -> String {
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
        "PathEdge {{ source: PathRole::{:?}, destination: PathRole::{:?}, location: {location}, pointer_decoding: {}, transition: TransitionKind::{:?} }}",
        edge.source,
        edge.destination,
        rust_pointer(edge.pointer),
        edge.transition
    )
}

fn rust_array(array: &PublishedArrayGeometry) -> String {
    format!(
        "ArrayGeometry {{ field_offset: 0x{:X}, data_member_offset: 0x{:X}, count_member_offset: 0x{:X}, capacity_member_offset: 0x{:X}, data_decoding: {}, element_decoding: {} }}",
        array.field_offset.0,
        array.data_member_offset.0,
        array.count_member_offset.0,
        array.capacity_member_offset.0,
        rust_pointer(array.data_pointer),
        rust_pointer(array.element_pointer),
    )
}

fn rust_runtime_enrichment(value: &RuntimeEnrichment) -> String {
    format!(
        "RuntimeEnrichment {{ uworld: {}, ownership: OwnershipBranch {{ game_instance: {}, local_players: LocalPlayersPath {{ array: {}, geometry: {}, element_index: 0x{:X}, element_destination: PathRole::LocalPlayer }}, player_controller: {} }}, actors: ActorsBranch {{ actor_level: {}, actor_container: {}, actor_array: {}, geometry: {} }} }}",
        rust_edge(&value.uworld),
        rust_edge(&value.ownership.game_instance),
        rust_edge(&value.ownership.local_players.array),
        rust_array(&value.ownership.local_players.geometry),
        value.ownership.local_players.element_index.0,
        rust_edge(&value.ownership.player_controller),
        rust_edge(&value.actors.actor_level),
        rust_edge(&value.actors.actor_container),
        rust_edge(&value.actors.actor_array),
        rust_array(&value.actors.geometry),
    )
}

fn validate_rust_symbol_bijection(
    rust: &str,
    provenance: &OffsetsProvenance,
) -> anyhow::Result<()> {
    let expected = [
        "XENUINE_DECRYPT",
        "UWORLD",
        "GNAMES",
        "CHUNK_SIZE",
        "GOBJECTS",
        "RUNTIME_ENRICHMENT",
    ];
    for name in expected {
        let declaration = format!("pub const {name}:");
        if rust
            .lines()
            .filter(|line| line.starts_with(&declaration))
            .count()
            != 1
        {
            anyhow::bail!("generated Rust/provenance bijection is missing or duplicates {name}");
        }
    }
    let json = serde_json::to_value(provenance)?;
    let object = json
        .as_object()
        .context("serialized provenance root is not an object")?;
    for name in expected {
        if !object.contains_key(name) {
            anyhow::bail!("generated provenance does not contain top-level symbol {name}");
        }
    }
    Ok(())
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn discovery_report(snapshot: &SdkSnapshot, debug: bool) -> DiscoveryReport {
    discovery_report_with_candidates(snapshot, debug, &[])
}

pub fn discovery_report_with_candidates(
    snapshot: &SdkSnapshot,
    debug: bool,
    debug_candidates: &[DiscoveryDebugCandidate],
) -> DiscoveryReport {
    let core_complete = resolve_catalog(snapshot).is_ok();
    let runtime_enrichment_complete = resolve_runtime_enrichment(snapshot)
        .ok()
        .flatten()
        .is_some();
    let mut detectors = snapshot
        .bootstrap_discoveries
        .iter()
        .map(|record| bootstrap_detector_report(record, snapshot, debug, debug_candidates))
        .chain(
            snapshot
                .runtime_discoveries
                .iter()
                .map(|record| runtime_detector_report(record, snapshot, debug, debug_candidates)),
        )
        .collect::<Vec<_>>();
    detectors.sort_by(|left, right| left.discovery.cmp(&right.discovery));
    DiscoveryReport {
        schema_version: DISCOVERY_REPORT_SCHEMA_VERSION,
        build: published_build(snapshot),
        capture_id: snapshot.provenance.capture_id.as_str().to_owned(),
        runtime_refresh_id: snapshot.runtime_refresh_id.clone(),
        core_complete,
        runtime_enrichment_complete,
        detectors,
    }
}

fn bootstrap_detector_report(
    record: &BootstrapDiscoveryRecord,
    snapshot: &SdkSnapshot,
    debug: bool,
    debug_candidates: &[DiscoveryDebugCandidate],
) -> DetectorReport {
    macro_rules! report {
        ($record:expr) => {
            detector_report(
                format!("bootstrap::{:?}", record.id()),
                DiscoveryReference::Bootstrap(record.id()),
                &$record.outcome,
                $record.accounting,
                &$record.anchors,
                &$record.validations,
                &$record.dependencies,
                snapshot,
                debug,
                debug_candidates,
            )
        };
    }
    match record {
        BootstrapDiscoveryRecord::Decrypt(value) => report!(value),
        BootstrapDiscoveryRecord::GNames(value) => report!(value),
        BootstrapDiscoveryRecord::GObjects(value) => report!(value),
        BootstrapDiscoveryRecord::UObjectLayout(value) => report!(value),
        BootstrapDiscoveryRecord::ReflectionLayout(value) => report!(value),
    }
}

fn runtime_detector_report(
    record: &RuntimeDiscoveryRecord,
    snapshot: &SdkSnapshot,
    debug: bool,
    debug_candidates: &[DiscoveryDebugCandidate],
) -> DetectorReport {
    detector_report(
        format!("runtime::{:?}", record.id),
        DiscoveryReference::Runtime(record.id),
        &record.outcome,
        record.accounting,
        &record.anchors,
        &record.validations,
        &record.dependencies,
        snapshot,
        debug,
        debug_candidates,
    )
}

#[allow(clippy::too_many_arguments)]
fn detector_report<T>(
    discovery: String,
    reference: DiscoveryReference,
    outcome: &DiscoveryOutcome<T>,
    accounting: CandidateAccounting,
    anchors: &[SemanticAnchor],
    validations: &[ValidationEvidence],
    dependencies: &[DiscoveryDependency],
    snapshot: &SdkSnapshot,
    debug: bool,
    debug_candidates: &[DiscoveryDebugCandidate],
) -> DetectorReport {
    let diagnostic = outcome_diagnostic(outcome);
    let matching_candidates = debug_candidates
        .iter()
        .filter(|candidate| candidate.discovery == reference)
        .collect::<Vec<_>>();
    let mut dependency_reports = dependencies
        .iter()
        .map(|dependency| DependencyReport {
            discovery: discovery_name(&dependency.discovery),
            status: dependency_status(snapshot, &dependency.discovery),
        })
        .collect::<Vec<_>>();
    dependency_reports.sort_by(|left, right| {
        left.discovery
            .cmp(&right.discovery)
            .then_with(|| left.status.cmp(right.status))
    });
    dependency_reports.dedup();
    let mut blocked_by = if outcome.status() == DiscoveryStatus::Unsupported {
        dependency_reports
            .iter()
            .filter(|dependency| dependency.status != "unique")
            .map(|dependency| dependency.discovery.clone())
            .collect()
    } else {
        Vec::new()
    };
    if outcome.status() == DiscoveryStatus::Unsupported && blocked_by.is_empty() {
        blocked_by.push("detector prerequisite (see rejection_summary)".into());
    }
    blocked_by.sort();
    blocked_by.dedup();
    let debug_candidates = debug.then(|| {
        let mut reports = matching_candidates
            .iter()
            .copied()
            .map(debug_candidate_report)
            .collect::<Vec<_>>();
        reports.sort_by_key(debug_candidate_sort_key);
        for (index, report) in reports.iter_mut().enumerate() {
            report.candidate_index = index.try_into().unwrap_or(u32::MAX);
        }
        reports
    });
    DetectorReport {
        discovery,
        status: outcome.status(),
        accounting,
        dependencies: dependency_reports,
        blocked_by,
        predicates: if debug {
            canonical_validations(validations)
        } else {
            canonical_validations(
                &validations
                    .iter()
                    .map(redacted_validation)
                    .collect::<Vec<_>>(),
            )
        },
        accepted_evidence: if outcome.status() == DiscoveryStatus::Unique {
            if debug {
                canonical_anchors(anchors)
            } else {
                canonical_anchors(&anchors.iter().map(redacted_anchor).collect::<Vec<_>>())
            }
        } else {
            Vec::new()
        },
        rejection_summary: aggregate_rejection_summary(diagnostic, &matching_candidates),
        debug_candidate_detail: debug
            .then(|| debug_candidate_detail(diagnostic, anchors, validations)),
        debug_candidates,
    }
}

fn debug_candidate_sort_key(candidate: &DebugCandidateReport) -> String {
    let mut candidate = candidate.clone();
    candidate.candidate_index = 0;
    serde_json::to_string(&candidate).unwrap_or_default()
}

fn aggregate_rejection_summary(
    diagnostic: Option<&str>,
    candidates: &[&DiscoveryDebugCandidate],
) -> Option<String> {
    let mut sections = diagnostic
        .map(redact_hex_values)
        .into_iter()
        .collect::<Vec<_>>();
    let mut reasons = std::collections::BTreeMap::<String, u32>::new();
    for reason in candidates
        .iter()
        .filter(|candidate| !candidate.accepted)
        .flat_map(|candidate| candidate.rejection_predicates.iter())
    {
        let redacted = redact_hex_values(reason);
        reasons
            .entry(redacted)
            .and_modify(|count| *count = count.saturating_add(1))
            .or_insert(1);
    }
    if !reasons.is_empty() {
        sections.push(
            reasons
                .into_iter()
                .map(|(reason, count)| format!("{count} candidate(s): {reason}"))
                .collect::<Vec<_>>()
                .join("; "),
        );
    }
    (!sections.is_empty()).then(|| sections.join(" | "))
}

fn debug_candidate_report(candidate: &DiscoveryDebugCandidate) -> DebugCandidateReport {
    DebugCandidateReport {
        candidate_index: candidate.candidate_index,
        storage_rva: candidate.storage_rva.map(HexU32),
        steps: candidate
            .steps
            .iter()
            .map(|step| DebugPointerStepReport {
                label: step.label.clone(),
                member_offset: step.member_offset.map(HexU32),
                raw_values: step.raw_values.iter().copied().map(HexU64).collect(),
                raw_decoded_values: step
                    .raw_decoded_values
                    .iter()
                    .copied()
                    .map(HexU64)
                    .collect(),
                xe_decoded_values: step.xe_decoded_values.iter().copied().map(HexU64).collect(),
                selected_recipe: step.selected_recipe.map(pointer),
                selected_values: step.selected_values.iter().copied().map(HexU64).collect(),
            })
            .collect(),
        accepted: candidate.accepted,
        rejection_predicates: candidate.rejection_predicates.clone(),
    }
}

fn debug_candidate_detail(
    diagnostic: Option<&str>,
    anchors: &[SemanticAnchor],
    validations: &[ValidationEvidence],
) -> String {
    let mut details = Vec::new();
    if let Some(diagnostic) = diagnostic {
        details.push(diagnostic.to_owned());
    }
    let mut evidence = Vec::new();
    evidence.extend(
        validations
            .iter()
            .map(|validation| validation.detail.clone()),
    );
    evidence.extend(anchors.iter().filter_map(|anchor| match anchor {
        SemanticAnchor::RuntimeOwnershipChain { description }
        | SemanticAnchor::RuntimeValueInvariant { description } => Some(description.clone()),
        _ => None,
    }));
    evidence.sort();
    evidence.dedup();
    details.extend(evidence);
    if details.is_empty() {
        "no raw or decoded candidate detail was retained by this detector".into()
    } else {
        details.join(" | ")
    }
}

pub(crate) fn redacted_validation(value: &ValidationEvidence) -> ValidationEvidence {
    let mut redacted = value.clone();
    redacted.detail = redact_hex_values(&redacted.detail);
    redacted
}

pub(crate) fn redacted_anchor(value: &SemanticAnchor) -> SemanticAnchor {
    match value {
        SemanticAnchor::RuntimeOwnershipChain { description } => {
            SemanticAnchor::RuntimeOwnershipChain {
                description: redact_hex_values(description),
            }
        }
        SemanticAnchor::RuntimeValueInvariant { description } => {
            SemanticAnchor::RuntimeValueInvariant {
                description: redact_hex_values(description),
            }
        }
        _ => value.clone(),
    }
}

fn outcome_diagnostic<T>(outcome: &DiscoveryOutcome<T>) -> Option<&str> {
    match outcome {
        DiscoveryOutcome::Unique { .. } => None,
        DiscoveryOutcome::Missing { diagnostic }
        | DiscoveryOutcome::Ambiguous { diagnostic }
        | DiscoveryOutcome::Unsupported { diagnostic }
        | DiscoveryOutcome::ReadFailed { diagnostic } => Some(diagnostic),
    }
}

fn dependency_status(snapshot: &SdkSnapshot, reference: &DiscoveryReference) -> &'static str {
    match reference {
        DiscoveryReference::Bootstrap(id) => snapshot
            .bootstrap_discoveries
            .iter()
            .find(|record| record.id() == *id)
            .map_or("missing", |record| {
                if record.is_unique() {
                    "unique"
                } else {
                    "unresolved"
                }
            }),
        DiscoveryReference::Runtime(id) => snapshot
            .runtime_discoveries
            .iter()
            .find(|record| record.id == *id)
            .map_or("missing", |record| {
                if record.outcome.status() == DiscoveryStatus::Unique {
                    "unique"
                } else {
                    "unresolved"
                }
            }),
        DiscoveryReference::ExactDeclaration(selector) => {
            if snapshot.exact_matches(selector).len() == 1 {
                "unique"
            } else {
                "unresolved"
            }
        }
    }
}

pub(crate) fn redact_hex_values(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut output = String::with_capacity(input.len());
    let mut cursor = 0usize;
    while cursor < bytes.len() {
        if cursor + 2 <= bytes.len()
            && bytes[cursor] == b'0'
            && bytes[cursor + 1] == b'x'
            && cursor + 2 < bytes.len()
            && bytes[cursor + 2].is_ascii_hexdigit()
        {
            output.push_str("<hex>");
            cursor += 2;
            while cursor < bytes.len() && bytes[cursor].is_ascii_hexdigit() {
                cursor += 1;
            }
        } else {
            output.push(bytes[cursor] as char);
            cursor += 1;
        }
    }
    output
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn generate_artifacts(
    snapshot: &SdkSnapshot,
    output_directory: &Path,
    debug: bool,
) -> anyhow::Result<(PathBuf, PathBuf, PathBuf)> {
    generate_artifacts_with_candidates(snapshot, output_directory, debug, &[])
}

pub fn generate_artifacts_with_candidates(
    snapshot: &SdkSnapshot,
    output_directory: &Path,
    debug: bool,
    debug_candidates: &[DiscoveryDebugCandidate],
) -> anyhow::Result<(PathBuf, PathBuf, PathBuf)> {
    let report_path = output_directory.join("offsets-discovery-report.json");
    let report = serde_json::to_vec_pretty(&discovery_report_with_candidates(
        snapshot,
        debug,
        debug_candidates,
    ))?;
    crate::sdk_snapshot::atomic_write(&report_path, &report)
        .with_context(|| format!("write Discovery Report {}", report_path.display()))?;

    let catalog = resolve_catalog(snapshot)?;
    let rust = render_rust(&catalog)?;
    let provenance = render_provenance(&catalog)?;
    let rust_path = output_directory.join("offsets.rs");
    let provenance_path = output_directory.join("offsets-provenance.json");
    write_authoritative_pair(&rust_path, rust.as_bytes(), &provenance_path, &provenance)?;
    Ok((rust_path, provenance_path, report_path))
}

fn write_authoritative_pair(
    rust_path: &Path,
    rust: &[u8],
    provenance_path: &Path,
    provenance: &[u8],
) -> anyhow::Result<()> {
    let old_rust = std::fs::read(rust_path).ok();
    crate::sdk_snapshot::atomic_write(rust_path, rust).with_context(|| {
        format!(
            "atomically replace authoritative Rust {}",
            rust_path.display()
        )
    })?;
    if let Err(error) = crate::sdk_snapshot::atomic_write(provenance_path, provenance) {
        let rollback = match old_rust {
            Some(bytes) => crate::sdk_snapshot::atomic_write(rust_path, &bytes),
            None => std::fs::remove_file(rust_path).map_err(anyhow::Error::from),
        };
        if let Err(rollback_error) = rollback {
            return Err(error).context(format!(
                "write provenance {} and roll back Rust {} ({rollback_error})",
                provenance_path.display(),
                rust_path.display()
            ));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk_snapshot::{DiscoveryOutcome, ValidationEvidence, ValidationPredicate};
    use std::collections::BTreeMap;

    fn validation(predicate: ValidationPredicate) -> ValidationEvidence {
        ValidationEvidence {
            predicate,
            sample_count: 1,
            passed_count: 1,
            detail: "current-capture fixture passed".into(),
        }
    }

    fn fixture() -> SdkSnapshot {
        let provenance = crate::sdk_snapshot::test_provenance("v-test", 0x12AB, 0x2000_0000);
        let (bootstrap_discoveries, mut runtime_discoveries) =
            crate::sdk_snapshot::test_required_discoveries(
                &provenance,
                0x1000,
                0x2000,
                0x3000,
                0x4000,
            );
        for record in &mut runtime_discoveries {
            if matches!(
                record.id,
                RuntimeOffsetId::LocalPlayers | RuntimeOffsetId::ActorsArray
            ) {
                record
                    .validations
                    .push(validation(ValidationPredicate::BoundedCount));
                record
                    .validations
                    .push(validation(ValidationPredicate::ExactClassMembership));
            }
        }
        let mut snapshot = SdkSnapshot {
            schema_version: crate::sdk_snapshot::SDK_INDEX_SCHEMA_VERSION,
            authority_model: crate::sdk_snapshot::SdkAuthorityModel::CurrentInvocationSemantic,
            provenance,
            runtime_refresh_id: Some(
                crate::sdk_snapshot::RuntimeRefreshId::new("runtime-refresh-publication-v1")
                    .unwrap(),
            ),
            declaration_relationships: Vec::new(),
            enum_references: Vec::new(),
            registry_walks: SdkSnapshot::default().registry_walks,
            packages: BTreeMap::new(),
            bootstrap_discoveries,
            runtime_discoveries,
            runtime_request: crate::runtime_selection::RuntimeDiscoveryRequest::empty(),
            runtime_target_outcomes: Vec::new(),
        };
        snapshot.bind_runtime_refresh_epoch(
            crate::sdk_snapshot::RuntimeRefreshId::new("runtime-refresh-publication-v1").unwrap(),
        );
        snapshot
    }

    fn unique_temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "dumper_runtime_publication_{name}_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock after epoch")
                .as_nanos()
        ))
    }

    #[test]
    fn complete_fixture_publishes_fixed_schema_seven_catalog_and_compilable_rust() {
        let snapshot = fixture();
        let catalog = resolve_catalog(&snapshot).unwrap();
        let enrichment = catalog
            .runtime_enrichment
            .as_ref()
            .expect("complete Runtime Enrichment");
        assert_eq!(enrichment.ownership.local_players.element_index, HexU32(0));
        assert_eq!(
            enrichment.actors.actor_level.destination,
            PublishedPathRole::ActorLevel
        );

        let json = render_provenance(&catalog).unwrap();
        let round_trip: OffsetsProvenance = serde_json::from_slice(&json).unwrap();
        assert_eq!(round_trip, catalog.provenance);
        let document: serde_json::Value = serde_json::from_slice(&json).unwrap();
        assert_eq!(document["schema_version"], 7);
        assert!(document["schema_version"].is_number());
        for symbol in [
            "XENUINE_DECRYPT",
            "UWORLD",
            "GNAMES",
            "CHUNK_SIZE",
            "GOBJECTS",
            "RUNTIME_ENRICHMENT",
        ] {
            assert!(document.get(symbol).is_some(), "missing symbol {symbol}");
        }
        let mut missing_enrichment = document.clone();
        missing_enrichment
            .as_object_mut()
            .unwrap()
            .remove("RUNTIME_ENRICHMENT");
        assert!(serde_json::from_value::<OffsetsProvenance>(missing_enrichment).is_err());
        assert_eq!(document["UWORLD"]["value"], "0x4000");
        assert_eq!(
            document["XENUINE_DECRYPT"]["provenance"]["xe_callable_family"]["routine_storage_aliases"]
                [0],
            "0x1000"
        );

        let rust = render_rust(&catalog).unwrap();
        for removed in ["GNAMES_PTR_READ", "GNAMES_CHUNK_SIZE", "ACTORS_ARRAY_COUNT"] {
            assert!(!rust.contains(&format!("pub const {removed}:")));
        }
        let root = unique_temp("compile");
        std::fs::create_dir_all(&root).unwrap();
        let source = root.join("consumer.rs");
        let executable = root.join("consumer.exe");
        std::fs::write(
            &source,
            format!(
                "{rust}\nfn main() {{ assert_eq!(UWORLD.value, 0x4000); assert_eq!(UWORLD.authority, AuthorityKind::RuntimeSemantic); assert!(RUNTIME_ENRICHMENT.is_some()); let _ = GNAMES.operations; let _ = GOBJECTS.count_storage_rva; }}\n"
            ),
        )
        .unwrap();
        let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
        let compilation = std::process::Command::new(rustc)
            .arg(&source)
            .arg("-o")
            .arg(&executable)
            .output()
            .expect("run rustc");
        assert!(
            compilation.status.success(),
            "generated consumer did not compile: {}",
            String::from_utf8_lossy(&compilation.stderr)
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn enrichment_is_atomic_and_explicitly_null_without_blocking_core() {
        let mut snapshot = fixture();
        let local_players = snapshot
            .runtime_discoveries
            .iter_mut()
            .find(|record| record.id == RuntimeOffsetId::LocalPlayers)
            .unwrap();
        local_players.outcome = DiscoveryOutcome::Missing {
            diagnostic: "no element-zero LocalPlayer survived".into(),
        };
        local_players.accounting.viable = 0;
        local_players.accounting.accepted = 0;
        local_players.path = None;

        let catalog = resolve_catalog(&snapshot).unwrap();
        assert_eq!(catalog.runtime_enrichment, None);
        let json: serde_json::Value =
            serde_json::from_slice(&render_provenance(&catalog).unwrap()).unwrap();
        assert!(json["RUNTIME_ENRICHMENT"].is_null());
        assert!(
            render_rust(&catalog)
                .unwrap()
                .contains("RUNTIME_ENRICHMENT: Option<RuntimeEnrichment> = None")
        );
    }

    #[test]
    fn canonical_hex_parser_rejects_legacy_and_noncanonical_memory_values() {
        assert_eq!(
            serde_json::from_str::<HexU32>("\"0xABCD\"").unwrap(),
            HexU32(0xABCD)
        );
        for rejected in [
            "\"ABCD\"",
            "\"0XABCD\"",
            "\"0xabcd\"",
            "\"0x0A\"",
            "\"0x\"",
            "\"0x100000000\"",
            "42",
        ] {
            assert!(
                serde_json::from_str::<HexU32>(rejected).is_err(),
                "accepted {rejected}"
            );
        }
    }

    #[test]
    fn legacy_schema_four_provenance_is_rejected_without_upgrade() {
        let root = unique_temp("schema4");
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("offsets-provenance.json");
        std::fs::write(&path, br#"{"schema_version":4,"constants":[]}"#).unwrap();
        let error = load_provenance(&path).expect_err("schema 4 must fail closed");
        assert!(format!("{error:#}").contains("schema-7"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn schema_seven_loader_rejects_malformed_storage_alias_recipe_and_enrichment_shapes() {
        let catalog = resolve_catalog(&fixture()).unwrap();

        let mut malformed = catalog.provenance.clone();
        malformed.uworld.coordinate = Some(CoordinateKind::MemberOffset);
        assert!(validate_provenance(&malformed).is_err());

        let mut malformed = catalog.provenance.clone();
        malformed.gnames.representation = DetachedRepresentation::StorageRva;
        assert!(validate_provenance(&malformed).is_err());

        let mut malformed = catalog.provenance.clone();
        malformed.gobjects.representation = DetachedRepresentation::StorageRva;
        assert!(validate_provenance(&malformed).is_err());

        let mut malformed = catalog.provenance.clone();
        malformed.gnames.value.registry_layout = NameRegistryLayout::FNamePool;
        let error = validate_provenance(&malformed).unwrap_err().to_string();
        assert!(
            error.contains("unsupported Name Registry Layout FNamePool"),
            "{error}"
        );

        let document = serde_json::to_value(&catalog.provenance).unwrap();
        for symbol in ["GNAMES", "GOBJECTS"] {
            let mut scalar_recipe = document.clone();
            scalar_recipe[symbol]["value"] = serde_json::json!("0x2000");
            assert!(serde_json::from_value::<OffsetsProvenance>(scalar_recipe).is_err());
        }

        let mut missing_pointer_decoding = document.clone();
        missing_pointer_decoding["GNAMES"]["value"]
            .as_object_mut()
            .unwrap()
            .remove("chunks_pointer");
        assert!(serde_json::from_value::<OffsetsProvenance>(missing_pointer_decoding).is_err());

        let mut injected_live_address = document;
        injected_live_address["UWORLD"]
            .as_object_mut()
            .unwrap()
            .insert("live_address".into(), serde_json::json!("0x7FF600004000"));
        assert!(serde_json::from_value::<OffsetsProvenance>(injected_live_address).is_err());

        let mut malformed = catalog.provenance.clone();
        malformed.xenuine_decrypt.value = malformed.build.image_size;
        assert!(validate_provenance(&malformed).is_err());

        let mut malformed = catalog.provenance.clone();
        malformed
            .xenuine_decrypt
            .provenance
            .xe_callable_family
            .as_mut()
            .unwrap()
            .routine_storage_aliases = vec![HexU32(0x1000), HexU32(0x1000)];
        assert!(validate_provenance(&malformed).is_err());

        let mut malformed = catalog.provenance.clone();
        malformed
            .gnames
            .value
            .operations
            .insert(0, RootOperation::Dereference);
        assert!(validate_provenance(&malformed).is_err());

        let mut malformed = catalog.provenance.clone();
        malformed.gnames.value.operations[0] = RootOperation::Decode {
            pointer: PointerDecoding::Raw,
        };
        assert!(validate_provenance(&malformed).is_err());

        let mut malformed = catalog.provenance.clone();
        malformed.gobjects.value.count_storage_rva.0 += 1;
        assert!(validate_provenance(&malformed).is_err());

        let mut malformed = catalog.provenance.clone();
        malformed.gobjects.value.array_pointer = PointerDecoding::Raw;
        assert!(validate_provenance(&malformed).is_err());

        let mut malformed = catalog.provenance.clone();
        malformed
            .runtime_enrichment
            .as_mut()
            .unwrap()
            .value
            .ownership
            .local_players
            .element_index = HexU32(1);
        assert!(validate_provenance(&malformed).is_err());

        let mut malformed = catalog.provenance.clone();
        let local_players = &mut malformed
            .runtime_enrichment
            .as_mut()
            .unwrap()
            .value
            .ownership
            .local_players;
        local_players.geometry.count_member_offset = local_players.geometry.data_member_offset;
        assert!(validate_provenance(&malformed).is_err());

        let mut malformed = catalog.provenance.clone();
        malformed
            .runtime_enrichment
            .as_mut()
            .unwrap()
            .value
            .actors
            .actor_container
            .source = PublishedPathRole::UWorld;
        assert!(validate_provenance(&malformed).is_err());

        let mut reflected_container = catalog.provenance.clone();
        reflected_container
            .runtime_enrichment
            .as_mut()
            .unwrap()
            .value
            .actors
            .actor_container
            .transition = PublishedTransitionKind::UObject;
        validate_provenance(&reflected_container)
            .expect("a declaration-backed UObject actor container remains admissible");

        let mut malformed = catalog.provenance.clone();
        malformed
            .runtime_enrichment
            .as_mut()
            .unwrap()
            .value
            .uworld
            .location = PublishedPathLocation::ModuleRva(HexU32(0x4008));
        assert!(validate_provenance(&malformed).is_err());

        let mut malformed = catalog.provenance.clone();
        let actors = &mut malformed.runtime_enrichment.as_mut().unwrap().value.actors;
        actors.geometry.data_pointer = match actors.actor_array.pointer {
            PointerDecoding::Raw => PointerDecoding::Xe {
                key: None,
                secondary: false,
            },
            PointerDecoding::Xe { .. } => PointerDecoding::Raw,
        };
        assert!(validate_provenance(&malformed).is_err());
    }

    #[test]
    fn schema_seven_uses_exact_top_level_symbols_and_canonical_hex_for_memory_values() {
        fn assert_canonical_hex(value: &serde_json::Value) {
            match value {
                serde_json::Value::Array(values) => {
                    for value in values {
                        assert_canonical_hex(value);
                    }
                }
                serde_json::Value::Object(values) => {
                    for value in values.values() {
                        assert_canonical_hex(value);
                    }
                }
                serde_json::Value::String(value) if value.starts_with("0x") => {
                    let parsed: HexU32 =
                        serde_json::from_value(serde_json::Value::String(value.clone())).unwrap();
                    assert_eq!(value, &format!("0x{:X}", parsed.0));
                }
                _ => {}
            }
        }

        let document = serde_json::to_value(resolve_catalog(&fixture()).unwrap().provenance)
            .expect("serialize schema-seven provenance");
        let keys = document
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(
            keys,
            std::collections::BTreeSet::from([
                "CHUNK_SIZE",
                "GNAMES",
                "GOBJECTS",
                "RUNTIME_ENRICHMENT",
                "UWORLD",
                "XENUINE_DECRYPT",
                "build",
                "capture_id",
                "runtime_refresh_id",
                "schema_version",
            ])
        );
        assert!(document["schema_version"].is_number());
        assert!(document["GNAMES"]["value"]["count_width"].is_string());
        assert!(
            document["GNAMES"]["provenance"]["records"][0]["accounting"]["examined"].is_number()
        );
        assert_canonical_hex(&document);
    }

    #[test]
    fn publication_is_invariant_to_evidence_and_debug_candidate_order() {
        let snapshot = fixture();
        let candidates = vec![
            DiscoveryDebugCandidate {
                discovery: DiscoveryReference::Runtime(RuntimeOffsetId::GWorld),
                candidate_index: 9,
                storage_rva: Some(0x5000),
                steps: vec![crate::sdk_snapshot::DiscoveryDebugPointerStep {
                    label: "second".into(),
                    member_offset: None,
                    raw_values: vec![0x2222],
                    raw_decoded_values: vec![0x2222],
                    xe_decoded_values: vec![0xBBBB],
                    selected_recipe: Some(RuntimePointerRecipe::CurrentInvocationXe),
                    selected_values: vec![0xBBBB],
                }],
                accepted: false,
                rejection_predicates: vec!["exact World identity did not close".into()],
            },
            DiscoveryDebugCandidate {
                discovery: DiscoveryReference::Runtime(RuntimeOffsetId::GWorld),
                candidate_index: 3,
                storage_rva: Some(0x4000),
                steps: vec![crate::sdk_snapshot::DiscoveryDebugPointerStep {
                    label: "first".into(),
                    member_offset: None,
                    raw_values: vec![0x1111],
                    raw_decoded_values: vec![0x1111],
                    xe_decoded_values: vec![0xAAAA],
                    selected_recipe: Some(RuntimePointerRecipe::CurrentInvocationXe),
                    selected_values: vec![0xAAAA],
                }],
                accepted: true,
                rejection_predicates: Vec::new(),
            },
        ];
        let catalog = resolve_catalog(&snapshot).unwrap();
        let baseline_rust = render_rust(&catalog).unwrap();
        let baseline_provenance = render_provenance(&catalog).unwrap();
        let baseline_report = serde_json::to_vec(&discovery_report_with_candidates(
            &snapshot,
            true,
            &candidates,
        ))
        .unwrap();

        let mut permuted = snapshot.clone();
        macro_rules! reverse_evidence {
            ($record:expr) => {{
                $record.anchors.reverse();
                $record.validations.reverse();
                $record.dependencies.reverse();
            }};
        }
        for record in &mut permuted.bootstrap_discoveries {
            match record {
                BootstrapDiscoveryRecord::Decrypt(record) => reverse_evidence!(record),
                BootstrapDiscoveryRecord::GNames(record) => reverse_evidence!(record),
                BootstrapDiscoveryRecord::GObjects(record) => reverse_evidence!(record),
                BootstrapDiscoveryRecord::UObjectLayout(record) => reverse_evidence!(record),
                BootstrapDiscoveryRecord::ReflectionLayout(record) => reverse_evidence!(record),
            }
        }
        for record in &mut permuted.runtime_discoveries {
            reverse_evidence!(record);
        }
        let mut permuted_candidates = candidates.clone();
        permuted_candidates.reverse();
        let catalog = resolve_catalog(&permuted).unwrap();
        assert_eq!(render_rust(&catalog).unwrap(), baseline_rust);
        assert_eq!(render_provenance(&catalog).unwrap(), baseline_provenance);
        assert_eq!(
            serde_json::to_vec(&discovery_report_with_candidates(
                &permuted,
                true,
                &permuted_candidates,
            ))
            .unwrap(),
            baseline_report
        );
    }

    #[test]
    fn report_redacts_live_hex_by_default_and_exposes_it_only_in_debug_detail() {
        let mut snapshot = fixture();
        let record = snapshot
            .runtime_discoveries
            .iter_mut()
            .find(|record| record.id == RuntimeOffsetId::LocalPlayers)
            .unwrap();
        record.outcome = DiscoveryOutcome::Unsupported {
            diagnostic: "blocked after raw 0x1234 and Xe-decoded 0x5678".into(),
        };
        record.accounting.viable = 0;
        record.accounting.accepted = 0;
        record.path = None;
        record.validations[0].detail =
            "candidate storage 0x1111 decoded through Xe to live 0x2222".into();
        record.dependencies.push(DiscoveryDependency {
            discovery: DiscoveryReference::ExactDeclaration(crate::sdk_snapshot::SdkSelector {
                package: "Engine".into(),
                owner_kind: crate::sdk_snapshot::AggregateKind::Class,
                owner: "GameInstance".into(),
                property: "LocalPlayers".into(),
            }),
            build: snapshot.provenance.build.clone(),
            capture_id: snapshot.provenance.capture_id.clone(),
        });

        let normal = discovery_report(&snapshot, false);
        let normal_record = normal
            .detectors
            .iter()
            .find(|report| report.discovery == "runtime::LocalPlayers")
            .unwrap();
        assert_eq!(
            normal_record.rejection_summary.as_deref(),
            Some("blocked after raw <hex> and Xe-decoded <hex>")
        );
        assert_eq!(normal_record.debug_candidate_detail, None);
        assert_eq!(normal_record.blocked_by.len(), 1);
        let normal_json = serde_json::to_string(&normal).unwrap();
        assert!(!normal_json.contains("0x1111"));
        assert!(!normal_json.contains("0x2222"));
        assert!(!normal_json.contains("0x1234"));
        assert!(!normal_json.contains("0x5678"));

        let debug = discovery_report(&snapshot, true);
        let debug_record = debug
            .detectors
            .iter()
            .find(|report| report.discovery == "runtime::LocalPlayers")
            .unwrap();
        assert!(
            debug_record
                .debug_candidate_detail
                .as_deref()
                .unwrap()
                .contains("0x1234")
        );
        assert!(
            debug_record
                .debug_candidate_detail
                .as_deref()
                .unwrap()
                .contains("0x2222")
        );
    }

    #[test]
    fn core_failure_still_writes_the_discovery_report_and_no_authoritative_pair() {
        let mut snapshot = fixture();
        let gworld = snapshot
            .runtime_discoveries
            .iter_mut()
            .find(|record| record.id == RuntimeOffsetId::GWorld)
            .unwrap();
        gworld.outcome = DiscoveryOutcome::Ambiguous {
            diagnostic: "two worlds".into(),
        };
        gworld.accounting.viable = 2;
        gworld.accounting.accepted = 0;
        gworld.path = None;
        let root = unique_temp("core_failure");
        std::fs::create_dir_all(&root).unwrap();
        assert!(generate_artifacts(&snapshot, &root, false).is_err());
        assert!(root.join("offsets-discovery-report.json").is_file());
        assert!(!root.join("offsets.rs").exists());
        assert!(!root.join("offsets-provenance.json").exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn every_core_family_and_typed_failure_outcome_writes_only_a_report() {
        #[derive(Clone, Copy)]
        enum Failure {
            Missing,
            Ambiguous,
            Unsupported,
            ReadFailed,
        }

        fn outcome<T>(failure: Failure) -> DiscoveryOutcome<T> {
            match failure {
                Failure::Missing => DiscoveryOutcome::Missing {
                    diagnostic: "detector ran and found no viable candidate".into(),
                },
                Failure::Ambiguous => DiscoveryOutcome::Ambiguous {
                    diagnostic: "two semantically viable candidates survived".into(),
                },
                Failure::Unsupported => DiscoveryOutcome::Unsupported {
                    diagnostic: "required semantic dependency is unavailable".into(),
                },
                Failure::ReadFailed => DiscoveryOutcome::ReadFailed {
                    diagnostic: "candidate memory could not be read".into(),
                },
            }
        }

        fn accounting(failure: Failure) -> CandidateAccounting {
            match failure {
                Failure::Missing => CandidateAccounting {
                    examined: 2,
                    viable: 0,
                    accepted: 0,
                },
                Failure::Ambiguous => CandidateAccounting {
                    examined: 2,
                    viable: 2,
                    accepted: 0,
                },
                Failure::Unsupported | Failure::ReadFailed => CandidateAccounting {
                    examined: 1,
                    viable: 0,
                    accepted: 0,
                },
            }
        }

        let failures = [
            Failure::Missing,
            Failure::Ambiguous,
            Failure::Unsupported,
            Failure::ReadFailed,
        ];
        for family in ["Decrypt", "GNames", "GObjects", "GWorld"] {
            for failure in failures {
                let mut snapshot = fixture();
                match family {
                    "Decrypt" => {
                        let BootstrapDiscoveryRecord::Decrypt(record) = snapshot
                            .bootstrap_discoveries
                            .iter_mut()
                            .find(|record| record.id() == BootstrapDiscoveryId::Decrypt)
                            .unwrap()
                        else {
                            unreachable!()
                        };
                        record.outcome = outcome(failure);
                        record.accounting = accounting(failure);
                    }
                    "GNames" => {
                        let BootstrapDiscoveryRecord::GNames(record) = snapshot
                            .bootstrap_discoveries
                            .iter_mut()
                            .find(|record| record.id() == BootstrapDiscoveryId::GNames)
                            .unwrap()
                        else {
                            unreachable!()
                        };
                        record.outcome = outcome(failure);
                        record.accounting = accounting(failure);
                    }
                    "GObjects" => {
                        let BootstrapDiscoveryRecord::GObjects(record) = snapshot
                            .bootstrap_discoveries
                            .iter_mut()
                            .find(|record| record.id() == BootstrapDiscoveryId::GObjects)
                            .unwrap()
                        else {
                            unreachable!()
                        };
                        record.outcome = outcome(failure);
                        record.accounting = accounting(failure);
                    }
                    "GWorld" => {
                        let record = snapshot
                            .runtime_discoveries
                            .iter_mut()
                            .find(|record| record.id == RuntimeOffsetId::GWorld)
                            .unwrap();
                        record.outcome = outcome(failure);
                        record.accounting = accounting(failure);
                        record.path = None;
                    }
                    _ => unreachable!(),
                }

                let root = unique_temp(&format!("core_matrix_{family}"));
                std::fs::create_dir_all(&root).unwrap();
                assert!(generate_artifacts(&snapshot, &root, false).is_err());
                let report: serde_json::Value = serde_json::from_slice(
                    &std::fs::read(root.join("offsets-discovery-report.json")).unwrap(),
                )
                .unwrap();
                assert_eq!(report["core_complete"], false);
                assert!(root.join("offsets-discovery-report.json").is_file());
                assert!(!root.join("offsets.rs").exists());
                assert!(!root.join("offsets-provenance.json").exists());
                let _ = std::fs::remove_dir_all(root);
            }
        }
    }
}
