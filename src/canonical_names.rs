//! Reviewed, build-scoped presentation aliases for detached SDK Snapshots.
//!
//! This module deliberately has no `MemoryReader`, bootstrap, decoder, or
//! reflection-selection input. Its only authority is presentation: exact raw
//! declaration identities and structural facts already retained by an
//! authoritative [`SdkSnapshot`](crate::sdk_snapshot::SdkSnapshot).

use crate::sdk_snapshot::{
    AggregateIdentity, AggregateKind, BuildIdentity, CaptureId, SdkDeclarationIdentity,
    SdkDeclarationRelationshipKind, SdkDeclarationRelationshipOutcome, SdkFunctionIdentity,
    SdkSnapshot,
};
use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const CANONICAL_CATALOG_SCHEMA_VERSION: u32 = 2;
pub const CANONICAL_OVERLAY_SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanonicalNameCatalog {
    pub schema_version: u32,
    pub catalog_version: String,
    pub engine: String,
    pub scopes: Vec<CatalogBuildScope>,
    #[serde(default)]
    pub aliases: Vec<CatalogAlias>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogBuildScope {
    pub module_timestamp: u32,
    pub module_image_size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogAlias {
    pub id: String,
    pub canonical_alias: String,
    pub evidence: Vec<String>,
    pub selector: CatalogSelector,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogAggregateRef {
    pub package: String,
    pub owner_kind: AggregateKind,
    pub raw_name: String,
}

impl CatalogAggregateRef {
    fn identity(&self) -> AggregateIdentity {
        AggregateIdentity {
            package: self.package.clone(),
            owner_kind: self.owner_kind,
            owner: self.raw_name.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum CatalogSelector {
    Aggregate {
        package: String,
        owner_kind: AggregateKind,
        raw_name: String,
        metaclass: String,
        size: u32,
        alignment: u32,
        #[serde(default)]
        immediate_super: Option<CatalogAggregateRef>,
        #[serde(default)]
        required_child: Option<CatalogAggregateRef>,
    },
    Enum {
        package: String,
        raw_name: String,
        entry_count: usize,
        variants: Vec<CatalogEnumVariantFingerprint>,
        uses: Vec<CatalogEnumUseFingerprint>,
    },
    Property {
        owner: CatalogAggregateRef,
        raw_name: String,
        property_class: String,
        offset: u32,
        size: u32,
        array_dim: u32,
        cpp_type: String,
        flags: u64,
        #[serde(default)]
        referenced_type: Option<CatalogAggregateRef>,
    },
    Function {
        owner: CatalogAggregateRef,
        raw_name: String,
        flags: u32,
        params: Vec<CatalogParameterFingerprint>,
    },
    Parameter {
        owner: CatalogAggregateRef,
        function_raw_name: String,
        raw_name: String,
        property_class: String,
        offset: u32,
        size: u32,
        cpp_type: String,
        flags: u64,
    },
    EnumVariant {
        package: String,
        enum_raw_name: String,
        raw_name: String,
        value: i64,
        entry_count: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogEnumVariantFingerprint {
    pub raw_name: String,
    pub value: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogEnumUseFingerprint {
    pub owner: CatalogAggregateRef,
    pub property_raw_name: String,
    pub property_class: String,
    pub offset: u32,
    pub size: u32,
    pub cpp_type: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogParameterFingerprint {
    pub raw_name: String,
    pub property_class: String,
    pub cpp_type: String,
    pub offset: u32,
    pub size: u32,
    pub flags: u64,
}

#[derive(Debug, Clone)]
pub struct ValidatedCanonicalCatalog(CanonicalNameCatalog);

impl ValidatedCanonicalCatalog {
    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let catalog: CanonicalNameCatalog =
            toml::from_str(text).context("parse closed Canonical Name Catalog TOML schema")?;
        catalog.validate()?;
        Ok(Self(catalog))
    }

    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("read required Canonical Name Catalog {}", path.display()))?;
        Self::parse(&text)
            .with_context(|| format!("validate Canonical Name Catalog {}", path.display()))
    }

    pub fn load_reviewed() -> anyhow::Result<Self> {
        Self::load(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("canonical-name-catalog.toml")
                .as_path(),
        )
    }

    pub fn catalog_version(&self) -> &str {
        &self.0.catalog_version
    }

    pub fn require_build(&self, build: &BuildIdentity) -> anyhow::Result<()> {
        if self.0.engine != "TslGame" {
            anyhow::bail!(
                "Canonical Name Catalog engine scope `{}` is incompatible with TslGame",
                self.0.engine
            );
        }
        if !self.0.scopes.iter().any(|scope| {
            scope.module_timestamp == build.module.timestamp
                && scope.module_image_size == build.module.image_size
        }) {
            anyhow::bail!(
                "Canonical Name Catalog {} is stale or incompatible with PE timestamp 0x{:08X}, image size 0x{:08X}",
                self.0.catalog_version,
                build.module.timestamp,
                build.module.image_size,
            );
        }
        Ok(())
    }

    pub fn resolve(&self, snapshot: &SdkSnapshot) -> anyhow::Result<ResolvedCanonicalNames> {
        self.require_build(&snapshot.provenance.build)?;
        let mut records = self
            .0
            .aliases
            .iter()
            .map(|alias| resolve_alias(snapshot, alias))
            .collect::<Vec<_>>();
        records.sort_by(|left, right| left.catalog_entry_id.cmp(&right.catalog_entry_id));

        let mut display_symbols = BTreeMap::new();
        for record in &records {
            if record.outcome == CanonicalAliasOutcome::Unique
                && let (Some(identity), Some(alias)) = (&record.identity, &record.canonical_alias)
            {
                display_symbols.insert(identity.clone(), sanitize_identifier(alias));
            }
        }
        reject_symbol_collisions(snapshot, &mut records, &mut display_symbols);
        let covered_identities = records
            .iter()
            .filter_map(|record| record.identity.clone())
            .collect::<BTreeSet<_>>();
        let raw_fallbacks = raw_declarations(snapshot)
            .into_iter()
            .filter(|(identity, _, _)| !covered_identities.contains(identity))
            .map(
                |(identity, raw_name, rendered_symbol)| CanonicalRawFallbackRecord {
                    identity,
                    raw_name,
                    rendered_symbol,
                    evidence_class: CanonicalEvidenceClass::Presentation,
                    reason: "no canonical alias was applied to this exact declaration identity"
                        .into(),
                },
            )
            .collect();

        Ok(ResolvedCanonicalNames {
            overlay: CanonicalNameOverlay {
                schema_version: CANONICAL_OVERLAY_SCHEMA_VERSION,
                catalog_version: self.0.catalog_version.clone(),
                engine: self.0.engine.clone(),
                build: snapshot.provenance.build.clone(),
                capture_id: snapshot.provenance.capture_id.clone(),
                records,
                raw_fallbacks,
            },
            display_symbols,
        })
    }

    #[cfg(test)]
    pub fn empty_for(snapshot: &SdkSnapshot) -> Self {
        Self(CanonicalNameCatalog {
            schema_version: CANONICAL_CATALOG_SCHEMA_VERSION,
            catalog_version: "test-empty-v1".into(),
            engine: "TslGame".into(),
            scopes: vec![CatalogBuildScope {
                module_timestamp: snapshot.provenance.build.module.timestamp,
                module_image_size: snapshot.provenance.build.module.image_size,
            }],
            aliases: Vec::new(),
        })
    }
}

impl CanonicalNameCatalog {
    fn validate(&self) -> anyhow::Result<()> {
        if self.schema_version != CANONICAL_CATALOG_SCHEMA_VERSION {
            anyhow::bail!(
                "unsupported Canonical Name Catalog schema {}; expected {}",
                self.schema_version,
                CANONICAL_CATALOG_SCHEMA_VERSION
            );
        }
        if self.catalog_version.trim().is_empty() || self.engine.trim().is_empty() {
            anyhow::bail!("Canonical Name Catalog version and engine scope are mandatory");
        }
        if self.scopes.is_empty()
            || self
                .scopes
                .iter()
                .any(|scope| scope.module_timestamp == 0 || scope.module_image_size == 0)
        {
            anyhow::bail!("Canonical Name Catalog requires complete exact build scopes");
        }
        let mut scopes = BTreeSet::new();
        for scope in &self.scopes {
            if !scopes.insert((scope.module_timestamp, scope.module_image_size)) {
                anyhow::bail!("Canonical Name Catalog contains a duplicate build scope");
            }
        }
        let mut ids = BTreeSet::new();
        let mut targets = BTreeSet::new();
        for alias in &self.aliases {
            if alias.id.trim().is_empty()
                || alias.canonical_alias.trim().is_empty()
                || alias.evidence.is_empty()
                || alias
                    .evidence
                    .iter()
                    .any(|evidence| evidence.trim().is_empty())
            {
                anyhow::bail!(
                    "Canonical Name Catalog aliases require an id, alias, and non-empty presentation evidence"
                );
            }
            if !ids.insert(alias.id.clone()) {
                anyhow::bail!("duplicate Canonical Name Catalog entry id `{}`", alias.id);
            }
            validate_selector(&alias.id, &alias.selector)?;
            let key = selector_target_key(&alias.selector);
            if !targets.insert(key.clone()) {
                anyhow::bail!("duplicate Canonical Name Catalog selector `{key}`");
            }
        }
        Ok(())
    }
}

fn validate_selector(id: &str, selector: &CatalogSelector) -> anyhow::Result<()> {
    let aggregate_ref_is_complete = |reference: &CatalogAggregateRef| {
        !reference.package.trim().is_empty() && !reference.raw_name.trim().is_empty()
    };
    match selector {
        CatalogSelector::Aggregate {
            package,
            raw_name,
            metaclass,
            size,
            alignment,
            immediate_super,
            required_child,
            ..
        } => {
            if package.trim().is_empty()
                || raw_name.trim().is_empty()
                || metaclass.trim().is_empty()
                || *size == 0
                || *alignment == 0
                || immediate_super
                    .as_ref()
                    .is_some_and(|reference| !aggregate_ref_is_complete(reference))
                || required_child
                    .as_ref()
                    .is_some_and(|reference| !aggregate_ref_is_complete(reference))
            {
                anyhow::bail!("aggregate catalog selector `{id}` is incomplete");
            }
        }
        CatalogSelector::Enum {
            package,
            raw_name,
            entry_count,
            variants,
            uses,
        } => {
            if package.trim().is_empty()
                || raw_name.trim().is_empty()
                || *entry_count == 0
                || *entry_count != variants.len()
            {
                anyhow::bail!(
                    "enum catalog selector `{id}` has an incomplete identity or contradictory entry count"
                );
            }
            let variant_names = variants
                .iter()
                .map(|variant| variant.raw_name.as_str())
                .collect::<BTreeSet<_>>();
            if variant_names.len() != variants.len()
                || variants
                    .iter()
                    .any(|variant| variant.raw_name.trim().is_empty())
            {
                anyhow::bail!("enum catalog selector `{id}` has duplicate or empty entries");
            }
            if uses.is_empty() {
                anyhow::bail!(
                    "enum Canonical Name Catalog selector `{id}` requires at least one exact owner/use-site fingerprint"
                );
            }
            let use_keys = uses
                .iter()
                .map(|use_site| {
                    (
                        &use_site.owner,
                        use_site.property_raw_name.as_str(),
                        use_site.offset,
                    )
                })
                .collect::<BTreeSet<_>>();
            if use_keys.len() != uses.len()
                || uses.iter().any(|use_site| {
                    !aggregate_ref_is_complete(&use_site.owner)
                        || use_site.property_raw_name.trim().is_empty()
                        || use_site.property_class.trim().is_empty()
                        || use_site.cpp_type.trim().is_empty()
                        || use_site.size == 0
                })
            {
                anyhow::bail!("enum catalog selector `{id}` has an incomplete use-site");
            }
        }
        CatalogSelector::Property {
            owner,
            raw_name,
            property_class,
            size,
            array_dim,
            cpp_type,
            referenced_type,
            ..
        } => {
            if !aggregate_ref_is_complete(owner)
                || raw_name.trim().is_empty()
                || property_class.trim().is_empty()
                || cpp_type.trim().is_empty()
                || *size == 0
                || *array_dim == 0
                || referenced_type
                    .as_ref()
                    .is_some_and(|reference| !aggregate_ref_is_complete(reference))
            {
                anyhow::bail!("property catalog selector `{id}` is incomplete");
            }
        }
        CatalogSelector::Function {
            owner,
            raw_name,
            params,
            ..
        } => {
            let parameter_keys = params
                .iter()
                .map(|param| (param.raw_name.as_str(), param.offset))
                .collect::<BTreeSet<_>>();
            if !aggregate_ref_is_complete(owner)
                || raw_name.trim().is_empty()
                || parameter_keys.len() != params.len()
                || params.iter().any(|param| {
                    param.raw_name.trim().is_empty()
                        || param.property_class.trim().is_empty()
                        || param.cpp_type.trim().is_empty()
                        || param.size == 0
                })
            {
                anyhow::bail!("function catalog selector `{id}` is incomplete");
            }
        }
        CatalogSelector::Parameter {
            owner,
            function_raw_name,
            raw_name,
            property_class,
            size,
            cpp_type,
            ..
        } => {
            if !aggregate_ref_is_complete(owner)
                || function_raw_name.trim().is_empty()
                || raw_name.trim().is_empty()
                || property_class.trim().is_empty()
                || cpp_type.trim().is_empty()
                || *size == 0
            {
                anyhow::bail!("parameter catalog selector `{id}` is incomplete");
            }
        }
        CatalogSelector::EnumVariant {
            package,
            enum_raw_name,
            raw_name,
            entry_count,
            ..
        } => {
            if package.trim().is_empty()
                || enum_raw_name.trim().is_empty()
                || raw_name.trim().is_empty()
                || *entry_count == 0
            {
                anyhow::bail!("enum variant catalog selector `{id}` is incomplete");
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CanonicalIdentity {
    Aggregate {
        identity: AggregateIdentity,
    },
    Enum {
        package: String,
        raw_name: String,
    },
    Property {
        owner: AggregateIdentity,
        raw_name: String,
        offset: u32,
    },
    Function {
        identity: SdkFunctionIdentity,
    },
    Parameter {
        function: SdkFunctionIdentity,
        raw_name: String,
        offset: u32,
    },
    EnumVariant {
        package: String,
        enum_raw_name: String,
        raw_name: String,
        value: i64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CanonicalAliasOutcome {
    Unique,
    Missing,
    Ambiguous,
    Conflicting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CanonicalEvidenceClass {
    Presentation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanonicalAliasRecord {
    pub catalog_entry_id: String,
    pub outcome: CanonicalAliasOutcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity: Option<CanonicalIdentity>,
    pub selector: CatalogSelector,
    pub raw_name: String,
    pub proposed_alias: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub canonical_alias: Option<String>,
    pub evidence_class: CanonicalEvidenceClass,
    pub evidence: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rejection_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanonicalRawFallbackRecord {
    pub identity: CanonicalIdentity,
    pub raw_name: String,
    pub rendered_symbol: String,
    pub evidence_class: CanonicalEvidenceClass,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanonicalNameOverlay {
    pub schema_version: u32,
    pub catalog_version: String,
    pub engine: String,
    pub build: BuildIdentity,
    pub capture_id: CaptureId,
    pub records: Vec<CanonicalAliasRecord>,
    pub raw_fallbacks: Vec<CanonicalRawFallbackRecord>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CanonicalDisplayProjection {
    display_symbols: BTreeMap<CanonicalIdentity, String>,
}

impl CanonicalDisplayProjection {
    pub fn raw() -> Self {
        Self::default()
    }

    pub fn load_for_index(index_path: &Path, snapshot: &SdkSnapshot) -> anyhow::Result<Self> {
        if snapshot.authority_model.reviewed_build_binding().is_none() {
            return Ok(Self::raw());
        }
        let parent = index_path.parent().unwrap_or_else(|| Path::new("."));
        let overlay_path = parent.join("canonical-name-overlay.json");
        let bytes = std::fs::read(&overlay_path).with_context(|| {
            format!(
                "reviewed_build_pinned SDK index requires sibling Canonical Name Overlay {}; recapture the complete managed pinned artifact set",
                overlay_path.display()
            )
        })?;
        let document = serde_json::from_slice::<serde_json::Value>(&bytes)
            .with_context(|| format!("parse Canonical Name Overlay {}", overlay_path.display()))?;
        let schema = document
            .get("schema_version")
            .and_then(serde_json::Value::as_u64)
            .context("Canonical Name Overlay does not contain a numeric schema_version")?;
        if schema != u64::from(CANONICAL_OVERLAY_SCHEMA_VERSION) {
            anyhow::bail!(
                "Canonical Name Overlay schema {schema} is unsupported (expected {CANONICAL_OVERLAY_SCHEMA_VERSION}); recapture the complete managed pinned artifact set"
            );
        }
        let overlay: CanonicalNameOverlay = serde_json::from_slice(&bytes)
            .with_context(|| format!("load Canonical Name Overlay {}", overlay_path.display()))?;
        overlay.validate_for_index(snapshot)?;
        let display_symbols = overlay
            .records
            .iter()
            .filter_map(|record| {
                (record.outcome == CanonicalAliasOutcome::Unique).then(|| {
                    Some((
                        record.identity.clone()?,
                        sanitize_identifier(&record.canonical_alias.clone()?),
                    ))
                })?
            })
            .collect();
        Ok(Self { display_symbols })
    }

    pub fn display(&self, identity: &CanonicalIdentity) -> Option<&str> {
        self.display_symbols.get(identity).map(String::as_str)
    }

    #[cfg(test)]
    pub(crate) fn from_display_symbols(
        symbols: impl IntoIterator<Item = (CanonicalIdentity, String)>,
    ) -> Self {
        Self {
            display_symbols: symbols.into_iter().collect(),
        }
    }
}

impl CanonicalNameOverlay {
    fn validate_for_index(&self, snapshot: &SdkSnapshot) -> anyhow::Result<()> {
        if self.schema_version != CANONICAL_OVERLAY_SCHEMA_VERSION {
            anyhow::bail!(
                "Canonical Name Overlay schema {} is unsupported (expected {})",
                self.schema_version,
                CANONICAL_OVERLAY_SCHEMA_VERSION
            );
        }
        let reviewed = ValidatedCanonicalCatalog::load_reviewed()
            .context("load the supported Canonical Name Catalog version")?;
        if self.catalog_version != reviewed.catalog_version() {
            anyhow::bail!(
                "Canonical Name Overlay catalog version `{}` is unsupported (expected `{}`); recapture the complete managed pinned artifact set",
                self.catalog_version,
                reviewed.catalog_version()
            );
        }
        if self.engine != "TslGame" {
            anyhow::bail!(
                "Canonical Name Overlay engine `{}` is incompatible with TslGame",
                self.engine
            );
        }
        if self.build != snapshot.provenance.build
            || self.capture_id != snapshot.provenance.capture_id
        {
            anyhow::bail!(
                "SDK index and sibling Canonical Name Overlay have different build or capture identities; recapture the complete managed pinned artifact set"
            );
        }
        let mut record_ids = BTreeSet::new();
        let mut projected_identities = BTreeSet::new();
        for record in &self.records {
            if record.catalog_entry_id.trim().is_empty()
                || !record_ids.insert(record.catalog_entry_id.as_str())
            {
                anyhow::bail!(
                    "Canonical Name Overlay contains an empty or duplicate catalog entry ID"
                );
            }
            let unique = record.outcome == CanonicalAliasOutcome::Unique;
            if unique != (record.identity.is_some() && record.canonical_alias.is_some()) {
                anyhow::bail!(
                    "Canonical Name Overlay record `{}` has an inconsistent unique alias outcome",
                    record.catalog_entry_id
                );
            }
            if !unique && record.canonical_alias.is_some() {
                anyhow::bail!(
                    "Canonical Name Overlay record `{}` applies an alias without a unique outcome",
                    record.catalog_entry_id
                );
            }
            if let Some(identity) = &record.identity {
                validate_overlay_identity(snapshot, identity, &record.raw_name)?;
                if unique && !projected_identities.insert(identity.clone()) {
                    anyhow::bail!(
                        "Canonical Name Overlay applies more than one alias to exact identity {identity:?}"
                    );
                }
            }
            if record
                .canonical_alias
                .as_ref()
                .is_some_and(|alias| alias.trim().is_empty())
            {
                anyhow::bail!(
                    "Canonical Name Overlay record `{}` contains an empty canonical alias",
                    record.catalog_entry_id
                );
            }
        }
        let mut fallback_identities = BTreeSet::new();
        for fallback in &self.raw_fallbacks {
            validate_overlay_identity(snapshot, &fallback.identity, &fallback.raw_name)?;
            if !fallback_identities.insert(fallback.identity.clone())
                || projected_identities.contains(&fallback.identity)
            {
                anyhow::bail!(
                    "Canonical Name Overlay contains duplicate or contradictory raw fallback identity {:?}",
                    fallback.identity
                );
            }
        }
        let mut display_symbols = self
            .records
            .iter()
            .filter_map(|record| {
                (record.outcome == CanonicalAliasOutcome::Unique).then(|| {
                    Some((
                        record.identity.clone()?,
                        sanitize_identifier(&record.canonical_alias.clone()?),
                    ))
                })?
            })
            .collect::<BTreeMap<_, _>>();
        let before = display_symbols.clone();
        let mut normalized_records = self.records.clone();
        reject_symbol_collisions(snapshot, &mut normalized_records, &mut display_symbols);
        if display_symbols != before {
            anyhow::bail!(
                "Canonical Name Overlay contains colliding canonical aliases that must use deterministic raw fallback; recapture the complete managed pinned artifact set"
            );
        }
        Ok(())
    }
}

fn validate_overlay_identity(
    snapshot: &SdkSnapshot,
    identity: &CanonicalIdentity,
    raw_name: &str,
) -> anyhow::Result<()> {
    let valid = match identity {
        CanonicalIdentity::Aggregate { identity } => snapshot
            .aggregate(identity)
            .is_some_and(|aggregate| aggregate.name == raw_name),
        CanonicalIdentity::Enum {
            package,
            raw_name: identity_name,
        } => snapshot.packages.get(package).is_some_and(|sdk_package| {
            sdk_package
                .enums
                .iter()
                .filter(|enumeration| {
                    enumeration.name == *identity_name && identity_name == raw_name
                })
                .count()
                == 1
        }),
        CanonicalIdentity::Property {
            owner,
            raw_name: identity_name,
            offset,
        } => snapshot.aggregate(owner).is_some_and(|aggregate| {
            aggregate
                .properties
                .iter()
                .filter(|property| {
                    property.name == *identity_name
                        && identity_name == raw_name
                        && property.offset == *offset
                })
                .count()
                == 1
        }),
        CanonicalIdentity::Function { identity } => snapshot
            .aggregate(&identity.owner)
            .is_some_and(|aggregate| {
                aggregate
                    .functions
                    .iter()
                    .filter(|function| function.name == identity.name && identity.name == raw_name)
                    .count()
                    == 1
            }),
        CanonicalIdentity::Parameter {
            function,
            raw_name: identity_name,
            offset,
        } => snapshot
            .aggregate(&function.owner)
            .is_some_and(|aggregate| {
                aggregate
                    .functions
                    .iter()
                    .filter(|candidate| candidate.name == function.name)
                    .flat_map(|candidate| candidate.params.iter())
                    .filter(|parameter| {
                        parameter.property.name == *identity_name
                            && identity_name == raw_name
                            && parameter.property.offset == *offset
                    })
                    .count()
                    == 1
            }),
        CanonicalIdentity::EnumVariant {
            package,
            enum_raw_name,
            raw_name: identity_name,
            value,
        } => snapshot.packages.get(package).is_some_and(|sdk_package| {
            sdk_package
                .enums
                .iter()
                .filter(|enumeration| enumeration.name == *enum_raw_name)
                .flat_map(|enumeration| enumeration.variants.iter())
                .filter(|(name, variant_value)| {
                    name == identity_name && identity_name == raw_name && variant_value == value
                })
                .count()
                == 1
        }),
    };
    if !valid {
        anyhow::bail!(
            "Canonical Name Overlay identity {identity:?} does not match the exact raw SDK declaration; recapture the complete managed pinned artifact set"
        );
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct ResolvedCanonicalNames {
    pub overlay: CanonicalNameOverlay,
    pub display_symbols: BTreeMap<CanonicalIdentity, String>,
}

impl ResolvedCanonicalNames {
    pub fn write_sidecar(&self, path: &Path) -> anyhow::Result<()> {
        let bytes = serde_json::to_vec_pretty(&self.overlay)
            .context("serialize deterministic Canonical Name Overlay")?;
        std::fs::write(path, bytes)
            .with_context(|| format!("write Canonical Name Overlay {}", path.display()))
    }

    pub fn display(&self, identity: &CanonicalIdentity) -> Option<&str> {
        self.display_symbols.get(identity).map(String::as_str)
    }

    pub fn materialize(&self, snapshot: &SdkSnapshot) -> SdkSnapshot {
        let mut output = snapshot.clone();
        let unambiguous_type_replacements = self.unambiguous_type_replacements(snapshot);
        let aggregate_type_replacements = self.aggregate_type_replacements(snapshot);
        let enum_use_replacements = self.enum_use_replacements(snapshot);
        for package in output.packages.values_mut() {
            for aggregate in package.classes.iter_mut().chain(package.structs.iter_mut()) {
                let owner = aggregate.identity();
                if let Some(alias) = self.display(&CanonicalIdentity::Aggregate {
                    identity: owner.clone(),
                }) {
                    aggregate.cpp_name = aggregate_cpp_alias(aggregate, alias);
                }
                if let Some(super_name) = &mut aggregate.super_cpp_name {
                    let mut replacements = unambiguous_type_replacements.clone();
                    if let Some(target) = extends_target(snapshot, &owner)
                        && let Some((raw, canonical)) = aggregate_type_replacements.get(&target)
                    {
                        replacements.insert(raw.clone(), canonical.clone());
                    }
                    *super_name = rewrite_cpp_type(super_name, &replacements);
                }
                for property in &mut aggregate.properties {
                    let identity = CanonicalIdentity::Property {
                        owner: owner.clone(),
                        raw_name: property.name.clone(),
                        offset: property.offset,
                    };
                    let mut replacements = unambiguous_type_replacements.clone();
                    if let Some(target) = &property.normalized_type.target
                        && let Some((raw, canonical)) = aggregate_type_replacements.get(target)
                    {
                        replacements.insert(raw.clone(), canonical.clone());
                    }
                    if let Some((raw, canonical)) = enum_use_replacements.get(&(
                        owner.clone(),
                        property.name.clone(),
                        property.offset,
                    )) {
                        replacements.insert(raw.clone(), canonical.clone());
                    }
                    property.cpp_type = rewrite_cpp_type(&property.cpp_type, &replacements);
                    if let Some(alias) = self.display(&identity) {
                        property.name = alias.to_owned();
                    }
                }
                for function in &mut aggregate.functions {
                    let raw_function_name = function.name.clone();
                    let function_identity = SdkFunctionIdentity {
                        owner: owner.clone(),
                        name: raw_function_name.clone(),
                    };
                    for param in &mut function.params {
                        let identity = CanonicalIdentity::Parameter {
                            function: function_identity.clone(),
                            raw_name: param.property.name.clone(),
                            offset: param.property.offset,
                        };
                        let mut replacements = unambiguous_type_replacements.clone();
                        if let Some(target) = &param.property.normalized_type.target
                            && let Some((raw, canonical)) = aggregate_type_replacements.get(target)
                        {
                            replacements.insert(raw.clone(), canonical.clone());
                        }
                        param.property.cpp_type =
                            rewrite_cpp_type(&param.property.cpp_type, &replacements);
                        if let Some(alias) = self.display(&identity) {
                            param.property.name = alias.to_owned();
                        }
                    }
                    if let Some(alias) = self.display(&CanonicalIdentity::Function {
                        identity: function_identity,
                    }) {
                        function.name = alias.to_owned();
                    }
                }
            }
            for sdk_enum in &mut package.enums {
                let raw_enum_name = sdk_enum.name.clone();
                if let Some(alias) = self.display(&CanonicalIdentity::Enum {
                    package: sdk_enum.package.clone(),
                    raw_name: raw_enum_name.clone(),
                }) {
                    sdk_enum.cpp_name = enum_cpp_alias(alias);
                }
                for (name, value) in &mut sdk_enum.variants {
                    if let Some(alias) = self.display(&CanonicalIdentity::EnumVariant {
                        package: sdk_enum.package.clone(),
                        enum_raw_name: raw_enum_name.clone(),
                        raw_name: name.clone(),
                        value: *value,
                    }) {
                        *name = alias.to_owned();
                    }
                }
            }
            package.classes.sort_by(|a, b| a.cpp_name.cmp(&b.cpp_name));
            package.structs.sort_by(|a, b| a.cpp_name.cmp(&b.cpp_name));
            package.enums.sort_by(|a, b| a.cpp_name.cmp(&b.cpp_name));
        }
        output
    }

    fn aggregate_type_replacements(
        &self,
        snapshot: &SdkSnapshot,
    ) -> BTreeMap<AggregateIdentity, (String, String)> {
        let mut replacements = BTreeMap::new();
        for package in snapshot.packages.values() {
            for aggregate in package.classes.iter().chain(package.structs.iter()) {
                if let Some(alias) = self.display(&CanonicalIdentity::Aggregate {
                    identity: aggregate.identity(),
                }) {
                    replacements.insert(
                        aggregate.identity(),
                        (
                            aggregate.cpp_name.clone(),
                            aggregate_cpp_alias(aggregate, alias),
                        ),
                    );
                }
            }
        }
        replacements
    }

    fn unambiguous_type_replacements(&self, snapshot: &SdkSnapshot) -> BTreeMap<String, String> {
        let mut counts = BTreeMap::<String, usize>::new();
        for package in snapshot.packages.values() {
            for aggregate in package.classes.iter().chain(package.structs.iter()) {
                *counts.entry(aggregate.cpp_name.clone()).or_default() += 1;
            }
            for sdk_enum in &package.enums {
                *counts.entry(sdk_enum.cpp_name.clone()).or_default() += 1;
            }
        }

        let mut replacements = BTreeMap::new();
        for package in snapshot.packages.values() {
            for aggregate in package.classes.iter().chain(package.structs.iter()) {
                if counts.get(&aggregate.cpp_name) == Some(&1)
                    && let Some(alias) = self.display(&CanonicalIdentity::Aggregate {
                        identity: aggregate.identity(),
                    })
                {
                    replacements.insert(
                        aggregate.cpp_name.clone(),
                        aggregate_cpp_alias(aggregate, alias),
                    );
                }
            }
            for sdk_enum in &package.enums {
                if counts.get(&sdk_enum.cpp_name) != Some(&1) {
                    continue;
                }
                if let Some(alias) = self.display(&CanonicalIdentity::Enum {
                    package: sdk_enum.package.clone(),
                    raw_name: sdk_enum.name.clone(),
                }) {
                    replacements.insert(sdk_enum.cpp_name.clone(), enum_cpp_alias(alias));
                }
            }
        }
        replacements
    }

    fn enum_use_replacements(
        &self,
        snapshot: &SdkSnapshot,
    ) -> BTreeMap<(AggregateIdentity, String, u32), (String, String)> {
        let mut replacements = BTreeMap::new();
        for record in &self.overlay.records {
            let CatalogSelector::Enum {
                package,
                raw_name,
                uses,
                ..
            } = &record.selector
            else {
                continue;
            };
            if record.outcome != CanonicalAliasOutcome::Unique {
                continue;
            }
            let Some(sdk_enum) = enums(snapshot)
                .find(|sdk_enum| sdk_enum.package == *package && sdk_enum.name == *raw_name)
            else {
                continue;
            };
            let Some(alias) = self.display(&CanonicalIdentity::Enum {
                package: package.clone(),
                raw_name: raw_name.clone(),
            }) else {
                continue;
            };
            for use_site in uses {
                replacements.insert(
                    (
                        use_site.owner.identity(),
                        use_site.property_raw_name.clone(),
                        use_site.offset,
                    ),
                    (sdk_enum.cpp_name.clone(), enum_cpp_alias(alias)),
                );
            }
        }
        replacements
    }

    pub fn raw_property_name<'a>(
        &'a self,
        owner: &AggregateIdentity,
        offset: u32,
        rendered: &str,
    ) -> Option<&'a str> {
        self.display_symbols
            .iter()
            .find_map(|(identity, alias)| match identity {
                CanonicalIdentity::Property {
                    owner: candidate_owner,
                    raw_name,
                    offset: candidate_offset,
                } if candidate_owner == owner
                    && *candidate_offset == offset
                    && alias == rendered =>
                {
                    Some(raw_name.as_str())
                }
                _ => None,
            })
    }

    pub fn raw_function_name<'a>(
        &'a self,
        owner: &AggregateIdentity,
        rendered: &str,
    ) -> Option<&'a str> {
        self.display_symbols
            .iter()
            .find_map(|(identity, alias)| match identity {
                CanonicalIdentity::Function { identity }
                    if &identity.owner == owner && alias == rendered =>
                {
                    Some(identity.name.as_str())
                }
                _ => None,
            })
    }

    pub fn raw_parameter_name<'a>(
        &'a self,
        owner: &AggregateIdentity,
        rendered_function: &str,
        offset: u32,
        rendered: &str,
    ) -> Option<&'a str> {
        self.display_symbols
            .iter()
            .find_map(|(identity, alias)| match identity {
                CanonicalIdentity::Parameter {
                    function,
                    raw_name,
                    offset: candidate_offset,
                } if &function.owner == owner
                    && *candidate_offset == offset
                    && alias == rendered
                    && self
                        .display(&CanonicalIdentity::Function {
                            identity: function.clone(),
                        })
                        .map_or(function.name == rendered_function, |function_alias| {
                            function_alias == rendered_function
                        }) =>
                {
                    Some(raw_name.as_str())
                }
                _ => None,
            })
    }

    pub fn raw_variant_name<'a>(
        &'a self,
        package: &str,
        enum_raw_name: &str,
        value: i64,
        rendered: &str,
    ) -> Option<&'a str> {
        self.display_symbols
            .iter()
            .find_map(|(identity, alias)| match identity {
                CanonicalIdentity::EnumVariant {
                    package: candidate_package,
                    enum_raw_name: candidate_enum,
                    raw_name,
                    value: candidate_value,
                } if candidate_package == package
                    && candidate_enum == enum_raw_name
                    && *candidate_value == value
                    && alias == rendered =>
                {
                    Some(raw_name.as_str())
                }
                _ => None,
            })
    }
}

fn resolve_alias(snapshot: &SdkSnapshot, alias: &CatalogAlias) -> CanonicalAliasRecord {
    let (candidates, conflicts, raw_name) = selector_candidates(snapshot, &alias.selector);
    let (outcome, identity, rejection_reason) = match candidates.as_slice() {
        [] => (
            CanonicalAliasOutcome::Missing,
            None,
            Some("no declaration matched the exact raw identity".into()),
        ),
        [identity] if conflicts.is_empty() => {
            (CanonicalAliasOutcome::Unique, Some(identity.clone()), None)
        }
        [identity] => (
            CanonicalAliasOutcome::Conflicting,
            Some(identity.clone()),
            Some(conflicts.join("; ")),
        ),
        _ => (
            CanonicalAliasOutcome::Ambiguous,
            None,
            Some(format!(
                "{} declarations matched the exact selector",
                candidates.len()
            )),
        ),
    };
    CanonicalAliasRecord {
        catalog_entry_id: alias.id.clone(),
        outcome,
        identity,
        selector: alias.selector.clone(),
        raw_name,
        proposed_alias: alias.canonical_alias.clone(),
        canonical_alias: (outcome == CanonicalAliasOutcome::Unique)
            .then(|| alias.canonical_alias.clone()),
        evidence_class: CanonicalEvidenceClass::Presentation,
        evidence: alias.evidence.clone(),
        rejection_reason,
    }
}

fn selector_candidates(
    snapshot: &SdkSnapshot,
    selector: &CatalogSelector,
) -> (Vec<CanonicalIdentity>, Vec<String>, String) {
    match selector {
        CatalogSelector::Aggregate {
            package,
            owner_kind,
            raw_name,
            metaclass,
            size,
            alignment,
            immediate_super,
            required_child,
        } => {
            let mut conflicts = Vec::new();
            let found = aggregates(snapshot)
                .filter(|aggregate| {
                    aggregate.package == *package
                        && aggregate.kind == *owner_kind
                        && aggregate.name == *raw_name
                })
                .collect::<Vec<_>>();
            if let [aggregate] = found.as_slice() {
                if aggregate.metaclass != *metaclass {
                    conflicts.push(format!(
                        "metaclass `{}` != expected `{metaclass}`",
                        aggregate.metaclass
                    ));
                }
                if aggregate.size != *size || aggregate.alignment != *alignment {
                    conflicts.push(format!(
                        "layout size/alignment 0x{:X}/{} != expected 0x{size:X}/{alignment}",
                        aggregate.size, aggregate.alignment
                    ));
                }
                let identity = aggregate.identity();
                if let Some(expected) = immediate_super
                    && extends_target(snapshot, &identity) != Some(expected.identity())
                {
                    conflicts.push("immediate super exact identity disagrees".into());
                }
                if let Some(child) = required_child
                    && extends_target(snapshot, &child.identity()) != Some(identity)
                {
                    conflicts.push("required child does not extend the selected parent".into());
                }
            }
            (
                found
                    .into_iter()
                    .map(|aggregate| CanonicalIdentity::Aggregate {
                        identity: aggregate.identity(),
                    })
                    .collect(),
                conflicts,
                raw_name.clone(),
            )
        }
        CatalogSelector::Enum {
            package,
            raw_name,
            entry_count,
            variants,
            uses,
        } => {
            let mut conflicts = Vec::new();
            let found = enums(snapshot)
                .filter(|sdk_enum| sdk_enum.package == *package && sdk_enum.name == *raw_name)
                .collect::<Vec<_>>();
            if let [sdk_enum] = found.as_slice() {
                let observed = sdk_enum.variants.iter().cloned().collect::<BTreeSet<_>>();
                let expected = variants
                    .iter()
                    .map(|variant| (variant.raw_name.clone(), variant.value))
                    .collect::<BTreeSet<_>>();
                if sdk_enum.variants.len() != *entry_count || observed != expected {
                    conflicts
                        .push("enum entry count or numeric variant fingerprint disagrees".into());
                }
                for use_site in uses {
                    let owner_identity = use_site.owner.identity();
                    let properties = aggregates(snapshot)
                        .filter(|aggregate| aggregate.identity() == owner_identity)
                        .flat_map(|aggregate| aggregate.properties.iter())
                        .filter(|property| {
                            property.name == use_site.property_raw_name
                                && property.offset == use_site.offset
                        })
                        .collect::<Vec<_>>();
                    match properties.as_slice() {
                        [property]
                            if property.property_class == use_site.property_class
                                && property.size == use_site.size
                                && property.cpp_type == use_site.cpp_type
                                && cpp_type_contains_token(
                                    &property.cpp_type,
                                    &sdk_enum.cpp_name,
                                ) => {}
                        [property] => conflicts.push(format!(
                            "enum use site {}::{}/0x{:X} class/type/size `{}`/`{}`/0x{:X} does not match expected `{}`/`{}`/0x{:X} or selected enum `{}`",
                            use_site.owner.raw_name,
                            use_site.property_raw_name,
                            use_site.offset,
                            property.property_class,
                            property.cpp_type,
                            property.size,
                            use_site.property_class,
                            use_site.cpp_type,
                            use_site.size,
                            sdk_enum.cpp_name,
                        )),
                        [] => conflicts.push(format!(
                            "enum use site {}::{}/0x{:X} is missing",
                            use_site.owner.raw_name,
                            use_site.property_raw_name,
                            use_site.offset,
                        )),
                        _ => conflicts.push(format!(
                            "enum use site {}::{}/0x{:X} is ambiguous",
                            use_site.owner.raw_name,
                            use_site.property_raw_name,
                            use_site.offset,
                        )),
                    }
                }
            }
            (
                found
                    .into_iter()
                    .map(|_| CanonicalIdentity::Enum {
                        package: package.clone(),
                        raw_name: raw_name.clone(),
                    })
                    .collect(),
                conflicts,
                raw_name.clone(),
            )
        }
        CatalogSelector::Property {
            owner,
            raw_name,
            property_class,
            offset,
            size,
            array_dim,
            cpp_type,
            flags,
            referenced_type,
        } => {
            let mut conflicts = Vec::new();
            let owner_identity = owner.identity();
            let found = aggregates(snapshot)
                .filter(|aggregate| aggregate.identity() == owner_identity)
                .flat_map(|aggregate| aggregate.properties.iter())
                .filter(|property| property.name == *raw_name && property.offset == *offset)
                .collect::<Vec<_>>();
            if let [property] = found.as_slice() {
                if property.size != *size
                    || property.array_dim != *array_dim
                    || property.property_class != *property_class
                    || property.cpp_type != *cpp_type
                    || property.flags != *flags
                {
                    conflicts.push("property type/layout/flags fingerprint disagrees".into());
                }
                if let Some(expected) = referenced_type
                    && property.normalized_type.target.as_ref() != Some(&expected.identity())
                {
                    conflicts.push("property referenced aggregate exact identity disagrees".into());
                }
            }
            (
                found
                    .into_iter()
                    .map(|_| CanonicalIdentity::Property {
                        owner: owner_identity.clone(),
                        raw_name: raw_name.clone(),
                        offset: *offset,
                    })
                    .collect(),
                conflicts,
                raw_name.clone(),
            )
        }
        CatalogSelector::Function {
            owner,
            raw_name,
            flags,
            params,
        } => {
            let mut conflicts = Vec::new();
            let owner_identity = owner.identity();
            let found = aggregates(snapshot)
                .filter(|aggregate| aggregate.identity() == owner_identity)
                .flat_map(|aggregate| aggregate.functions.iter())
                .filter(|function| function.name == *raw_name)
                .collect::<Vec<_>>();
            if let [function] = found.as_slice() {
                let observed = function
                    .params
                    .iter()
                    .map(|param| CatalogParameterFingerprint {
                        raw_name: param.property.name.clone(),
                        property_class: param.property.property_class.clone(),
                        cpp_type: param.property.cpp_type.clone(),
                        offset: param.property.offset,
                        size: param.property.size,
                        flags: param.property.flags,
                    })
                    .collect::<Vec<_>>();
                if function.flags != *flags || observed != *params {
                    conflicts.push("function flags or parameter fingerprint disagrees".into());
                }
            }
            (
                found
                    .into_iter()
                    .map(|_| CanonicalIdentity::Function {
                        identity: SdkFunctionIdentity {
                            owner: owner_identity.clone(),
                            name: raw_name.clone(),
                        },
                    })
                    .collect(),
                conflicts,
                raw_name.clone(),
            )
        }
        CatalogSelector::Parameter {
            owner,
            function_raw_name,
            raw_name,
            property_class,
            offset,
            size,
            cpp_type,
            flags,
        } => {
            let mut conflicts = Vec::new();
            let owner_identity = owner.identity();
            let function_identity = SdkFunctionIdentity {
                owner: owner_identity.clone(),
                name: function_raw_name.clone(),
            };
            let found = aggregates(snapshot)
                .filter(|aggregate| aggregate.identity() == owner_identity)
                .flat_map(|aggregate| aggregate.functions.iter())
                .filter(|function| function.name == *function_raw_name)
                .flat_map(|function| function.params.iter())
                .filter(|param| {
                    param.property.name == *raw_name && param.property.offset == *offset
                })
                .collect::<Vec<_>>();
            if let [param] = found.as_slice()
                && (param.property.size != *size
                    || param.property.property_class != *property_class
                    || param.property.cpp_type != *cpp_type
                    || param.property.flags != *flags)
            {
                conflicts.push("parameter type/layout/flags fingerprint disagrees".into());
            }
            (
                found
                    .into_iter()
                    .map(|_| CanonicalIdentity::Parameter {
                        function: function_identity.clone(),
                        raw_name: raw_name.clone(),
                        offset: *offset,
                    })
                    .collect(),
                conflicts,
                raw_name.clone(),
            )
        }
        CatalogSelector::EnumVariant {
            package,
            enum_raw_name,
            raw_name,
            value,
            entry_count,
        } => {
            let mut conflicts = Vec::new();
            let matching_enums = enums(snapshot)
                .filter(|sdk_enum| sdk_enum.package == *package && sdk_enum.name == *enum_raw_name)
                .collect::<Vec<_>>();
            if let [sdk_enum] = matching_enums.as_slice()
                && sdk_enum.variants.len() != *entry_count
            {
                conflicts.push("enum variant count disagrees".into());
            }
            let found = matching_enums
                .into_iter()
                .flat_map(|sdk_enum| sdk_enum.variants.iter())
                .filter(|(name, observed)| name == raw_name && observed == value)
                .collect::<Vec<_>>();
            (
                found
                    .into_iter()
                    .map(|_| CanonicalIdentity::EnumVariant {
                        package: package.clone(),
                        enum_raw_name: enum_raw_name.clone(),
                        raw_name: raw_name.clone(),
                        value: *value,
                    })
                    .collect(),
                conflicts,
                raw_name.clone(),
            )
        }
    }
}

fn aggregates(snapshot: &SdkSnapshot) -> impl Iterator<Item = &crate::sdk_snapshot::SdkAggregate> {
    snapshot
        .packages
        .values()
        .flat_map(|package| package.classes.iter().chain(package.structs.iter()))
}

fn enums(snapshot: &SdkSnapshot) -> impl Iterator<Item = &crate::sdk_snapshot::SdkEnum> {
    snapshot
        .packages
        .values()
        .flat_map(|package| package.enums.iter())
}

fn raw_declarations(snapshot: &SdkSnapshot) -> Vec<(CanonicalIdentity, String, String)> {
    let mut declarations = BTreeMap::<CanonicalIdentity, (String, String)>::new();
    for package in snapshot.packages.values() {
        for aggregate in package.classes.iter().chain(package.structs.iter()) {
            let owner = aggregate.identity();
            declarations.insert(
                CanonicalIdentity::Aggregate {
                    identity: owner.clone(),
                },
                (aggregate.name.clone(), aggregate.cpp_name.clone()),
            );
            for property in &aggregate.properties {
                declarations.insert(
                    CanonicalIdentity::Property {
                        owner: owner.clone(),
                        raw_name: property.name.clone(),
                        offset: property.offset,
                    },
                    (property.name.clone(), sanitize_identifier(&property.name)),
                );
            }
            for function in &aggregate.functions {
                let function_identity = SdkFunctionIdentity {
                    owner: owner.clone(),
                    name: function.name.clone(),
                };
                declarations.insert(
                    CanonicalIdentity::Function {
                        identity: function_identity.clone(),
                    },
                    (function.name.clone(), sanitize_identifier(&function.name)),
                );
                for param in &function.params {
                    declarations.insert(
                        CanonicalIdentity::Parameter {
                            function: function_identity.clone(),
                            raw_name: param.property.name.clone(),
                            offset: param.property.offset,
                        },
                        (
                            param.property.name.clone(),
                            sanitize_identifier(&param.property.name),
                        ),
                    );
                }
            }
        }
        for sdk_enum in &package.enums {
            declarations.insert(
                CanonicalIdentity::Enum {
                    package: sdk_enum.package.clone(),
                    raw_name: sdk_enum.name.clone(),
                },
                (sdk_enum.name.clone(), sdk_enum.cpp_name.clone()),
            );
            for (name, value) in &sdk_enum.variants {
                declarations.insert(
                    CanonicalIdentity::EnumVariant {
                        package: sdk_enum.package.clone(),
                        enum_raw_name: sdk_enum.name.clone(),
                        raw_name: name.clone(),
                        value: *value,
                    },
                    (name.clone(), sanitize_identifier(name)),
                );
            }
        }
    }
    declarations
        .into_iter()
        .map(|(identity, (raw_name, rendered_symbol))| (identity, raw_name, rendered_symbol))
        .collect()
}

fn extends_target(snapshot: &SdkSnapshot, source: &AggregateIdentity) -> Option<AggregateIdentity> {
    snapshot
        .declaration_relationships
        .iter()
        .find(|relationship| {
            relationship.kind == SdkDeclarationRelationshipKind::Extends
                && relationship.source == SdkDeclarationIdentity::Aggregate(source.clone())
        })
        .and_then(|relationship| match &relationship.outcome {
            SdkDeclarationRelationshipOutcome::Resolved {
                target: SdkDeclarationIdentity::Aggregate(target),
            } => Some(target.clone()),
            _ => None,
        })
}

fn reject_symbol_collisions(
    snapshot: &SdkSnapshot,
    records: &mut [CanonicalAliasRecord],
    display: &mut BTreeMap<CanonicalIdentity, String>,
) {
    loop {
        let mut namespaces = BTreeMap::<String, BTreeMap<String, Vec<CanonicalIdentity>>>::new();
        for package in snapshot.packages.values() {
            for aggregate in package.classes.iter().chain(package.structs.iter()) {
                let identity = CanonicalIdentity::Aggregate {
                    identity: aggregate.identity(),
                };
                let symbol = display.get(&identity).map_or_else(
                    || aggregate.cpp_name.clone(),
                    |alias| aggregate_cpp_alias(aggregate, alias),
                );
                namespaces
                    .entry(format!("type:{}", aggregate.package))
                    .or_default()
                    .entry(symbol)
                    .or_default()
                    .push(identity.clone());
                for property in &aggregate.properties {
                    let identity = CanonicalIdentity::Property {
                        owner: aggregate.identity(),
                        raw_name: property.name.clone(),
                        offset: property.offset,
                    };
                    let symbol = display
                        .get(&identity)
                        .cloned()
                        .unwrap_or_else(|| sanitize_identifier(&property.name));
                    namespaces
                        .entry(format!("member:{}", aggregate.identity()))
                        .or_default()
                        .entry(symbol)
                        .or_default()
                        .push(identity);
                }
                for function in &aggregate.functions {
                    let function_identity = SdkFunctionIdentity {
                        owner: aggregate.identity(),
                        name: function.name.clone(),
                    };
                    let identity = CanonicalIdentity::Function {
                        identity: function_identity.clone(),
                    };
                    let symbol = display
                        .get(&identity)
                        .cloned()
                        .unwrap_or_else(|| sanitize_identifier(&function.name));
                    namespaces
                        .entry(format!("member:{}", aggregate.identity()))
                        .or_default()
                        .entry(symbol)
                        .or_default()
                        .push(identity);
                    for param in &function.params {
                        let identity = CanonicalIdentity::Parameter {
                            function: function_identity.clone(),
                            raw_name: param.property.name.clone(),
                            offset: param.property.offset,
                        };
                        let symbol = display
                            .get(&identity)
                            .cloned()
                            .unwrap_or_else(|| sanitize_identifier(&param.property.name));
                        namespaces
                            .entry(format!("parameter:{function_identity}"))
                            .or_default()
                            .entry(symbol)
                            .or_default()
                            .push(identity);
                    }
                }
            }
            for sdk_enum in &package.enums {
                let identity = CanonicalIdentity::Enum {
                    package: sdk_enum.package.clone(),
                    raw_name: sdk_enum.name.clone(),
                };
                let symbol = display
                    .get(&identity)
                    .map_or_else(|| sdk_enum.cpp_name.clone(), |alias| enum_cpp_alias(alias));
                namespaces
                    .entry(format!("type:{}", sdk_enum.package))
                    .or_default()
                    .entry(symbol)
                    .or_default()
                    .push(identity);
                for (name, value) in &sdk_enum.variants {
                    let identity = CanonicalIdentity::EnumVariant {
                        package: sdk_enum.package.clone(),
                        enum_raw_name: sdk_enum.name.clone(),
                        raw_name: name.clone(),
                        value: *value,
                    };
                    let symbol = display
                        .get(&identity)
                        .cloned()
                        .unwrap_or_else(|| sanitize_identifier(name));
                    namespaces
                        .entry(format!("variant:{}::{}", sdk_enum.package, sdk_enum.name))
                        .or_default()
                        .entry(symbol)
                        .or_default()
                        .push(identity);
                }
            }
        }
        let collisions = namespaces
            .values()
            .flat_map(BTreeMap::values)
            .filter(|identities| identities.len() > 1)
            .flatten()
            .filter(|identity| display.contains_key(*identity))
            .cloned()
            .collect::<BTreeSet<_>>();
        if collisions.is_empty() {
            break;
        }
        for identity in collisions {
            display.remove(&identity);
            if let Some(record) = records
                .iter_mut()
                .find(|record| record.identity.as_ref() == Some(&identity))
            {
                record.outcome = CanonicalAliasOutcome::Conflicting;
                record.canonical_alias = None;
                record.rejection_reason =
                    Some("canonical C++ symbol collides in its generated namespace".into());
            }
        }
    }
}

fn selector_target_key(selector: &CatalogSelector) -> String {
    match selector {
        CatalogSelector::Aggregate {
            package,
            owner_kind,
            raw_name,
            ..
        } => format!("aggregate:{package}:{owner_kind}:{raw_name}"),
        CatalogSelector::Enum {
            package, raw_name, ..
        } => format!("enum:{package}:{raw_name}"),
        CatalogSelector::Property {
            owner,
            raw_name,
            offset,
            ..
        } => format!("property:{owner:?}:{raw_name}:{offset}"),
        CatalogSelector::Function {
            owner, raw_name, ..
        } => format!("function:{owner:?}:{raw_name}"),
        CatalogSelector::Parameter {
            owner,
            function_raw_name,
            raw_name,
            offset,
            ..
        } => format!("parameter:{owner:?}:{function_raw_name}:{raw_name}:{offset}"),
        CatalogSelector::EnumVariant {
            package,
            enum_raw_name,
            raw_name,
            value,
            ..
        } => format!("variant:{package}:{enum_raw_name}:{raw_name}:{value}"),
    }
}

fn sanitize_identifier(value: &str) -> String {
    crate::sdk_dump::sanitize_identifier(value)
}

fn aggregate_cpp_alias(aggregate: &crate::sdk_snapshot::SdkAggregate, alias: &str) -> String {
    let raw = sanitize_identifier(&aggregate.name);
    let prefix = aggregate
        .cpp_name
        .strip_suffix(&raw)
        .filter(|prefix| !prefix.is_empty())
        .unwrap_or(match aggregate.kind {
            AggregateKind::Class => "U",
            AggregateKind::Struct => "F",
        });
    format!("{prefix}{}", sanitize_identifier(alias))
}

fn enum_cpp_alias(alias: &str) -> String {
    let alias = sanitize_identifier(alias);
    if alias.starts_with('E') && alias.len() > 1 {
        alias
    } else {
        format!("E{alias}")
    }
}

fn rewrite_cpp_type(value: &str, replacements: &BTreeMap<String, String>) -> String {
    let mut output = String::with_capacity(value.len());
    let mut token = String::new();
    let flush = |output: &mut String, token: &mut String| {
        if !token.is_empty() {
            output.push_str(replacements.get(token).unwrap_or(token));
            token.clear();
        }
    };
    for character in value.chars() {
        if character == '_' || character.is_ascii_alphanumeric() {
            token.push(character);
        } else {
            flush(&mut output, &mut token);
            output.push(character);
        }
    }
    flush(&mut output, &mut token);
    output
}

fn cpp_type_contains_token(value: &str, expected: &str) -> bool {
    value
        .split(|character: char| character != '_' && !character.is_ascii_alphanumeric())
        .any(|token| token == expected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sdk_snapshot::{
        CaptureInput, CapturedRegistries, SdkAggregate, SdkAuthorityModel,
        SdkDeclarationRelationship, SdkEnum, SdkFunction, SdkPackage, SdkParam, SdkProperty,
        SdkProvenance,
    };

    fn aggregate(name: &str, cpp_name: &str, size: u32) -> SdkAggregate {
        SdkAggregate {
            kind: AggregateKind::Class,
            metaclass: "Class".into(),
            package: "Engine".into(),
            name: name.into(),
            cpp_name: cpp_name.into(),
            super_cpp_name: None,
            super_size: 0,
            size,
            alignment: 1,
            properties: Vec::new(),
            functions: Vec::new(),
        }
    }

    fn snapshot() -> SdkSnapshot {
        let module = aggregate("ParticleModule", "UParticleModule", 56);
        let mut parent = aggregate("*70bcf80b27", "U_70bcf80b27", 64);
        parent.super_cpp_name = Some(module.cpp_name.clone());
        parent.super_size = module.size;
        parent.properties.push(SdkProperty {
            name: "_raw_member".into(),
            property_class: "ObjectProperty".into(),
            cpp_type: "U_70bcf80b27*".into(),
            offset: 56,
            element_size: 8,
            array_dim: 1,
            size: 8,
            flags: 1,
            bool_mask: None,
            normalized_type: Default::default(),
        });
        parent.functions.push(SdkFunction {
            name: "_raw_function".into(),
            flags: 0x2000,
            params: vec![
                SdkParam {
                    property: SdkProperty {
                        name: "_raw_parameter".into(),
                        property_class: "ObjectProperty".into(),
                        cpp_type: "U_70bcf80b27*".into(),
                        offset: 0,
                        element_size: 8,
                        array_dim: 1,
                        size: 8,
                        flags: 0x80,
                        bool_mask: None,
                        normalized_type: Default::default(),
                    },
                },
                SdkParam {
                    property: SdkProperty {
                        name: "ReturnValue".into(),
                        property_class: "ObjectProperty".into(),
                        cpp_type: "U_70bcf80b27*".into(),
                        offset: 8,
                        element_size: 8,
                        array_dim: 1,
                        size: 8,
                        flags: 0x480,
                        bool_mask: None,
                        normalized_type: Default::default(),
                    },
                },
            ],
        });
        parent.functions.push(SdkFunction {
            name: "OtherFunction".into(),
            flags: 0,
            params: vec![SdkParam {
                property: SdkProperty {
                    name: "_different_parameter".into(),
                    property_class: "IntProperty".into(),
                    cpp_type: "int32_t".into(),
                    offset: 0,
                    element_size: 4,
                    array_dim: 1,
                    size: 4,
                    flags: 0x80,
                    bool_mask: None,
                    normalized_type: Default::default(),
                },
            }],
        });
        let mut child = aggregate("ParticleModuleOrbit", "UParticleModuleOrbit", 336);
        child.super_cpp_name = Some(parent.cpp_name.clone());
        child.super_size = parent.size;
        child.properties.push(SdkProperty {
            name: "_raw_modules".into(),
            property_class: "ArrayProperty".into(),
            cpp_type: "TArray<U_70bcf80b27*>".into(),
            offset: 64,
            element_size: 16,
            array_dim: 1,
            size: 16,
            flags: 1,
            bool_mask: None,
            normalized_type: Default::default(),
        });
        let package = SdkPackage {
            classes: vec![module.clone(), parent.clone(), child.clone()],
            ..Default::default()
        };
        let relationships = vec![
            SdkDeclarationRelationship::resolved(
                SdkDeclarationRelationshipKind::Extends,
                SdkDeclarationIdentity::Aggregate(parent.identity()),
                SdkDeclarationIdentity::Aggregate(module.identity()),
            ),
            SdkDeclarationRelationship::resolved(
                SdkDeclarationRelationshipKind::Extends,
                SdkDeclarationIdentity::Aggregate(child.identity()),
                SdkDeclarationIdentity::Aggregate(parent.identity()),
            ),
        ];
        SdkSnapshot {
            provenance: SdkProvenance {
                build: BuildIdentity {
                    game_version: "fixture".into(),
                    module: crate::engine::ModuleIdentity {
                        timestamp: 1,
                        image_size: 2,
                    },
                },
                capture_id: CaptureId::new("canonical-fixture").unwrap(),
            },
            packages: BTreeMap::from([("Engine".into(), package)]),
            declaration_relationships: relationships,
            ..Default::default()
        }
    }

    fn catalog(size: u32, alias: &str) -> String {
        format!(
            r#"
schema_version = 2
catalog_version = "fixture-v1"
engine = "TslGame"

[[scopes]]
module_timestamp = 1
module_image_size = 2

[[aliases]]
id = "orbit-base"
canonical_alias = "{alias}"
evidence = ["reviewed exact inheritance and layout"]

[aliases.selector]
kind = "aggregate"
package = "Engine"
owner_kind = "class"
raw_name = "*70bcf80b27"
metaclass = "Class"
size = {size}
alignment = 1

[aliases.selector.immediate_super]
package = "Engine"
owner_kind = "class"
raw_name = "ParticleModule"

[aliases.selector.required_child]
package = "Engine"
owner_kind = "class"
raw_name = "ParticleModuleOrbit"
"#
        )
    }

    fn member_catalog() -> String {
        r#"
schema_version = 2
catalog_version = "fixture-members-v1"
engine = "TslGame"

[[scopes]]
module_timestamp = 1
module_image_size = 2

[[aliases]]
id = "orbit-base"
canonical_alias = "ParticleModuleOrbitBase"
evidence = ["reviewed exact inheritance and layout"]
[aliases.selector]
kind = "aggregate"
package = "Engine"
owner_kind = "class"
raw_name = "*70bcf80b27"
metaclass = "Class"
size = 64
alignment = 1
[aliases.selector.immediate_super]
package = "Engine"
owner_kind = "class"
raw_name = "ParticleModule"
[aliases.selector.required_child]
package = "Engine"
owner_kind = "class"
raw_name = "ParticleModuleOrbit"

[[aliases]]
id = "member"
canonical_alias = "OrbitOwner"
evidence = ["exact directly declaring owner and complete property fingerprint"]
[aliases.selector]
kind = "property"
raw_name = "_raw_member"
offset = 56
size = 8
array_dim = 1
cpp_type = "U_70bcf80b27*"
property_class = "ObjectProperty"
flags = 1
[aliases.selector.owner]
package = "Engine"
owner_kind = "class"
raw_name = "*70bcf80b27"

[[aliases]]
id = "function"
canonical_alias = "ApplyOrbit"
evidence = ["exact owner, flags, and complete parameter fingerprint"]
[aliases.selector]
kind = "function"
raw_name = "_raw_function"
flags = 8192
params = [
  { raw_name = "_raw_parameter", property_class = "ObjectProperty", cpp_type = "U_70bcf80b27*", offset = 0, size = 8, flags = 128 },
  { raw_name = "ReturnValue", property_class = "ObjectProperty", cpp_type = "U_70bcf80b27*", offset = 8, size = 8, flags = 1152 },
]
[aliases.selector.owner]
package = "Engine"
owner_kind = "class"
raw_name = "*70bcf80b27"

[[aliases]]
id = "parameter"
canonical_alias = "Module"
evidence = ["exact function owner and parameter layout fingerprint"]
[aliases.selector]
kind = "parameter"
function_raw_name = "_raw_function"
raw_name = "_raw_parameter"
offset = 0
size = 8
cpp_type = "U_70bcf80b27*"
property_class = "ObjectProperty"
flags = 128
[aliases.selector.owner]
package = "Engine"
owner_kind = "class"
raw_name = "*70bcf80b27"

[[aliases]]
id = "other-parameter"
canonical_alias = "Module"
evidence = ["same display alias is valid only in a different exact function namespace"]
[aliases.selector]
kind = "parameter"
function_raw_name = "OtherFunction"
raw_name = "_different_parameter"
offset = 0
size = 4
cpp_type = "int32_t"
property_class = "IntProperty"
flags = 128
[aliases.selector.owner]
package = "Engine"
owner_kind = "class"
raw_name = "*70bcf80b27"
"#
        .into()
    }

    fn enum_catalog() -> String {
        r#"
schema_version = 2
catalog_version = "fixture-enum-v1"
engine = "TslGame"

[[scopes]]
module_timestamp = 1
module_image_size = 2

[[aliases]]
id = "orbit-mode"
canonical_alias = "OrbitMode"
evidence = ["exact enum identity and complete numeric fingerprint"]
[aliases.selector]
kind = "enum"
package = "Engine"
raw_name = "*5f31a9"
entry_count = 2
variants = [
  { raw_name = "_raw_local", value = 0 },
  { raw_name = "_raw_world", value = 1 },
]
uses = [
  { owner = { package = "Engine", owner_kind = "class", raw_name = "*70bcf80b27" }, property_raw_name = "_raw_mode", property_class = "EnumProperty", offset = 64, size = 1, cpp_type = "E_5f31a9" },
]

[[aliases]]
id = "orbit-mode-local"
canonical_alias = "LocalSpace"
evidence = ["exact owning enum, raw spelling, numeric value, and entry count"]
[aliases.selector]
kind = "enum_variant"
package = "Engine"
enum_raw_name = "*5f31a9"
raw_name = "_raw_local"
value = 0
entry_count = 2
"#
        .into()
    }

    #[test]
    fn particle_orbit_parent_alias_requires_exact_structure_and_rewrites_references() {
        let snapshot = snapshot();
        let catalog =
            ValidatedCanonicalCatalog::parse(&catalog(64, "ParticleModuleOrbitBase")).unwrap();
        let resolved = catalog.resolve(&snapshot).unwrap();

        assert_eq!(
            resolved.overlay.records[0].outcome,
            CanonicalAliasOutcome::Unique
        );
        let canonical = resolved.materialize(&snapshot);
        let classes = &canonical.packages["Engine"].classes;
        let parent = classes
            .iter()
            .find(|aggregate| aggregate.name == "*70bcf80b27")
            .unwrap();
        let child = classes
            .iter()
            .find(|aggregate| aggregate.name == "ParticleModuleOrbit")
            .unwrap();
        assert_eq!(parent.cpp_name, "UParticleModuleOrbitBase");
        assert_eq!(
            child.super_cpp_name.as_deref(),
            Some("UParticleModuleOrbitBase")
        );
        assert_eq!(
            snapshot.packages["Engine"].classes[1].cpp_name,
            "U_70bcf80b27"
        );
    }

    #[test]
    fn canonical_cpp_keeps_raw_comments_and_uses_one_symbol_for_inheritance() {
        let snapshot = snapshot();
        let catalog =
            ValidatedCanonicalCatalog::parse(&catalog(64, "ParticleModuleOrbitBase")).unwrap();
        let resolved = catalog.resolve(&snapshot).unwrap();
        let root = std::env::temp_dir().join(format!(
            "dumper_canonical_render_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        crate::sdk_dump::emit_canonical_snapshot(&snapshot, &resolved, &root).unwrap();
        let header = std::fs::read_to_string(root.join("Engine_classes.h")).unwrap();

        assert!(header.contains("struct UParticleModuleOrbitBase : UParticleModule"));
        assert!(header.contains("struct UParticleModuleOrbit : UParticleModuleOrbitBase"));
        assert!(header.contains("TArray<UParticleModuleOrbitBase*> _raw_modules"));
        assert!(header.contains("// Raw reflected name: *70bcf80b27"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn member_function_and_parameter_aliases_are_owner_exact_and_auditable() {
        let mut snapshot = snapshot();
        let mut other = aggregate("OtherOwner", "UOtherOwner", 64);
        other.properties = snapshot.packages["Engine"].classes[1].properties.clone();
        snapshot
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes
            .push(other);
        let catalog = ValidatedCanonicalCatalog::parse(&member_catalog()).unwrap();
        let resolved = catalog.resolve(&snapshot).unwrap();
        assert!(
            resolved
                .overlay
                .records
                .iter()
                .all(|record| record.outcome == CanonicalAliasOutcome::Unique)
        );
        let canonical = resolved.materialize(&snapshot);
        let selected = canonical.packages["Engine"]
            .classes
            .iter()
            .find(|aggregate| aggregate.name == "*70bcf80b27")
            .unwrap();
        let other = canonical.packages["Engine"]
            .classes
            .iter()
            .find(|aggregate| aggregate.name == "OtherOwner")
            .unwrap();
        assert_eq!(selected.properties[0].name, "OrbitOwner");
        assert_eq!(other.properties[0].name, "_raw_member");
        assert_eq!(selected.functions[0].name, "ApplyOrbit");
        assert_eq!(selected.functions[0].params[0].property.name, "Module");

        let mut property_class_drifted = snapshot.clone();
        property_class_drifted
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes[1]
            .properties[0]
            .property_class = "WeakObjectProperty".into();
        let drifted = catalog.resolve(&property_class_drifted).unwrap();
        assert_eq!(
            drifted
                .overlay
                .records
                .iter()
                .find(|record| record.catalog_entry_id == "member")
                .unwrap()
                .outcome,
            CanonicalAliasOutcome::Conflicting
        );

        let mut parameter_class_drifted = snapshot.clone();
        parameter_class_drifted
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes[1]
            .functions[0]
            .params[0]
            .property
            .property_class = "WeakObjectProperty".into();
        let drifted = catalog.resolve(&parameter_class_drifted).unwrap();
        for entry_id in ["function", "parameter"] {
            assert_eq!(
                drifted
                    .overlay
                    .records
                    .iter()
                    .find(|record| record.catalog_entry_id == entry_id)
                    .unwrap()
                    .outcome,
                CanonicalAliasOutcome::Conflicting
            );
        }

        let root = std::env::temp_dir().join(format!(
            "dumper_canonical_members_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        crate::sdk_dump::emit_canonical_snapshot(&snapshot, &resolved, &root).unwrap();
        let header = std::fs::read_to_string(root.join("Engine_classes.h")).unwrap();
        assert!(header.contains("// Raw reflected name: _raw_member"));
        assert!(header.contains("// Raw reflected name: _raw_function"));
        assert!(header.contains("// Raw reflected parameter name: _raw_parameter -> Module"));
        assert!(header.contains(
            "static UParticleModuleOrbitBase* ApplyOrbit(UParticleModuleOrbitBase* Module)"
        ));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn enum_and_variant_aliases_require_exact_numeric_structure() {
        let mut snapshot = snapshot();
        snapshot.packages.get_mut("Engine").unwrap().classes[1]
            .properties
            .push(SdkProperty {
                name: "_raw_mode".into(),
                property_class: "EnumProperty".into(),
                cpp_type: "E_5f31a9".into(),
                offset: 64,
                element_size: 1,
                array_dim: 1,
                size: 1,
                flags: 1,
                bool_mask: None,
                normalized_type: Default::default(),
            });
        snapshot
            .packages
            .get_mut("Engine")
            .unwrap()
            .enums
            .push(SdkEnum {
                package: "Engine".into(),
                name: "*5f31a9".into(),
                cpp_name: "E_5f31a9".into(),
                variants: vec![("_raw_local".into(), 0), ("_raw_world".into(), 1)],
            });
        let catalog = ValidatedCanonicalCatalog::parse(&enum_catalog()).unwrap();
        let resolved = catalog.resolve(&snapshot).unwrap();
        assert!(
            resolved
                .overlay
                .records
                .iter()
                .all(|record| record.outcome == CanonicalAliasOutcome::Unique)
        );
        let canonical = resolved.materialize(&snapshot);
        let sdk_enum = &canonical.packages["Engine"].enums[0];
        assert_eq!(sdk_enum.name, "*5f31a9");
        assert_eq!(sdk_enum.cpp_name, "EOrbitMode");
        assert_eq!(sdk_enum.variants[0], ("LocalSpace".into(), 0));
        let use_owner = canonical.packages["Engine"]
            .classes
            .iter()
            .find(|aggregate| aggregate.name == "*70bcf80b27")
            .unwrap();
        assert_eq!(use_owner.properties[1].cpp_type, "EOrbitMode");

        let mut drifted = snapshot.clone();
        drifted.packages.get_mut("Engine").unwrap().enums[0].variants[0].1 = 7;
        let resolved = catalog.resolve(&drifted).unwrap();
        assert_eq!(
            resolved
                .overlay
                .records
                .iter()
                .find(|record| record.catalog_entry_id == "orbit-mode")
                .unwrap()
                .outcome,
            CanonicalAliasOutcome::Conflicting
        );
        assert_eq!(
            resolved
                .overlay
                .records
                .iter()
                .find(|record| record.catalog_entry_id == "orbit-mode-local")
                .unwrap()
                .outcome,
            CanonicalAliasOutcome::Missing
        );
        assert!(resolved.display_symbols.is_empty());

        let mut use_site_drifted = snapshot;
        use_site_drifted.packages.get_mut("Engine").unwrap().classes[1].properties[1].cpp_type =
            "EOtherMode".into();
        let resolved = catalog.resolve(&use_site_drifted).unwrap();
        assert_eq!(
            resolved
                .overlay
                .records
                .iter()
                .find(|record| record.catalog_entry_id == "orbit-mode")
                .unwrap()
                .outcome,
            CanonicalAliasOutcome::Conflicting
        );

        let mut use_site_size_drifted = use_site_drifted;
        use_site_size_drifted
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes[1]
            .properties[1]
            .cpp_type = "E_5f31a9".into();
        use_site_size_drifted
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes[1]
            .properties[1]
            .size = 2;
        let resolved = catalog.resolve(&use_site_size_drifted).unwrap();
        assert_eq!(
            resolved
                .overlay
                .records
                .iter()
                .find(|record| record.catalog_entry_id == "orbit-mode")
                .unwrap()
                .outcome,
            CanonicalAliasOutcome::Conflicting
        );
    }

    #[test]
    fn structural_disagreement_is_conflicting_and_keeps_the_raw_symbol() {
        let snapshot = snapshot();
        let catalog =
            ValidatedCanonicalCatalog::parse(&catalog(65, "ParticleModuleOrbitBase")).unwrap();
        let resolved = catalog.resolve(&snapshot).unwrap();

        assert_eq!(
            resolved.overlay.records[0].outcome,
            CanonicalAliasOutcome::Conflicting
        );
        assert!(resolved.display_symbols.is_empty());
    }

    #[test]
    fn aggregate_alias_rejects_each_independent_identity_and_inheritance_anchor() {
        let catalog =
            ValidatedCanonicalCatalog::parse(&catalog(64, "ParticleModuleOrbitBase")).unwrap();

        let mut wrong_child_package = snapshot();
        wrong_child_package
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes[2]
            .package = "Other".into();
        if let SdkDeclarationIdentity::Aggregate(source) =
            &mut wrong_child_package.declaration_relationships[1].source
        {
            source.package = "Other".into();
        }

        let mut wrong_parent_kind = snapshot();
        wrong_parent_kind
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes[1]
            .kind = AggregateKind::Struct;

        let mut wrong_super_chain = snapshot();
        if let SdkDeclarationRelationshipOutcome::Resolved {
            target: SdkDeclarationIdentity::Aggregate(target),
        } = &mut wrong_super_chain.declaration_relationships[0].outcome
        {
            target.owner = "WrongSuper".into();
        }

        let mut wrong_size = snapshot();
        wrong_size.packages.get_mut("Engine").unwrap().classes[1].size = 65;

        let mut multiple = snapshot();
        let duplicate = multiple.packages["Engine"].classes[1].clone();
        multiple
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes
            .push(duplicate);

        for (label, candidate) in [
            ("wrong child package", wrong_child_package),
            ("wrong parent kind", wrong_parent_kind),
            ("wrong super chain", wrong_super_chain),
            ("wrong size", wrong_size),
            ("multiple parents", multiple),
        ] {
            let resolved = catalog.resolve(&candidate).unwrap();
            assert_ne!(
                resolved.overlay.records[0].outcome,
                CanonicalAliasOutcome::Unique,
                "{label}"
            );
            assert!(resolved.display_symbols.is_empty(), "{label}");
            assert!(
                candidate
                    .packages
                    .values()
                    .flat_map(|package| package.classes.iter().chain(package.structs.iter()))
                    .filter(|aggregate| aggregate.name == "*70bcf80b27")
                    .all(|aggregate| aggregate.cpp_name == "U_70bcf80b27")
            );
        }
    }

    #[test]
    fn canonical_collision_is_rejected_deterministically() {
        let mut snapshot = snapshot();
        snapshot
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes
            .push(aggregate(
                "ParticleModuleOrbitBase",
                "UParticleModuleOrbitBase",
                64,
            ));
        let catalog =
            ValidatedCanonicalCatalog::parse(&catalog(64, "ParticleModuleOrbitBase")).unwrap();
        let resolved = catalog.resolve(&snapshot).unwrap();

        assert_eq!(
            resolved.overlay.records[0].outcome,
            CanonicalAliasOutcome::Conflicting
        );
        assert!(resolved.display_symbols.is_empty());
    }

    #[test]
    fn duplicate_exact_snapshot_identity_is_ambiguous_and_never_aliased() {
        let mut snapshot = snapshot();
        let duplicate = snapshot.packages["Engine"].classes[1].clone();
        snapshot
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes
            .push(duplicate);
        let catalog =
            ValidatedCanonicalCatalog::parse(&catalog(64, "ParticleModuleOrbitBase")).unwrap();
        let resolved = catalog.resolve(&snapshot).unwrap();

        assert_eq!(
            resolved.overlay.records[0].outcome,
            CanonicalAliasOutcome::Ambiguous
        );
        assert!(resolved.display_symbols.is_empty());
    }

    #[test]
    fn canonical_collisions_are_rejected_in_every_generated_symbol_namespace() {
        let member_catalog = ValidatedCanonicalCatalog::parse(&member_catalog()).unwrap();

        let mut property_collision = snapshot();
        property_collision
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes[1]
            .properties
            .push(SdkProperty {
                name: "OrbitOwner".into(),
                property_class: "IntProperty".into(),
                cpp_type: "int32_t".into(),
                offset: 80,
                element_size: 4,
                array_dim: 1,
                size: 4,
                flags: 0,
                bool_mask: None,
                normalized_type: Default::default(),
            });
        let resolved = member_catalog.resolve(&property_collision).unwrap();
        assert_eq!(
            resolved
                .overlay
                .records
                .iter()
                .find(|record| record.catalog_entry_id == "member")
                .unwrap()
                .outcome,
            CanonicalAliasOutcome::Conflicting
        );
        let canonical = resolved.materialize(&property_collision);
        assert_eq!(
            canonical.packages["Engine"]
                .classes
                .iter()
                .find(|aggregate| aggregate.name == "*70bcf80b27")
                .unwrap()
                .properties[0]
                .name,
            "_raw_member"
        );

        let mut function_collision = snapshot();
        function_collision
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes[1]
            .properties
            .push(SdkProperty {
                name: "ApplyOrbit".into(),
                property_class: "IntProperty".into(),
                cpp_type: "int32_t".into(),
                offset: 80,
                element_size: 4,
                array_dim: 1,
                size: 4,
                flags: 0,
                bool_mask: None,
                normalized_type: Default::default(),
            });
        let resolved = member_catalog.resolve(&function_collision).unwrap();
        assert_eq!(
            resolved
                .overlay
                .records
                .iter()
                .find(|record| record.catalog_entry_id == "function")
                .unwrap()
                .outcome,
            CanonicalAliasOutcome::Conflicting
        );
        let canonical = resolved.materialize(&function_collision);
        assert_eq!(
            canonical.packages["Engine"]
                .classes
                .iter()
                .find(|aggregate| aggregate.name == "*70bcf80b27")
                .unwrap()
                .functions[0]
                .name,
            "_raw_function"
        );

        let mut parameter_collision = snapshot();
        parameter_collision
            .packages
            .get_mut("Engine")
            .unwrap()
            .classes[1]
            .functions[0]
            .params
            .push(SdkParam {
                property: SdkProperty {
                    name: "Module".into(),
                    property_class: "IntProperty".into(),
                    cpp_type: "int32_t".into(),
                    offset: 8,
                    element_size: 4,
                    array_dim: 1,
                    size: 4,
                    flags: 0x80,
                    bool_mask: None,
                    normalized_type: Default::default(),
                },
            });
        let resolved = member_catalog.resolve(&parameter_collision).unwrap();
        assert_eq!(
            resolved
                .overlay
                .records
                .iter()
                .find(|record| record.catalog_entry_id == "parameter")
                .unwrap()
                .outcome,
            CanonicalAliasOutcome::Conflicting
        );

        let canonical = resolved.materialize(&parameter_collision);
        assert_eq!(
            canonical.packages["Engine"]
                .classes
                .iter()
                .find(|aggregate| aggregate.name == "*70bcf80b27")
                .unwrap()
                .functions[0]
                .params[0]
                .property
                .name,
            "_raw_parameter"
        );

        let mut enum_snapshot = snapshot();
        enum_snapshot.packages.get_mut("Engine").unwrap().classes[1]
            .properties
            .push(SdkProperty {
                name: "_raw_mode".into(),
                property_class: "EnumProperty".into(),
                cpp_type: "E_5f31a9".into(),
                offset: 64,
                element_size: 1,
                array_dim: 1,
                size: 1,
                flags: 1,
                bool_mask: None,
                normalized_type: Default::default(),
            });
        enum_snapshot
            .packages
            .get_mut("Engine")
            .unwrap()
            .enums
            .push(SdkEnum {
                package: "Engine".into(),
                name: "*5f31a9".into(),
                cpp_name: "E_5f31a9".into(),
                variants: vec![("_raw_local".into(), 0), ("_raw_world".into(), 1)],
            });
        enum_snapshot
            .packages
            .get_mut("Engine")
            .unwrap()
            .structs
            .push(aggregate("OrbitMode", "EOrbitMode", 1));
        let enum_names_catalog = ValidatedCanonicalCatalog::parse(&enum_catalog()).unwrap();
        let resolved = enum_names_catalog.resolve(&enum_snapshot).unwrap();
        assert_eq!(
            resolved
                .overlay
                .records
                .iter()
                .find(|record| record.catalog_entry_id == "orbit-mode")
                .unwrap()
                .outcome,
            CanonicalAliasOutcome::Conflicting
        );

        assert_eq!(
            resolved.materialize(&enum_snapshot).packages["Engine"].enums[0].cpp_name,
            "E_5f31a9"
        );

        enum_snapshot
            .packages
            .get_mut("Engine")
            .unwrap()
            .structs
            .clear();
        enum_snapshot.packages.get_mut("Engine").unwrap().enums[0].variants[1].0 =
            "LocalSpace".into();
        let variant_catalog = ValidatedCanonicalCatalog::parse(
            &enum_catalog().replace("_raw_world\", value = 1", "LocalSpace\", value = 1"),
        )
        .unwrap();
        let resolved = variant_catalog.resolve(&enum_snapshot).unwrap();
        assert_eq!(
            resolved
                .overlay
                .records
                .iter()
                .find(|record| record.catalog_entry_id == "orbit-mode-local")
                .unwrap()
                .outcome,
            CanonicalAliasOutcome::Conflicting
        );
        assert_eq!(
            resolved.materialize(&enum_snapshot).packages["Engine"].enums[0].variants[0].0,
            "_raw_local"
        );
    }

    #[test]
    fn catalog_entry_order_does_not_change_overlay_or_canonical_tree() {
        let snapshot = snapshot();
        let catalog = ValidatedCanonicalCatalog::parse(&member_catalog()).unwrap();
        let mut reversed = catalog.0.clone();
        reversed.aliases.reverse();
        let reversed = ValidatedCanonicalCatalog(reversed);
        let first = catalog.resolve(&snapshot).unwrap();
        let second = reversed.resolve(&snapshot).unwrap();
        assert_eq!(
            serde_json::to_vec_pretty(&first.overlay).unwrap(),
            serde_json::to_vec_pretty(&second.overlay).unwrap()
        );
        let overlay = serde_json::to_value(&first.overlay).unwrap();
        assert_eq!(overlay["schema_version"], 2);
        assert_eq!(overlay["records"][0]["selector"]["kind"], "function");
        assert_eq!(
            overlay["records"][0]["selector"]["owner"]["raw_name"],
            "*70bcf80b27"
        );

        let root = std::env::temp_dir().join(format!(
            "dumper_canonical_order_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let first_root = root.join("first");
        let second_root = root.join("second");
        crate::sdk_dump::emit_canonical_snapshot(&snapshot, &first, &first_root).unwrap();
        crate::sdk_dump::emit_canonical_snapshot(&snapshot, &second, &second_root).unwrap();
        assert_eq!(
            std::fs::read(first_root.join("Engine_classes.h")).unwrap(),
            std::fs::read(second_root.join("Engine_classes.h")).unwrap()
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn duplicate_cpp_spellings_rewrite_only_exact_typed_references() {
        let mut snapshot = snapshot();
        let first_identity = AggregateIdentity {
            package: "First".into(),
            owner_kind: AggregateKind::Class,
            owner: "*hash1".into(),
        };
        let second_identity = AggregateIdentity {
            package: "Second".into(),
            owner_kind: AggregateKind::Class,
            owner: "*hash2".into(),
        };
        let referenced_property = |name: &str, target: AggregateIdentity| SdkProperty {
            name: name.into(),
            property_class: "ObjectProperty".into(),
            cpp_type: "UDuplicate*".into(),
            offset: 0,
            element_size: 8,
            array_dim: 1,
            size: 8,
            flags: 1,
            bool_mask: None,
            normalized_type: crate::sdk_snapshot::NormalizedType {
                boundary: crate::sdk_snapshot::BoundaryKind::UObjectReference,
                target: Some(target),
            },
        };
        let mut first = aggregate("*hash1", "UDuplicate", 8);
        first.package = "First".into();
        first.properties = vec![referenced_property("FirstRef", first_identity.clone())];
        let mut second = aggregate("*hash2", "UDuplicate", 8);
        second.package = "Second".into();
        second.properties = vec![referenced_property("SecondRef", second_identity)];
        snapshot.packages.insert(
            "First".into(),
            SdkPackage {
                classes: vec![first],
                ..Default::default()
            },
        );
        snapshot.packages.insert(
            "Second".into(),
            SdkPackage {
                classes: vec![second],
                ..Default::default()
            },
        );
        let catalog = ValidatedCanonicalCatalog::parse(
            r#"
schema_version = 2
catalog_version = "duplicate-cpp-fixture"
engine = "TslGame"
[[scopes]]
module_timestamp = 1
module_image_size = 2
[[aliases]]
id = "first-readable"
canonical_alias = "Readable"
evidence = ["exact package and aggregate identity"]
[aliases.selector]
kind = "aggregate"
package = "First"
owner_kind = "class"
raw_name = "*hash1"
metaclass = "Class"
size = 8
alignment = 1
"#,
        )
        .unwrap();
        let canonical = catalog.resolve(&snapshot).unwrap().materialize(&snapshot);
        assert_eq!(canonical.packages["First"].classes[0].cpp_name, "UReadable");
        assert_eq!(
            canonical.packages["First"].classes[0].properties[0].cpp_type,
            "UReadable*"
        );
        assert_eq!(
            canonical.packages["Second"].classes[0].properties[0].cpp_type,
            "UDuplicate*"
        );
    }

    #[test]
    fn declarations_without_catalog_entries_have_explicit_raw_fallback_records() {
        let snapshot = snapshot();
        let original = snapshot.clone();
        let catalog = ValidatedCanonicalCatalog::empty_for(&snapshot);
        let resolved = catalog.resolve(&snapshot).unwrap();
        let overlay = serde_json::to_value(&resolved.overlay).unwrap();
        let fallbacks = overlay["raw_fallbacks"].as_array().unwrap();
        assert!(!fallbacks.is_empty());
        assert!(fallbacks.iter().any(|record| {
            record["identity"]["kind"] == "property"
                && record["raw_name"] == "_raw_member"
                && record["rendered_symbol"] == "_raw_member"
        }));
        assert!(resolved.display_symbols.is_empty());
        let canonical = resolved.materialize(&snapshot);
        assert_eq!(snapshot, original);
        assert!(
            canonical.packages["Engine"]
                .classes
                .iter()
                .any(|aggregate| aggregate.cpp_name == "U_70bcf80b27")
        );
    }

    #[test]
    fn reviewed_catalog_is_closed_and_exact_build_scoped() {
        let reviewed = ValidatedCanonicalCatalog::load_reviewed().unwrap();
        let snapshot = snapshot();
        let error = reviewed.resolve(&snapshot).unwrap_err();
        assert!(format!("{error:#}").contains("stale or incompatible"));

        let malformed = catalog(64, "Alias") + "\nunknown_field = 1\n";
        assert!(ValidatedCanonicalCatalog::parse(&malformed).is_err());

        let unsupported_schema =
            catalog(64, "Alias").replacen("schema_version = 2", "schema_version = 99", 1);
        assert!(ValidatedCanonicalCatalog::parse(&unsupported_schema).is_err());

        let contradictory_enum = enum_catalog().replacen("entry_count = 2", "entry_count = 3", 1);
        let error = ValidatedCanonicalCatalog::parse(&contradictory_enum).unwrap_err();
        assert!(format!("{error:#}").contains("entry count"));

        let empty_enum_uses = enum_catalog().replace(
            "uses = [\n  { owner = { package = \"Engine\", owner_kind = \"class\", raw_name = \"*70bcf80b27\" }, property_raw_name = \"_raw_mode\", property_class = \"EnumProperty\", offset = 64, size = 1, cpp_type = \"E_5f31a9\" },\n]",
            "uses = []",
        );
        let error = ValidatedCanonicalCatalog::parse(&empty_enum_uses).unwrap_err();
        assert!(format!("{error:#}").contains("use-site"));

        let duplicate_selector = catalog(64, "Alias")
            + r#"
[[aliases]]
id = "duplicate-target"
canonical_alias = "OtherAlias"
evidence = ["independent review"]
[aliases.selector]
kind = "aggregate"
package = "Engine"
owner_kind = "class"
raw_name = "*70bcf80b27"
metaclass = "Class"
size = 64
alignment = 1
"#;
        let error = ValidatedCanonicalCatalog::parse(&duplicate_selector).unwrap_err();
        assert!(format!("{error:#}").contains("duplicate Canonical Name Catalog selector"));

        let missing = std::env::temp_dir().join(format!(
            "dumper_missing_canonical_catalog_{}_{}.toml",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let error = ValidatedCanonicalCatalog::load(&missing).unwrap_err();
        assert!(format!("{error:#}").contains("read required Canonical Name Catalog"));
    }

    #[test]
    fn pinned_overlay_loader_requires_exact_schema_catalog_build_capture_and_sibling_binding() {
        let binding = crate::pinned_sdk::reviewed_index_authority_binding();
        let provenance = SdkProvenance {
            build: BuildIdentity {
                game_version: "build-pinned-6A91588E".into(),
                module: crate::engine::ModuleIdentity {
                    timestamp: binding.module.timestamp,
                    image_size: binding.module.image_size,
                },
            },
            capture_id: CaptureId::new("pinned-overlay-fixture").unwrap(),
        };
        let owner = SdkAggregate {
            kind: AggregateKind::Class,
            metaclass: "Class".into(),
            package: "Game".into(),
            name: "Owner".into(),
            cpp_name: "UOwner".into(),
            super_cpp_name: None,
            super_size: 0,
            size: 0x40,
            alignment: 8,
            properties: vec![SdkProperty {
                name: "RawValue".into(),
                property_class: "IntProperty".into(),
                cpp_type: "int32_t".into(),
                offset: 0x20,
                element_size: 4,
                array_dim: 1,
                size: 4,
                flags: 0,
                bool_mask: None,
                normalized_type: Default::default(),
            }],
            functions: Vec::new(),
        };
        let mut snapshot = SdkSnapshot::capture(CaptureInput {
            provenance: provenance.clone(),
            packages: BTreeMap::from([(
                "Game".into(),
                SdkPackage {
                    classes: vec![owner],
                    ..Default::default()
                },
            )]),
            bootstrap_discoveries: Vec::new(),
            runtime_discoveries: Vec::new(),
            registries: CapturedRegistries::default(),
        })
        .snapshot;
        snapshot.authority_model = SdkAuthorityModel::ReviewedBuildPinned {
            binding: binding.clone(),
        };
        let identity = CanonicalIdentity::Property {
            owner: AggregateIdentity {
                package: "Game".into(),
                owner_kind: AggregateKind::Class,
                owner: "Owner".into(),
            },
            raw_name: "RawValue".into(),
            offset: 0x20,
        };
        let mut overlay = CanonicalNameOverlay {
            schema_version: CANONICAL_OVERLAY_SCHEMA_VERSION,
            catalog_version: ValidatedCanonicalCatalog::load_reviewed()
                .unwrap()
                .catalog_version()
                .into(),
            engine: "TslGame".into(),
            build: provenance.build.clone(),
            capture_id: provenance.capture_id.clone(),
            records: vec![CanonicalAliasRecord {
                catalog_entry_id: "fixture-value".into(),
                outcome: CanonicalAliasOutcome::Unique,
                identity: Some(identity.clone()),
                selector: CatalogSelector::Property {
                    owner: CatalogAggregateRef {
                        package: "Game".into(),
                        owner_kind: AggregateKind::Class,
                        raw_name: "Owner".into(),
                    },
                    raw_name: "RawValue".into(),
                    property_class: "IntProperty".into(),
                    offset: 0x20,
                    size: 4,
                    array_dim: 1,
                    cpp_type: "int32_t".into(),
                    flags: 0,
                    referenced_type: None,
                },
                raw_name: "RawValue".into(),
                proposed_alias: "ReadableValue".into(),
                canonical_alias: Some("ReadableValue".into()),
                evidence_class: CanonicalEvidenceClass::Presentation,
                evidence: vec!["test exact identity".into()],
                rejection_reason: None,
            }],
            raw_fallbacks: Vec::new(),
        };
        let root = std::env::temp_dir().join(format!(
            "dumper-pinned-overlay-load-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let index_path = root.join("sdk-index.json");
        snapshot.write_index(&index_path).unwrap();
        let missing = CanonicalDisplayProjection::load_for_index(&index_path, &snapshot)
            .unwrap_err()
            .to_string();
        assert!(missing.contains("requires sibling Canonical Name Overlay"));

        let overlay_path = root.join("canonical-name-overlay.json");
        std::fs::write(&overlay_path, b"{").unwrap();
        assert!(CanonicalDisplayProjection::load_for_index(&index_path, &snapshot).is_err());

        std::fs::write(&overlay_path, serde_json::to_vec(&overlay).unwrap()).unwrap();
        let projection =
            CanonicalDisplayProjection::load_for_index(&index_path, &snapshot).unwrap();
        assert_eq!(projection.display(&identity), Some("ReadableValue"));

        let valid = overlay.clone();
        overlay.capture_id = CaptureId::new("other-capture").unwrap();
        std::fs::write(&overlay_path, serde_json::to_vec(&overlay).unwrap()).unwrap();
        let error = CanonicalDisplayProjection::load_for_index(&index_path, &snapshot)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("different build or capture identities"),
            "{error}"
        );

        overlay = valid.clone();
        overlay.build.module.timestamp += 1;
        std::fs::write(&overlay_path, serde_json::to_vec(&overlay).unwrap()).unwrap();
        assert!(CanonicalDisplayProjection::load_for_index(&index_path, &snapshot).is_err());

        overlay = valid.clone();
        overlay.schema_version += 1;
        std::fs::write(&overlay_path, serde_json::to_vec(&overlay).unwrap()).unwrap();
        let error = CanonicalDisplayProjection::load_for_index(&index_path, &snapshot)
            .unwrap_err()
            .to_string();
        assert!(error.contains("schema"), "{error}");

        overlay = valid;
        overlay.catalog_version.push_str("-unsupported");
        std::fs::write(&overlay_path, serde_json::to_vec(&overlay).unwrap()).unwrap();
        let error = CanonicalDisplayProjection::load_for_index(&index_path, &snapshot)
            .unwrap_err()
            .to_string();
        assert!(error.contains("catalog version"), "{error}");
        std::fs::remove_dir_all(root).unwrap();
    }
}
