//! Closed, validated Pattern Catalog input for the narrow current-invocation
//! bootstrap and GWorld pattern exception.
//!
//! The catalog deliberately describes only *where to enumerate instruction
//! candidates* and which reviewed Rust decoder to invoke.  It cannot carry a
//! selected address, layout, key, transform, or fallback value; those facts
//! must still be accepted from live semantic evidence by the owning detector.

use crate::bootstrap::{CapturedModule, DecodedCandidateCatalog};
use anyhow::Context;
use iced_x86::{Decoder, DecoderOptions, Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;

pub const PATTERN_CATALOG_SCHEMA_VERSION: u32 = 1;
const MAX_CATALOG_ENTRIES: usize = 64;
const MAX_AOB_BYTES: usize = 512;
const MAX_PATTERN_MATCHES: u32 = 8_192;
const MAX_GNAMES_ACCESSOR_BYTES: u64 = 0x800;
const MAX_GNAMES_ACCESSOR_INSTRUCTIONS: usize = 512;

/// Review-draft candidates copied only from the repository's bounded research
/// and already-supported instruction families.  This intentionally omits
/// GObjects, UObjectLayout, and ReflectionLayout: the research records semantic
/// evidence for those families, but no reviewed current-build AOB grammar that
/// can honestly be promoted into a production catalog.
const RESEARCH_SEED_DRAFT: &str = r#"# Research-seeded Pattern Catalog review draft.
#
# This file is intentionally incomplete. Add reviewed g_objects,
# u_object_layout, and reflection_layout entries before using it for capture.
# Pattern entries may enumerate code sites only; never add resolved addresses,
# layouts, transforms, match ordering, or fallback values.
schema_version: 1
patterns:
  - id: tslgame-xedecrypt-direct-cold-consumers-v4
    target: xe_decrypt
    aob: "48 8B 05 ?? ?? ?? ?? 48 8B D1 B9 ?? ?? ?? ?? FF D0 48 8B D0 E9 ?? ?? ?? ??"
    decoder: xe_decrypt_storage_v3
    max_matches: 16
  - id: tslgame-gnames-unreal-names-accessor-v2
    target: g_names
    aob: "E8 ?? ?? ?? ?? 48 8B 08 48 83 3D ?? ?? ?? ?? 00 75 ?? 48 8B D1 B9 ?? ?? ?? ?? 48 8B 05 ?? ?? ?? ?? FF D0 ?? 8B ??"
    decoder: gnames_unreal_names_accessor_v2
    max_matches: 8
  - id: tslgame-gworld-direct-store-v1
    target: g_world
    aob: "48 89 05 ?? ?? ?? ?? 48 83 C4 28 C3 C7 44 24 ?? ?? ?? ?? ?? C7 44 24 ?? ?? ?? ?? ?? 48 8B 44 24 ?? 48 89 05 ?? ?? ?? ?? 48 83 C4 28 C3"
    decoder: g_world_direct_store_v1
    max_matches: 64
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PatternTargetKind {
    XeDecrypt,
    GNames,
    GObjects,
    UObjectLayout,
    ReflectionLayout,
    GWorld,
    ProjectileWarning,
    LastUpdateVelocity,
    ItemDefinition,
}

impl PatternTargetKind {
    pub const ALL: [Self; 9] = [
        Self::XeDecrypt,
        Self::GNames,
        Self::GObjects,
        Self::UObjectLayout,
        Self::ReflectionLayout,
        Self::GWorld,
        Self::ProjectileWarning,
        Self::LastUpdateVelocity,
        Self::ItemDefinition,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::XeDecrypt => "xe_decrypt",
            Self::GNames => "g_names",
            Self::GObjects => "g_objects",
            Self::UObjectLayout => "u_object_layout",
            Self::ReflectionLayout => "reflection_layout",
            Self::GWorld => "g_world",
            Self::ProjectileWarning => "projectile_warning",
            Self::LastUpdateVelocity => "last_update_velocity",
            Self::ItemDefinition => "item_definition",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PatternDecoderKind {
    /// Decodes a RIP-relative XeDecrypt routine-storage reference, then lets
    /// the bootstrap validator establish the routine ABI and keyed pair.
    XeDecryptStorageV1,
    /// Follows the guarded current-build hot consumer into its far cold block,
    /// where the RIP-relative routine load and keyed call remain contiguous.
    XeDecryptStorageV2,
    /// Decodes every direct cold consumer and canonicalizes their RIP-relative
    /// routine loads. Multiple sites may name one semantic storage identity.
    XeDecryptStorageV3,
    /// Follows classified UnrealNames consumers into their bounded accessor
    /// and recovers only the encrypted root's keyed dereference recipe.
    GNamesUnrealNamesAccessorV1,
    /// Follows the consumer into an accessor-owned stack initializer, then
    /// decodes the helper's bounded three-step root materialization recipe.
    GNamesUnrealNamesAccessorV2,
    /// Follows the consumer directly into an accessor that owns the bounded
    /// three-step root materialization recipe.
    GNamesUnrealNamesAccessorV3,
    /// Follows the consumer through a magic-static helper that seeds an
    /// encrypted global with `Xe(K, 0)` and stores the result at a
    /// `mov [rip+DAT_A0], rax` sink. The materialization recipe reads that
    /// slot and applies the same key once to recover the current pool
    /// pointer. Introduced for build 2609.1.1.65 where the helper simplified
    /// from a three-step Xe/Deref chain to a one-step encrypted-global.
    GNamesUnrealNamesAccessorV4,
    /// Decodes GObjects storage references.  Item/count recipes remain typed
    /// candidate facts validated before the complete walk.
    GObjectsStorageV1,
    /// Preserves a code site for the reviewed UObject tuple decoder.
    UObjectLayoutV1,
    /// Preserves a code site for the reviewed reflection-layout decoder.
    ReflectionLayoutV1,
    /// Enumerates member-displacement candidates from the reviewed current
    /// reflection linker and constructor sites. Live retained-state semantics
    /// still assign every layout role and require one complete result.
    ReflectionLayoutV2,
    /// Follows the reviewed UE4.13 UStruct::Link direct call into the bounded
    /// current-invocation UProperty::SetupOffset integer program. The helper
    /// supplies ArrayDim, ElementSize, and encoded Offset_Internal facts.
    ReflectionLayoutV3,
    /// Decodes RIP-relative direct-store targets for GWorld enumeration.
    GWorldDirectStoreV1,
    /// Locates ExplodeState and TimeTillExplosion offsets from projectile code.
    ProjectileWarningV1,
    /// Locates LastUpdateVelocity (FVector) from SceneComponent code.
    LastUpdateVelocityV1,
    /// Locates the UItem native ItemDefinition pointer offset from the
    /// override-float getter/setter cluster. See
    /// `docs/research/tslgame-2608-1-2-7-item-definition-signature-recipe-20260827.md`.
    ItemDefinitionV1,
}

impl PatternDecoderKind {
    fn supports(self, target: PatternTargetKind) -> bool {
        matches!(
            (self, target),
            (Self::XeDecryptStorageV1, PatternTargetKind::XeDecrypt)
                | (Self::XeDecryptStorageV2, PatternTargetKind::XeDecrypt)
                | (Self::XeDecryptStorageV3, PatternTargetKind::XeDecrypt)
                | (Self::GNamesUnrealNamesAccessorV1, PatternTargetKind::GNames)
                | (Self::GNamesUnrealNamesAccessorV2, PatternTargetKind::GNames)
                | (Self::GNamesUnrealNamesAccessorV3, PatternTargetKind::GNames)
                | (Self::GNamesUnrealNamesAccessorV4, PatternTargetKind::GNames)
                | (Self::GObjectsStorageV1, PatternTargetKind::GObjects)
                | (Self::UObjectLayoutV1, PatternTargetKind::UObjectLayout)
                | (
                    Self::ReflectionLayoutV1,
                    PatternTargetKind::ReflectionLayout
                )
                | (
                    Self::ReflectionLayoutV2,
                    PatternTargetKind::ReflectionLayout
                )
                | (
                    Self::ReflectionLayoutV3,
                    PatternTargetKind::ReflectionLayout
                )
                | (Self::GWorldDirectStoreV1, PatternTargetKind::GWorld)
                | (
                    Self::ProjectileWarningV1,
                    PatternTargetKind::ProjectileWarning
                )
                | (
                    Self::LastUpdateVelocityV1,
                    PatternTargetKind::LastUpdateVelocity
                )
                | (Self::ItemDefinitionV1, PatternTargetKind::ItemDefinition)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatternEntry {
    /// Stable policy identity, never an accepted current-build value.
    pub id: String,
    pub target: PatternTargetKind,
    pub aob: String,
    pub decoder: PatternDecoderKind,
    /// A bounded upper limit on raw AOB sites for this family.  The limit
    /// prevents a malformed catalog from turning a capture into an unbounded
    /// scan while never ranking or selecting candidates.
    pub max_matches: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatternCatalog {
    pub schema_version: u32,
    pub patterns: Vec<PatternEntry>,
}

/// A catalog that has passed every structural check.  The tuple field makes it
/// impossible for production capture to accidentally receive a partially
/// parsed or unvalidated catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedPatternCatalog(PatternCatalog);

/// Structurally valid catalog text initialized from repository research.  A
/// draft is not promoted to capture authority merely by being generated; the
/// missing-family list remains explicit until a human adds reviewed entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResearchCatalogDraft {
    catalog: ValidatedPatternCatalog,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedCatalogEntry {
    pub id: String,
    pub target: PatternTargetKind,
    pub decoder: PatternDecoderKind,
    pub decoded: DecodedCandidateCatalog,
    xe_decrypt_storage_candidates: Vec<DecodedXeDecryptStorageCandidate>,
    gnames_root_recipes: Vec<DecodedGNamesRootRecipe>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DecodedXeDecryptStorageCandidate {
    pub routine_storage_rva: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DecodedGNamesXeStep {
    pub key: u32,
    pub routine_storage_rva: u32,
    pub dereference_after: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DecodedGNamesRootRecipe {
    pub storage_rva: u32,
    pub steps: Vec<DecodedGNamesXeStep>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedPatternCatalog {
    entries: Vec<DecodedCatalogEntry>,
}

#[derive(Default)]
struct PatternEntryBuilder {
    id: Option<String>,
    target: Option<PatternTargetKind>,
    aob: Option<String>,
    decoder: Option<PatternDecoderKind>,
    max_matches: Option<u32>,
}

impl PatternEntryBuilder {
    fn set(&mut self, line: usize, key: &str, value: &str) -> anyhow::Result<()> {
        match key {
            "id" if self.id.is_none() => self.id = Some(parse_scalar(value, line)?),
            "target" if self.target.is_none() => {
                self.target =
                    Some(parse_target(&parse_scalar(value, line)?).with_context(|| {
                        format!("Pattern Catalog line {line} has an unknown target kind")
                    })?)
            }
            "aob" if self.aob.is_none() => self.aob = Some(parse_scalar(value, line)?),
            "decoder" if self.decoder.is_none() => {
                self.decoder =
                    Some(parse_decoder(&parse_scalar(value, line)?).with_context(|| {
                        format!("Pattern Catalog line {line} has an unknown decoder kind")
                    })?)
            }
            "max_matches" if self.max_matches.is_none() => {
                let value = parse_scalar(value, line)?;
                self.max_matches = Some(value.parse::<u32>().with_context(|| {
                    format!("Pattern Catalog line {line} max_matches must be a decimal u32")
                })?)
            }
            "id" | "target" | "aob" | "decoder" | "max_matches" => {
                anyhow::bail!("Pattern Catalog line {line} repeats entry field '{key}'")
            }
            _ => anyhow::bail!(
                "Pattern Catalog line {line} contains unknown entry field '{key}'; resolved values, scripts, and fallback fields are not allowed"
            ),
        }
        Ok(())
    }

    fn finish(self, line: usize) -> anyhow::Result<PatternEntry> {
        Ok(PatternEntry {
            id: self.id.with_context(|| {
                format!("Pattern Catalog entry ending at line {line} is missing id")
            })?,
            target: self.target.with_context(|| {
                format!("Pattern Catalog entry ending at line {line} is missing target")
            })?,
            aob: self.aob.with_context(|| {
                format!("Pattern Catalog entry ending at line {line} is missing aob")
            })?,
            decoder: self.decoder.with_context(|| {
                format!("Pattern Catalog entry ending at line {line} is missing decoder")
            })?,
            max_matches: self.max_matches.with_context(|| {
                format!("Pattern Catalog entry ending at line {line} is missing max_matches")
            })?,
        })
    }
}

/// Parse the intentionally tiny YAML surface accepted by this closed schema.
/// Bringing in a general YAML evaluator would allow features the catalog does
/// not need (tags, aliases, nested values, executable-looking objects), so the
/// loader accepts only scalar root fields and scalar list-entry fields.
fn parse_closed_yaml(source: &str) -> anyhow::Result<PatternCatalog> {
    let mut schema_version = None;
    let mut patterns_declared = false;
    let mut patterns = Vec::new();
    let mut current: Option<PatternEntryBuilder> = None;
    let mut last_line = 0usize;

    for (line, indent, content) in yaml_lines(source)? {
        last_line = line;
        if indent == 0 {
            if let Some(entry) = current.take() {
                patterns.push(entry.finish(line.saturating_sub(1))?);
            }
            let (key, value) = yaml_key_value(&content, line)?;
            match key {
                "schema_version" if schema_version.is_none() => {
                    let value = parse_scalar(value, line)?;
                    schema_version = Some(value.parse::<u32>().with_context(|| {
                        format!("Pattern Catalog line {line} schema_version must be a decimal u32")
                    })?);
                }
                "patterns" if !patterns_declared => {
                    if !value.trim().is_empty() {
                        anyhow::bail!(
                            "Pattern Catalog line {line} patterns must be a block list, not an inline value"
                        );
                    }
                    patterns_declared = true;
                }
                "schema_version" | "patterns" => {
                    anyhow::bail!("Pattern Catalog line {line} repeats root field '{key}'")
                }
                _ => {
                    anyhow::bail!("Pattern Catalog line {line} contains unknown root field '{key}'")
                }
            }
            continue;
        }

        if !patterns_declared {
            anyhow::bail!(
                "Pattern Catalog line {line} defines an entry before the patterns root field"
            );
        }
        if let Some(rest) = content.strip_prefix("- ") {
            if indent != 2 {
                anyhow::bail!(
                    "Pattern Catalog line {line} list entries must use two-space indentation"
                );
            }
            if let Some(entry) = current.take() {
                patterns.push(entry.finish(line.saturating_sub(1))?);
            }
            let (key, value) = yaml_key_value(rest, line)?;
            let mut entry = PatternEntryBuilder::default();
            entry.set(line, key, value)?;
            current = Some(entry);
            continue;
        }
        if indent != 4 {
            anyhow::bail!(
                "Pattern Catalog line {line} entry fields must use four-space indentation"
            );
        }
        let (key, value) = yaml_key_value(&content, line)?;
        current
            .as_mut()
            .context("Pattern Catalog entry field appeared before a list item")?
            .set(line, key, value)?;
    }
    if let Some(entry) = current {
        patterns.push(entry.finish(last_line)?);
    }
    let schema_version = schema_version.context("Pattern Catalog is missing schema_version")?;
    if !patterns_declared {
        anyhow::bail!("Pattern Catalog is missing patterns");
    }
    Ok(PatternCatalog {
        schema_version,
        patterns,
    })
}

fn yaml_lines(source: &str) -> anyhow::Result<Vec<(usize, usize, String)>> {
    source
        .lines()
        .enumerate()
        .filter_map(|(index, raw)| {
            let line = index + 1;
            if raw.contains('\t') {
                return Some(Err(anyhow::anyhow!(
                    "Pattern Catalog line {line} contains a tab; use spaces only"
                )));
            }
            let without_comment = strip_yaml_comment(raw).trim_end();
            if without_comment.trim().is_empty() {
                return None;
            }
            let indent = without_comment.len() - without_comment.trim_start().len();
            Some(Ok((line, indent, without_comment[indent..].to_owned())))
        })
        .collect()
}

fn strip_yaml_comment(raw: &str) -> &str {
    let mut quote = None;
    let mut escaped = false;
    for (index, character) in raw.char_indices() {
        match quote {
            Some('"') if escaped => escaped = false,
            Some('"') if character == '\\' => escaped = true,
            Some(delimiter) if character == delimiter => quote = None,
            None if matches!(character, '\'' | '"') => quote = Some(character),
            None if character == '#' => return &raw[..index],
            _ => {}
        }
    }
    raw
}

fn yaml_key_value(line: &str, number: usize) -> anyhow::Result<(&str, &str)> {
    let (key, value) = line.split_once(':').context(format!(
        "Pattern Catalog line {number} must use key: value syntax"
    ))?;
    let key = key.trim();
    if key.is_empty() {
        anyhow::bail!("Pattern Catalog line {number} has an empty key");
    }
    Ok((key, value.trim()))
}

fn parse_scalar(value: &str, line: usize) -> anyhow::Result<String> {
    if value.is_empty() {
        anyhow::bail!("Pattern Catalog line {line} requires a scalar value");
    }
    if matches!(
        value.chars().next(),
        Some('[' | '{' | '&' | '*' | '!' | '|' | '>')
    ) {
        anyhow::bail!(
            "Pattern Catalog line {line} uses a YAML collection, tag, alias, or multiline scalar that this closed schema does not permit"
        );
    }
    let bytes = value.as_bytes();
    match (bytes.first(), bytes.last()) {
        (Some(b'\''), Some(b'\'')) if value.len() >= 2 => {
            Ok(value[1..value.len() - 1].replace("''", "'"))
        }
        (Some(b'"'), Some(b'"')) if value.len() >= 2 => {
            unescape_double_quoted(&value[1..value.len() - 1], line)
        }
        (Some(b'\'' | b'"'), _) | (_, Some(b'\'' | b'"')) => {
            anyhow::bail!("Pattern Catalog line {line} has an unterminated quoted scalar")
        }
        _ => Ok(value.to_owned()),
    }
}

fn unescape_double_quoted(value: &str, line: usize) -> anyhow::Result<String> {
    let mut output = String::new();
    let mut characters = value.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            output.push(character);
            continue;
        }
        let escaped = characters.next().context(format!(
            "Pattern Catalog line {line} ends with an incomplete escape"
        ))?;
        match escaped {
            '\\' => output.push('\\'),
            '"' => output.push('"'),
            'n' => output.push('\n'),
            'r' => output.push('\r'),
            't' => output.push('\t'),
            _ => anyhow::bail!("Pattern Catalog line {line} uses unsupported escape \\{escaped}"),
        }
    }
    Ok(output)
}

fn parse_target(value: &str) -> anyhow::Result<PatternTargetKind> {
    match value {
        "xe_decrypt" => Ok(PatternTargetKind::XeDecrypt),
        "g_names" => Ok(PatternTargetKind::GNames),
        "g_objects" => Ok(PatternTargetKind::GObjects),
        "u_object_layout" => Ok(PatternTargetKind::UObjectLayout),
        "reflection_layout" => Ok(PatternTargetKind::ReflectionLayout),
        "g_world" => Ok(PatternTargetKind::GWorld),
        "projectile_warning" => Ok(PatternTargetKind::ProjectileWarning),
        "last_update_velocity" => Ok(PatternTargetKind::LastUpdateVelocity),
        "item_definition" => Ok(PatternTargetKind::ItemDefinition),
        _ => anyhow::bail!("{value}"),
    }
}

fn parse_decoder(value: &str) -> anyhow::Result<PatternDecoderKind> {
    match value {
        "xe_decrypt_storage_v1" => Ok(PatternDecoderKind::XeDecryptStorageV1),
        "xe_decrypt_storage_v2" => Ok(PatternDecoderKind::XeDecryptStorageV2),
        "xe_decrypt_storage_v3" => Ok(PatternDecoderKind::XeDecryptStorageV3),
        "gnames_unreal_names_accessor_v1" => Ok(PatternDecoderKind::GNamesUnrealNamesAccessorV1),
        "gnames_unreal_names_accessor_v2" => Ok(PatternDecoderKind::GNamesUnrealNamesAccessorV2),
        "gnames_unreal_names_accessor_v3" => Ok(PatternDecoderKind::GNamesUnrealNamesAccessorV3),
        "gnames_unreal_names_accessor_v4" => Ok(PatternDecoderKind::GNamesUnrealNamesAccessorV4),
        "g_objects_storage_v1" => Ok(PatternDecoderKind::GObjectsStorageV1),
        "u_object_layout_v1" => Ok(PatternDecoderKind::UObjectLayoutV1),
        "reflection_layout_v1" => Ok(PatternDecoderKind::ReflectionLayoutV1),
        "reflection_layout_v2" => Ok(PatternDecoderKind::ReflectionLayoutV2),
        "reflection_layout_v3" => Ok(PatternDecoderKind::ReflectionLayoutV3),
        "g_world_direct_store_v1" => Ok(PatternDecoderKind::GWorldDirectStoreV1),
        "projectile_warning_v1" => Ok(PatternDecoderKind::ProjectileWarningV1),
        "last_update_velocity_v1" => Ok(PatternDecoderKind::LastUpdateVelocityV1),
        "item_definition_v1" => Ok(PatternDecoderKind::ItemDefinitionV1),
        _ => anyhow::bail!("{value}"),
    }
}

impl PatternCatalog {
    pub fn parse_yaml(source: &str) -> anyhow::Result<Self> {
        parse_closed_yaml(source)
    }

    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let source = std::fs::read_to_string(path)
            .with_context(|| format!("read Pattern Catalog {}", path.display()))?;
        Self::parse_yaml(&source)
            .with_context(|| format!("parse Pattern Catalog {}", path.display()))
    }

    pub fn validate(self) -> anyhow::Result<ValidatedPatternCatalog> {
        if self.schema_version != PATTERN_CATALOG_SCHEMA_VERSION {
            anyhow::bail!(
                "unsupported Pattern Catalog schema {} (expected {})",
                self.schema_version,
                PATTERN_CATALOG_SCHEMA_VERSION
            );
        }
        if self.patterns.is_empty() || self.patterns.len() > MAX_CATALOG_ENTRIES {
            anyhow::bail!(
                "Pattern Catalog must contain 1 through {MAX_CATALOG_ENTRIES} entries, found {}",
                self.patterns.len()
            );
        }

        let mut ids = BTreeSet::new();
        for entry in &self.patterns {
            validate_id(&entry.id)?;
            if !ids.insert(&entry.id) {
                anyhow::bail!(
                    "Pattern Catalog contains duplicate stable ID '{}'",
                    entry.id
                );
            }
            if !entry.decoder.supports(entry.target) {
                anyhow::bail!(
                    "Pattern Catalog entry '{}' uses decoder {:?}, which is not authorized for target {:?}",
                    entry.id,
                    entry.decoder,
                    entry.target
                );
            }
            if !(1..=MAX_PATTERN_MATCHES).contains(&entry.max_matches) {
                anyhow::bail!(
                    "Pattern Catalog entry '{}' max_matches {} is outside 1..={MAX_PATTERN_MATCHES}",
                    entry.id,
                    entry.max_matches
                );
            }
            let pattern = crate::bootstrap::AobPattern::parse(&entry.aob).with_context(|| {
                format!("Pattern Catalog entry '{}' has an invalid AOB", entry.id)
            })?;
            if pattern.bytes.len() > MAX_AOB_BYTES {
                anyhow::bail!(
                    "Pattern Catalog entry '{}' AOB has {} bytes (maximum {MAX_AOB_BYTES})",
                    entry.id,
                    pattern.bytes.len()
                );
            }
        }

        Ok(ValidatedPatternCatalog(self))
    }
}

fn executable_tail(module: &CapturedModule, rva: u32) -> Option<&[u8]> {
    module.sections.iter().find_map(|section| {
        let offset = rva.checked_sub(section.rva)? as usize;
        (offset < section.bytes.len()).then(|| &section.bytes[offset..])
    })
}

fn decode_instructions(module: &CapturedModule, rva: u32) -> Option<Vec<Instruction>> {
    let bytes = executable_tail(module, rva)?;
    let mut decoder = Decoder::with_ip(64, bytes, u64::from(rva), DecoderOptions::NONE);
    let end = u64::from(rva).saturating_add(MAX_GNAMES_ACCESSOR_BYTES);
    let mut instructions = Vec::new();
    while decoder.can_decode()
        && decoder.ip() < end
        && instructions.len() < MAX_GNAMES_ACCESSOR_INSTRUCTIONS
    {
        let instruction = decoder.decode();
        if instruction.is_invalid() {
            return None;
        }
        let is_return = instruction.mnemonic() == Mnemonic::Ret;
        instructions.push(instruction);
        if is_return {
            break;
        }
    }
    (!instructions.is_empty()).then_some(instructions)
}

/// Like `decode_instructions` but does not stop at the first RET — it continues
/// decoding past return sites so callers can inspect basic blocks jumped to
/// from earlier in the function (used for helper bodies with post-RET
/// initialization blocks). Returns bounded by byte and instruction limits.
fn decode_instructions_bounded(module: &CapturedModule, rva: u32) -> Option<Vec<Instruction>> {
    let bytes = executable_tail(module, rva)?;
    let mut decoder = Decoder::with_ip(64, bytes, u64::from(rva), DecoderOptions::NONE);
    let end = u64::from(rva).saturating_add(MAX_GNAMES_ACCESSOR_BYTES);
    let mut instructions = Vec::new();
    while decoder.can_decode()
        && decoder.ip() < end
        && instructions.len() < MAX_GNAMES_ACCESSOR_INSTRUCTIONS
    {
        let instruction = decoder.decode();
        if instruction.is_invalid() {
            // Skip one byte and continue scanning past undecodable data.
            let next_ip = decoder.ip();
            if next_ip >= end || next_ip.checked_add(1).is_none() {
                break;
            }
            decoder.set_ip(next_ip.saturating_add(1));
            continue;
        }
        instructions.push(instruction);
    }
    (!instructions.is_empty()).then_some(instructions)
}

fn decode_instruction_prefix(
    module: &CapturedModule,
    rva: u32,
    instruction_count: usize,
) -> Option<Vec<Instruction>> {
    let bytes = executable_tail(module, rva)?;
    let mut decoder = Decoder::with_ip(64, bytes, u64::from(rva), DecoderOptions::NONE);
    let instructions = (0..instruction_count)
        .map(|_| decoder.can_decode().then(|| decoder.decode()))
        .collect::<Option<Vec<_>>>()?;
    instructions
        .iter()
        .all(|instruction| !instruction.is_invalid())
        .then_some(instructions)
}

fn decode_xe_decrypt_storage_candidates(
    module: &CapturedModule,
    decoded: &DecodedCandidateCatalog,
) -> Vec<DecodedXeDecryptStorageCandidate> {
    decoded
        .raw_site_rvas
        .iter()
        .filter_map(|site_rva| decode_instructions(module, *site_rva))
        .flat_map(|instructions| {
            instructions
                .windows(8)
                .filter_map(|window| {
                    let guard = &window[0];
                    let source = &window[1];
                    let branch = &window[2];
                    let routine = &window[3];
                    let source_argument = &window[4];
                    let key_argument = &window[5];
                    let call = &window[6];
                    let result = &window[7];
                    let guarded = guard.mnemonic() == Mnemonic::Cmp
                        && guard.op0_kind() == OpKind::Memory
                        && guard.memory_base() == Register::RIP
                        && guard.try_immediate(1).ok() == Some(0);
                    let source_loaded = rip_load(source, Register::RCX).is_some();
                    let branches_to_fallback = branch.mnemonic() == Mnemonic::Jne
                        && branch.op0_kind() == OpKind::NearBranch64;
                    let keyed = key_argument.mnemonic() == Mnemonic::Mov
                        && key_argument.op0_kind() == OpKind::Register
                        && key_argument.op0_register() == Register::ECX
                        && key_argument.op1_kind() == OpKind::Immediate32;
                    (guarded
                        && source_loaded
                        && branches_to_fallback
                        && register_move(source_argument, Register::RDX, Register::RCX)
                        && keyed
                        && indirect_rax_call(call)
                        && register_move(result, Register::RDX, Register::RAX))
                    .then(|| rip_load(routine, Register::RAX))
                    .flatten()
                    .filter(|rva| *rva != 0 && *rva < module.identity.image_size)
                    .map(|routine_storage_rva| DecodedXeDecryptStorageCandidate {
                        routine_storage_rva,
                    })
                })
                .collect::<Vec<_>>()
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn decode_xe_decrypt_cold_storage_candidates(
    module: &CapturedModule,
    decoded: &DecodedCandidateCatalog,
) -> Vec<DecodedXeDecryptStorageCandidate> {
    decoded
        .raw_site_rvas
        .iter()
        .filter_map(|site_rva| decode_instructions(module, *site_rva).map(|code| (*site_rva, code)))
        .flat_map(|(site_rva, instructions)| {
            instructions
                .windows(3)
                .filter_map(|window| {
                    let guard = &window[0];
                    let source = &window[1];
                    let branch = &window[2];
                    let guarded = guard.mnemonic() == Mnemonic::Cmp
                        && guard.op0_kind() == OpKind::Memory
                        && guard.memory_base() == Register::RIP
                        && guard.try_immediate(1).ok() == Some(0);
                    if !guarded
                        || rip_load(source, Register::RCX).is_none()
                        || branch.mnemonic() != Mnemonic::Je
                        || branch.op0_kind() != OpKind::NearBranch64
                    {
                        return None;
                    }
                    let cold_rva = u32::try_from(branch.near_branch_target()).ok()?;
                    let cold = decode_instruction_prefix(module, cold_rva, 6)?;
                    let [
                        routine,
                        source_argument,
                        key_argument,
                        call,
                        result,
                        exit,
                        ..,
                    ] = cold.as_slice()
                    else {
                        return None;
                    };
                    let keyed = key_argument.mnemonic() == Mnemonic::Mov
                        && key_argument.op0_kind() == OpKind::Register
                        && key_argument.op0_register() == Register::ECX
                        && key_argument.op1_kind() == OpKind::Immediate32;
                    let rejoins_consumer = exit.mnemonic() == Mnemonic::Jmp
                        && exit.op0_kind() == OpKind::NearBranch64
                        && u32::try_from(exit.near_branch_target())
                            .ok()
                            .is_some_and(|target| {
                                target >= site_rva
                                    && u64::from(target)
                                        < u64::from(site_rva)
                                            .saturating_add(MAX_GNAMES_ACCESSOR_BYTES)
                                    && executable_tail(module, target).is_some()
                            });
                    (register_move(source_argument, Register::RDX, Register::RCX)
                        && keyed
                        && indirect_rax_call(call)
                        && register_move(result, Register::RDX, Register::RAX)
                        && rejoins_consumer)
                        .then(|| rip_load(routine, Register::RAX))
                        .flatten()
                        .filter(|rva| *rva != 0 && *rva < module.identity.image_size)
                        .map(|routine_storage_rva| DecodedXeDecryptStorageCandidate {
                            routine_storage_rva,
                        })
                })
                .collect::<Vec<_>>()
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn decode_xe_decrypt_direct_cold_storage_candidates(
    module: &CapturedModule,
    decoded: &DecodedCandidateCatalog,
) -> Vec<DecodedXeDecryptStorageCandidate> {
    decoded
        .raw_site_rvas
        .iter()
        .filter_map(|site_rva| decode_instruction_prefix(module, *site_rva, 6))
        .filter_map(|instructions| {
            let [
                routine,
                source_argument,
                key_argument,
                call,
                result,
                exit,
                ..,
            ] = instructions.as_slice()
            else {
                return None;
            };
            let keyed = key_argument.mnemonic() == Mnemonic::Mov
                && key_argument.op0_kind() == OpKind::Register
                && key_argument.op0_register() == Register::ECX
                && key_argument.op1_kind() == OpKind::Immediate32;
            let rejoins_consumer = exit.mnemonic() == Mnemonic::Jmp
                && exit.op0_kind() == OpKind::NearBranch64
                && u32::try_from(exit.near_branch_target())
                    .ok()
                    .is_some_and(|target| executable_tail(module, target).is_some());
            (register_move(source_argument, Register::RDX, Register::RCX)
                && keyed
                && indirect_rax_call(call)
                && register_move(result, Register::RDX, Register::RAX)
                && rejoins_consumer)
                .then(|| rip_load(routine, Register::RAX))
                .flatten()
                .filter(|rva| *rva != 0 && *rva < module.identity.image_size)
                .map(|routine_storage_rva| DecodedXeDecryptStorageCandidate {
                    routine_storage_rva,
                })
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn register_move(instruction: &Instruction, target: Register, source: Register) -> bool {
    instruction.mnemonic() == Mnemonic::Mov
        && instruction.op0_kind() == OpKind::Register
        && instruction.op1_kind() == OpKind::Register
        && instruction.op0_register() == target
        && instruction.op1_register() == source
}

fn rip_load(instruction: &Instruction, target: Register) -> Option<u32> {
    (instruction.mnemonic() == Mnemonic::Mov
        && instruction.op0_kind() == OpKind::Register
        && instruction.op0_register() == target
        && instruction.op1_kind() == OpKind::Memory
        && instruction.memory_base() == Register::RIP)
        .then(|| u32::try_from(instruction.ip_rel_memory_address()).ok())
        .flatten()
}

fn indirect_rax_call(instruction: &Instruction) -> bool {
    instruction.mnemonic() == Mnemonic::Call
        && instruction.op0_kind() == OpKind::Register
        && instruction.op0_register() == Register::RAX
}

fn retained_rax_move(instruction: &Instruction) -> bool {
    instruction.mnemonic() == Mnemonic::Mov
        && instruction.op0_kind() == OpKind::Register
        && instruction.op1_kind() == OpKind::Register
        && matches!(
            instruction.op0_register(),
            Register::RSI | Register::R12 | Register::R13 | Register::R14 | Register::R15
        )
        && instruction.op1_register() == Register::RAX
}

fn keyed_call(
    key: &Instruction,
    routine: &Instruction,
    call: &Instruction,
) -> Option<DecodedGNamesXeStep> {
    if key.mnemonic() != Mnemonic::Mov
        || key.op0_kind() != OpKind::Register
        || key.op0_register() != Register::ECX
        || key.op1_kind() != OpKind::Immediate32
        || !indirect_rax_call(call)
    {
        return None;
    }
    Some(DecodedGNamesXeStep {
        key: key.immediate32(),
        routine_storage_rva: rip_load(routine, Register::RAX)?,
        dereference_after: false,
    })
}

fn rax_dereference_into(instruction: &Instruction, target: Register) -> bool {
    instruction.mnemonic() == Mnemonic::Mov
        && instruction.op0_kind() == OpKind::Register
        && instruction.op0_register() == target
        && instruction.op1_kind() == OpKind::Memory
        && instruction.memory_base() == Register::RAX
        && instruction.memory_index() == Register::None
        && instruction.memory_displacement64() == 0
}

fn find_keyed_call(
    instructions: &[Instruction],
    start: usize,
    limit: usize,
) -> Option<(usize, DecodedGNamesXeStep)> {
    let end = start.saturating_add(limit).min(instructions.len());
    (start.saturating_add(2)..end)
        .take_while(|call_index| instructions[*call_index].mnemonic() != Mnemonic::Ret)
        .find_map(|call_index| {
            keyed_call(
                &instructions[call_index - 2],
                &instructions[call_index - 1],
                &instructions[call_index],
            )
            .map(|step| (call_index, step))
        })
}

fn find_rax_dereference(
    instructions: &[Instruction],
    start: usize,
    limit: usize,
) -> Option<(usize, Register)> {
    instructions
        .iter()
        .enumerate()
        .skip(start)
        .take(limit)
        .take_while(|(_, instruction)| instruction.mnemonic() != Mnemonic::Ret)
        .find_map(|(index, instruction)| {
            [Register::RDX, Register::R8]
                .into_iter()
                .find(|target| rax_dereference_into(instruction, *target))
                .map(|target| (index, target))
        })
}

fn dereference_flows_to_rdx(
    instructions: &[Instruction],
    dereference_index: usize,
    dereference_register: Register,
    keyed_call_index: usize,
) -> bool {
    dereference_register == Register::RDX
        || instructions[dereference_index + 1..keyed_call_index.saturating_sub(2)]
            .iter()
            .any(|instruction| register_move(instruction, Register::RDX, dereference_register))
}

fn decode_bounded_gnames_root_recipes(
    module: &CapturedModule,
    accessor_rva: u32,
) -> BTreeSet<DecodedGNamesRootRecipe> {
    let Some(instructions) = decode_instructions(module, accessor_rva) else {
        return BTreeSet::new();
    };
    let mut recipes = BTreeSet::new();
    for (storage_index, storage) in instructions.iter().enumerate() {
        let Some(storage_rva) = rip_load(storage, Register::RCX) else {
            continue;
        };
        let Some((first_call, mut first)) = find_keyed_call(&instructions, storage_index + 1, 16)
        else {
            continue;
        };
        if !instructions[storage_index + 1..first_call.saturating_sub(2)]
            .iter()
            .any(|instruction| register_move(instruction, Register::RDX, Register::RCX))
        {
            continue;
        }
        let Some((first_dereference, first_register)) =
            find_rax_dereference(&instructions, first_call + 1, 96)
        else {
            continue;
        };
        let Some((second_call, mut second)) =
            find_keyed_call(&instructions, first_dereference + 1, 16)
        else {
            continue;
        };
        if !dereference_flows_to_rdx(
            &instructions,
            first_dereference,
            first_register,
            second_call,
        ) {
            continue;
        }
        let Some((second_dereference, second_register)) =
            find_rax_dereference(&instructions, second_call + 1, 96)
        else {
            continue;
        };
        let Some((third_call, third)) = find_keyed_call(&instructions, second_dereference + 1, 16)
        else {
            continue;
        };
        if !dereference_flows_to_rdx(
            &instructions,
            second_dereference,
            second_register,
            third_call,
        ) {
            continue;
        }
        if storage_rva == 0
            || storage_rva >= module.identity.image_size
            || [
                first.routine_storage_rva,
                second.routine_storage_rva,
                third.routine_storage_rva,
            ]
            .iter()
            .any(|rva| *rva == 0 || *rva >= module.identity.image_size)
            || first.routine_storage_rva != second.routine_storage_rva
            || first.routine_storage_rva != third.routine_storage_rva
        {
            continue;
        }
        first.dereference_after = true;
        second.dereference_after = true;
        recipes.insert(DecodedGNamesRootRecipe {
            storage_rva,
            steps: vec![first, second, third],
        });
    }
    recipes
}

fn decode_gnames_consumer_accessor(module: &CapturedModule, site_rva: u32) -> Option<u32> {
    let bytes = executable_tail(module, site_rva)?;
    let mut decoder = Decoder::with_ip(64, bytes, u64::from(site_rva), DecoderOptions::NONE);
    let instructions = (0..9)
        .map(|_| decoder.can_decode().then(|| decoder.decode()))
        .collect::<Option<Vec<_>>>()?;
    if instructions.iter().any(Instruction::is_invalid)
        || instructions[0].mnemonic() != Mnemonic::Call
        || instructions[0].op0_kind() != OpKind::NearBranch64
        || !rax_dereference_into(&instructions[1], Register::RCX)
        || instructions[2].mnemonic() != Mnemonic::Cmp
        || instructions[2].memory_base() != Register::RIP
        || instructions[3].mnemonic() != Mnemonic::Jne
        || !register_move(&instructions[4], Register::RDX, Register::RCX)
        || instructions[5].mnemonic() != Mnemonic::Mov
        || instructions[5].op0_register() != Register::ECX
        || instructions[5].op1_kind() != OpKind::Immediate32
        || rip_load(&instructions[6], Register::RAX).is_none()
        || !indirect_rax_call(&instructions[7])
        || !retained_rax_move(&instructions[8])
    {
        return None;
    }
    let target = u32::try_from(instructions[0].near_branch_target()).ok()?;
    executable_tail(module, target).map(|_| target)
}

fn decode_gnames_root_recipes(
    module: &CapturedModule,
    decoded: &DecodedCandidateCatalog,
) -> Vec<DecodedGNamesRootRecipe> {
    decoded
        .raw_site_rvas
        .iter()
        .filter_map(|site| decode_gnames_consumer_accessor(module, *site))
        .flat_map(|accessor| decode_bounded_gnames_root_recipes(module, accessor))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn stack_address_into_rcx(instruction: &Instruction) -> bool {
    instruction.mnemonic() == Mnemonic::Lea
        && instruction.op0_kind() == OpKind::Register
        && instruction.op0_register() == Register::RCX
        && instruction.op1_kind() == OpKind::Memory
        && instruction.memory_base() == Register::RSP
}

fn decode_helper_gnames_root_recipes(
    module: &CapturedModule,
    helper_rva: u32,
) -> BTreeSet<DecodedGNamesRootRecipe> {
    let Some(instructions) = decode_instructions(module, helper_rva) else {
        return BTreeSet::new();
    };
    let mut recipes = BTreeSet::new();
    for (storage_index, storage) in instructions.iter().enumerate() {
        let Some(storage_rva) = rip_load(storage, Register::RDX) else {
            continue;
        };
        let Some((first_call, mut first)) = find_keyed_call(&instructions, storage_index + 1, 8)
        else {
            continue;
        };
        if instructions[storage_index + 1..first_call.saturating_sub(2)]
            .iter()
            .any(|instruction| {
                instruction.mnemonic() == Mnemonic::Mov
                    && instruction.op0_kind() == OpKind::Register
                    && instruction.op0_register() == Register::RDX
            })
        {
            continue;
        }
        let Some((first_dereference, first_register)) =
            find_rax_dereference(&instructions, first_call + 1, 128)
        else {
            continue;
        };
        let Some((second_call, mut second)) =
            find_keyed_call(&instructions, first_dereference + 1, 16)
        else {
            continue;
        };
        if !dereference_flows_to_rdx(
            &instructions,
            first_dereference,
            first_register,
            second_call,
        ) {
            continue;
        }
        let Some((second_dereference, second_register)) =
            find_rax_dereference(&instructions, second_call + 1, 128)
        else {
            continue;
        };
        let Some((third_call, third)) = find_keyed_call(&instructions, second_dereference + 1, 16)
        else {
            continue;
        };
        if !dereference_flows_to_rdx(
            &instructions,
            second_dereference,
            second_register,
            third_call,
        ) {
            continue;
        }
        if storage_rva == 0
            || storage_rva >= module.identity.image_size
            || [
                first.routine_storage_rva,
                second.routine_storage_rva,
                third.routine_storage_rva,
            ]
            .iter()
            .any(|rva| *rva == 0 || *rva >= module.identity.image_size)
            || first.routine_storage_rva != second.routine_storage_rva
            || first.routine_storage_rva != third.routine_storage_rva
        {
            continue;
        }
        first.dereference_after = true;
        second.dereference_after = true;
        recipes.insert(DecodedGNamesRootRecipe {
            storage_rva,
            steps: vec![first, second, third],
        });
    }
    recipes
}

fn decode_gnames_helper_root_recipes(
    module: &CapturedModule,
    decoded: &DecodedCandidateCatalog,
) -> Vec<DecodedGNamesRootRecipe> {
    decoded
        .raw_site_rvas
        .iter()
        .filter_map(|site| decode_gnames_consumer_accessor(module, *site))
        .filter_map(|accessor| decode_instructions(module, accessor))
        .flat_map(|instructions| {
            instructions
                .windows(2)
                .filter_map(|window| {
                    let initializer = &window[0];
                    let call = &window[1];
                    (stack_address_into_rcx(initializer)
                        && call.mnemonic() == Mnemonic::Call
                        && call.op0_kind() == OpKind::NearBranch64)
                        .then(|| u32::try_from(call.near_branch_target()).ok())
                        .flatten()
                })
                .flat_map(|helper| decode_helper_gnames_root_recipes(module, helper))
                .collect::<Vec<_>>()
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn decode_gnames_inline_root_recipes(
    module: &CapturedModule,
    decoded: &DecodedCandidateCatalog,
) -> Vec<DecodedGNamesRootRecipe> {
    decoded
        .raw_site_rvas
        .iter()
        .filter_map(|site| decode_gnames_consumer_accessor(module, *site))
        .flat_map(|accessor| decode_helper_gnames_root_recipes(module, accessor))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Detect `xor edx, edx` / `xor rdx, rdx` as an initial zero-seed marker.
fn is_xor_edx_zero(instruction: &Instruction) -> bool {
    instruction.mnemonic() == Mnemonic::Xor
        && instruction.op0_kind() == OpKind::Register
        && instruction.op1_kind() == OpKind::Register
        && matches!(instruction.op0_register(), Register::EDX | Register::RDX)
        && instruction.op0_register() == instruction.op1_register()
}

/// Detect `mov [rip+disp32], rax` (`48 89 05 disp32`); returns the RIP-relative
/// destination RVA.
fn rip_store_from_rax(instruction: &Instruction) -> Option<u32> {
    (instruction.mnemonic() == Mnemonic::Mov
        && instruction.op0_kind() == OpKind::Memory
        && instruction.memory_base() == Register::RIP
        && instruction.op1_kind() == OpKind::Register
        && instruction.op1_register() == Register::RAX)
        .then(|| u32::try_from(instruction.ip_rel_memory_address()).ok())
        .flatten()
}

/// Decode a V4 root recipe (2609.1.1.65 shape):
///
/// The accessor calls a helper that seeds an encrypted global via
/// `xor edx, edx; mov ecx, K; mov rax, [Xe_encrypt]; call rax; ... mov [rip+DAT_A0], rax`.
/// The materialization recipe reads `[DAT_A0]` and applies `Xe_decrypt(K)` once.
/// The helper's outer wrap/unwrap with a second key K4 is a no-op end-to-end
/// (the accessor unwraps K4 immediately after reading the helper's out-buffer),
/// so only the inner K is retained.
///
/// Crucially, the helper's own XeDecrypt reference points to the ENCRYPT
/// routine (Xe_encrypt), which is not the DECRYPT routine that the walker
/// requires. The routine storage is therefore taken from the ACCESSOR's own
/// `mov rax, [rip+X] ; call rax` load, not from the helper body.
fn decode_helper_v4_gnames_root_recipes_for_accessor(
    module: &CapturedModule,
    accessor_site_rva: u32,
    helper_rva: u32,
) -> BTreeSet<DecodedGNamesRootRecipe> {
    // Recover the accessor's DECRYPT routine storage from its own bytes so the
    // recipe uses the same routine the walker validates against.
    let accessor_head = decode_instruction_prefix(module, accessor_site_rva, 9);
    let Some(accessor_head) = accessor_head else {
        return BTreeSet::new();
    };
    let Some(accessor_routine_storage) = rip_load(&accessor_head[6], Register::RAX) else {
        return BTreeSet::new();
    };
    let Some(instructions) = decode_instructions_bounded(module, helper_rva) else {
        return BTreeSet::new();
    };
    let mut recipes = BTreeSet::new();
    for (seed_index, seed) in instructions.iter().enumerate() {
        if !is_xor_edx_zero(seed) {
            continue;
        }
        // Expect within the next 6 instructions: mov ecx, K ; mov rax, [rip+XeE] ; call rax
        let window = &instructions[seed_index + 1..(seed_index + 6).min(instructions.len())];
        let Some(key_idx) = window.iter().position(|i| {
            i.mnemonic() == Mnemonic::Mov
                && i.op0_kind() == OpKind::Register
                && i.op0_register() == Register::ECX
                && i.op1_kind() == OpKind::Immediate32
        }) else {
            continue;
        };
        let key_ins = &window[key_idx];
        if key_idx + 2 >= window.len() {
            continue;
        }
        let routine_ins = &window[key_idx + 1];
        let call_ins = &window[key_idx + 2];
        if rip_load(routine_ins, Register::RAX).is_none() {
            continue;
        }
        if !indirect_rax_call(call_ins) {
            continue;
        }
        // Now look ahead up to 32 instructions for `mov [rip+DAT_A0], rax`.
        let sink_search_start = seed_index + 1 + key_idx + 3;
        let sink_end = (sink_search_start + 32).min(instructions.len());
        let Some(store_rva) = instructions[sink_search_start..sink_end]
            .iter()
            .find_map(rip_store_from_rax)
        else {
            continue;
        };
        if store_rva == 0
            || store_rva >= module.identity.image_size
            || accessor_routine_storage == 0
            || accessor_routine_storage >= module.identity.image_size
        {
            continue;
        }
        recipes.insert(DecodedGNamesRootRecipe {
            storage_rva: store_rva,
            steps: vec![DecodedGNamesXeStep {
                key: key_ins.immediate32(),
                routine_storage_rva: accessor_routine_storage,
                dereference_after: false,
            }],
        });
    }
    recipes
}

fn decode_gnames_helper_v4_root_recipes(
    module: &CapturedModule,
    decoded: &DecodedCandidateCatalog,
) -> Vec<DecodedGNamesRootRecipe> {
    decoded
        .raw_site_rvas
        .iter()
        .filter_map(|site| {
            decode_gnames_consumer_accessor(module, *site).map(|helper| (*site, helper))
        })
        .flat_map(|(site, helper)| {
            decode_helper_v4_gnames_root_recipes_for_accessor(module, site, helper)
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Identity-gated V4 wrapper for the pinned-SDK locator path. Same raw-site
/// and match bounds as `decode_gnames_helper_root_recipe_candidates`, but
/// runs the V4 accessor+helper decode that models the 2609.1.1.65 shape
/// (single-step `Deref → Xe(K)` recipe with the DECRYPT routine storage
/// extracted from the accessor).
pub(crate) fn decode_gnames_helper_v4_root_recipe_candidates(
    module: &CapturedModule,
    pattern_family_id: &str,
    pattern: &str,
    max_matches: usize,
) -> anyhow::Result<Vec<DecodedGNamesRootRecipe>> {
    let decoded =
        crate::bootstrap::decode_pattern_candidates(module, pattern_family_id, pattern)
            .with_context(|| format!("decode {pattern_family_id} GNames V4 helper consumers"))?;
    let raw_site_count = usize::try_from(decoded.raw_site_count).unwrap_or(usize::MAX);
    if raw_site_count == 0 || raw_site_count > max_matches {
        anyhow::bail!(
            "{pattern_family_id} GNames V4 helper locator failed: raw match count {raw_site_count} is outside 1..={max_matches}"
        );
    }
    Ok(decode_gnames_helper_v4_root_recipes(module, &decoded))
}

/// Decode one canonical current helper-owned GNames root recipe. This is the
/// identity-gated counterpart to the V2 Pattern Catalog decoder and preserves
/// the same raw-site and exactly-one-recipe boundaries used by semantic
/// discovery.
pub(crate) fn decode_gnames_helper_root_recipe_candidates(
    module: &CapturedModule,
    pattern_family_id: &str,
    pattern: &str,
    max_matches: usize,
) -> anyhow::Result<Vec<DecodedGNamesRootRecipe>> {
    let decoded = crate::bootstrap::decode_pattern_candidates(module, pattern_family_id, pattern)
        .with_context(|| format!("decode {pattern_family_id} GNames helper consumers"))?;
    let raw_site_count = usize::try_from(decoded.raw_site_count).unwrap_or(usize::MAX);
    if raw_site_count == 0 || raw_site_count > max_matches {
        anyhow::bail!(
            "{pattern_family_id} GNames helper locator failed: raw match count {raw_site_count} is outside 1..={max_matches}"
        );
    }
    Ok(decode_gnames_helper_root_recipes(module, &decoded))
}

/// Decode current inline-accessor GNames root recipes for an exact
/// identity-gated pinned definition. This preserves the V3 catalog decoder's
/// raw-site bound while leaving exact recipe cardinality to the reviewed
/// caller.
#[allow(dead_code)]
pub(crate) fn decode_gnames_inline_root_recipe_candidates(
    module: &CapturedModule,
    pattern_family_id: &str,
    pattern: &str,
    max_matches: usize,
) -> anyhow::Result<Vec<DecodedGNamesRootRecipe>> {
    let decoded = crate::bootstrap::decode_pattern_candidates(module, pattern_family_id, pattern)
        .with_context(|| format!("decode {pattern_family_id} GNames inline consumers"))?;
    let raw_site_count = usize::try_from(decoded.raw_site_count).unwrap_or(usize::MAX);
    if raw_site_count == 0 || raw_site_count > max_matches {
        anyhow::bail!(
            "{pattern_family_id} GNames inline locator failed: raw match count {raw_site_count} is outside 1..={max_matches}"
        );
    }
    Ok(decode_gnames_inline_root_recipes(module, &decoded))
}

#[cfg(test)]
pub(crate) fn decode_unique_gnames_helper_root_recipe(
    module: &CapturedModule,
    pattern_family_id: &str,
    pattern: &str,
    max_matches: usize,
) -> anyhow::Result<DecodedGNamesRootRecipe> {
    let recipes = decode_gnames_helper_root_recipe_candidates(
        module,
        pattern_family_id,
        pattern,
        max_matches,
    )?;
    if recipes.len() != 1 {
        anyhow::bail!(
            "{pattern_family_id} GNames helper locator decoded {} canonical root recipes; expected exactly one",
            recipes.len()
        );
    }
    Ok(recipes.into_iter().next().expect("one checked recipe"))
}

pub(crate) fn decode_unique_xe_decrypt_direct_storage_candidate(
    module: &CapturedModule,
    pattern_family_id: &str,
    pattern: &str,
    max_matches: usize,
) -> anyhow::Result<DecodedXeDecryptStorageCandidate> {
    let decoded =
        crate::bootstrap::decode_pattern_candidates(module, pattern_family_id, pattern)
            .with_context(|| format!("decode {pattern_family_id} direct XeDecrypt consumers"))?;
    let raw_site_count = usize::try_from(decoded.raw_site_count).unwrap_or(usize::MAX);
    if raw_site_count == 0 || raw_site_count > max_matches {
        anyhow::bail!(
            "{pattern_family_id} direct XeDecrypt locator failed: raw match count {raw_site_count} is outside 1..={max_matches}"
        );
    }
    let candidates = decode_xe_decrypt_direct_cold_storage_candidates(module, &decoded);
    if candidates.len() != 1 {
        anyhow::bail!(
            "{pattern_family_id} direct XeDecrypt locator decoded {} canonical routine-storage candidates from {raw_site_count} raw sites; expected exactly one",
            candidates.len()
        );
    }
    Ok(candidates
        .into_iter()
        .next()
        .expect("one checked candidate"))
}

/// Decode every direct XeDecrypt routine-storage candidate reachable from
/// the pattern. Unlike [`decode_unique_xe_decrypt_direct_storage_candidate`],
/// this returns all decoded aliases so the caller can canonicalise on the
/// underlying function pointer. Used by the pinned-SDK locator on builds
/// where multiple storage RVAs are legitimate aliases of the same routine
/// (2609.1.1.65 has at least four such aliases).
pub(crate) fn decode_xe_decrypt_direct_storage_candidates(
    module: &CapturedModule,
    pattern_family_id: &str,
    pattern: &str,
    max_matches: usize,
) -> anyhow::Result<Vec<DecodedXeDecryptStorageCandidate>> {
    let decoded =
        crate::bootstrap::decode_pattern_candidates(module, pattern_family_id, pattern)
            .with_context(|| format!("decode {pattern_family_id} direct XeDecrypt consumers"))?;
    let raw_site_count = usize::try_from(decoded.raw_site_count).unwrap_or(usize::MAX);
    if raw_site_count == 0 || raw_site_count > max_matches {
        anyhow::bail!(
            "{pattern_family_id} direct XeDecrypt locator failed: raw match count {raw_site_count} is outside 1..={max_matches}"
        );
    }
    Ok(decode_xe_decrypt_direct_cold_storage_candidates(
        module, &decoded,
    ))
}

impl ValidatedPatternCatalog {
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        PatternCatalog::load(path)?.validate()
    }

    pub fn entries(&self) -> &[PatternEntry] {
        &self.0.patterns
    }

    pub fn entries_for(&self, target: PatternTargetKind) -> impl Iterator<Item = &PatternEntry> {
        self.entries()
            .iter()
            .filter(move |entry| entry.target == target)
    }

    pub fn missing_capture_targets(&self) -> Vec<PatternTargetKind> {
        PatternTargetKind::ALL
            .into_iter()
            .filter(|target| self.entries_for(*target).next().is_none())
            .collect()
    }

    /// Production capture requires a complete policy surface before the first
    /// live read.  A target may have multiple alternatives but every required
    /// target family must be represented; catalog ordering is never meaningful.
    pub fn require_capture_coverage(&self) -> anyhow::Result<()> {
        #[cfg(not(test))]
        {
            let legacy_reflection = self
                .entries()
                .iter()
                .filter(|entry| entry.decoder == PatternDecoderKind::ReflectionLayoutV1)
                .map(|entry| entry.id.as_str())
                .collect::<Vec<_>>();
            if !legacy_reflection.is_empty() {
                anyhow::bail!(
                    "production capture rejects legacy ordered reflection_layout_v1 entries; replace with semantic reflection_layout_v3 entries: {}",
                    legacy_reflection.join(", ")
                );
            }
        }
        let missing = self
            .missing_capture_targets()
            .into_iter()
            .map(|target| target.as_str())
            .collect::<Vec<_>>();
        if !missing.is_empty() {
            anyhow::bail!(
                "Pattern Catalog is incomplete before capture; missing target families: {}",
                missing.join(", ")
            );
        }
        Ok(())
    }

    /// Decode every applicable alternative.  A failure caused by an individual
    /// pattern's malformed instructions is retained as zero decoded candidates
    /// rather than silently falling through to catalog order; a caller's typed
    /// semantic validator decides the final missing/ambiguous outcome.
    pub fn decode_all(&self, module: &CapturedModule) -> anyhow::Result<DecodedPatternCatalog> {
        let mut entries = Vec::with_capacity(self.entries().len());
        for entry in self.entries() {
            let mut decoded =
                crate::bootstrap::decode_pattern_candidates(module, &entry.id, &entry.aob)
                    .with_context(|| format!("decode Pattern Catalog entry '{}'", entry.id))?;
            if decoded.raw_site_count > entry.max_matches {
                anyhow::bail!(
                    "Pattern Catalog entry '{}' matched {} sites, exceeding its bounded maximum {}",
                    entry.id,
                    decoded.raw_site_count,
                    entry.max_matches
                );
            }
            let (xe_decrypt_storage_candidates, gnames_root_recipes, typed_candidate_count) =
                match entry.decoder {
                    PatternDecoderKind::XeDecryptStorageV1 => {
                        let candidates = decode_xe_decrypt_storage_candidates(module, &decoded);
                        let count = candidates.len().try_into().unwrap_or(u32::MAX);
                        (candidates, Vec::new(), Some(count))
                    }
                    PatternDecoderKind::XeDecryptStorageV2 => {
                        let candidates =
                            decode_xe_decrypt_cold_storage_candidates(module, &decoded);
                        let count = candidates.len().try_into().unwrap_or(u32::MAX);
                        (candidates, Vec::new(), Some(count))
                    }
                    PatternDecoderKind::XeDecryptStorageV3 => {
                        let candidates =
                            decode_xe_decrypt_direct_cold_storage_candidates(module, &decoded);
                        let count = candidates.len().try_into().unwrap_or(u32::MAX);
                        (candidates, Vec::new(), Some(count))
                    }
                    PatternDecoderKind::GNamesUnrealNamesAccessorV1 => {
                        let recipes = decode_gnames_root_recipes(module, &decoded);
                        let count = recipes.len().try_into().unwrap_or(u32::MAX);
                        (Vec::new(), recipes, Some(count))
                    }
                    PatternDecoderKind::GNamesUnrealNamesAccessorV2 => {
                        let recipes = decode_gnames_helper_root_recipes(module, &decoded);
                        let count = recipes.len().try_into().unwrap_or(u32::MAX);
                        (Vec::new(), recipes, Some(count))
                    }
                    PatternDecoderKind::GNamesUnrealNamesAccessorV3 => {
                        let recipes = decode_gnames_inline_root_recipes(module, &decoded);
                        let count = recipes.len().try_into().unwrap_or(u32::MAX);
                        (Vec::new(), recipes, Some(count))
                    }
                    PatternDecoderKind::GNamesUnrealNamesAccessorV4 => {
                        let recipes = decode_gnames_helper_v4_root_recipes(module, &decoded);
                        let count = recipes.len().try_into().unwrap_or(u32::MAX);
                        (Vec::new(), recipes, Some(count))
                    }
                    _ => (Vec::new(), Vec::new(), None),
                };
            if let Some(count) = typed_candidate_count {
                decoded.decoded_candidate_count = count;
            }
            entries.push(DecodedCatalogEntry {
                id: entry.id.clone(),
                target: entry.target,
                decoder: entry.decoder,
                decoded,
                xe_decrypt_storage_candidates,
                gnames_root_recipes,
            });
        }
        Ok(DecodedPatternCatalog { entries })
    }
}

impl ResearchCatalogDraft {
    pub fn from_repository_research() -> anyhow::Result<Self> {
        let catalog = PatternCatalog::parse_yaml(RESEARCH_SEED_DRAFT)
            .context("parse repository research Pattern Catalog draft")?
            .validate()
            .context("validate repository research Pattern Catalog draft")?;
        Ok(Self { catalog })
    }

    pub fn catalog(&self) -> &ValidatedPatternCatalog {
        &self.catalog
    }

    pub fn source(&self) -> &'static str {
        RESEARCH_SEED_DRAFT
    }

    pub fn missing_capture_targets(&self) -> Vec<PatternTargetKind> {
        self.catalog.missing_capture_targets()
    }

    /// Create a new draft without ever truncating or replacing an existing
    /// operator-reviewed catalog.
    pub fn write_new(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).with_context(|| {
                format!("create Pattern Catalog directory {}", parent.display())
            })?;
        }
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .with_context(|| {
                format!(
                    "create new Pattern Catalog {} (existing files are never overwritten)",
                    path.display()
                )
            })?;
        file.write_all(self.source().as_bytes())
            .with_context(|| format!("write Pattern Catalog draft {}", path.display()))?;
        file.sync_all()
            .with_context(|| format!("flush Pattern Catalog draft {}", path.display()))
    }
}

impl DecodedPatternCatalog {
    pub fn entries(&self) -> &[DecodedCatalogEntry] {
        &self.entries
    }

    pub fn entries_for(
        &self,
        target: PatternTargetKind,
    ) -> impl Iterator<Item = &DecodedCatalogEntry> {
        self.entries()
            .iter()
            .filter(move |entry| entry.target == target)
    }

    pub fn raw_site_count(&self, target: PatternTargetKind) -> u32 {
        self.entries_for(target)
            .map(|entry| entry.decoded.raw_site_count)
            .sum()
    }

    pub fn decoded_candidate_count(&self, target: PatternTargetKind) -> u32 {
        self.entries_for(target)
            .map(|entry| entry.decoded.decoded_candidate_count)
            .sum()
    }

    pub fn gnames_root_recipes(&self) -> BTreeSet<DecodedGNamesRootRecipe> {
        self.entries_for(PatternTargetKind::GNames)
            .flat_map(|entry| entry.gnames_root_recipes.iter().cloned())
            .collect()
    }

    pub fn xe_decrypt_storage_candidates(&self) -> BTreeSet<DecodedXeDecryptStorageCandidate> {
        self.entries_for(PatternTargetKind::XeDecrypt)
            .flat_map(|entry| entry.xe_decrypt_storage_candidates.iter().copied())
            .collect()
    }

    /// Initialization smoke gate only.  This proves that a research-seeded
    /// grammar still enumerates decodable current-module instructions; it does
    /// not accept any candidate or replace target-specific live semantics.
    pub fn require_every_entry_decoded(&self) -> anyhow::Result<()> {
        let unresolved = self
            .entries()
            .iter()
            .filter(|entry| {
                entry.decoded.raw_site_count == 0 || entry.decoded.decoded_candidate_count == 0
            })
            .map(|entry| entry.id.as_str())
            .collect::<Vec<_>>();
        if !unresolved.is_empty() {
            anyhow::bail!(
                "Pattern Catalog research probe found no decodable current-module candidate for: {}",
                unresolved.join(", ")
            );
        }
        Ok(())
    }

    /// Canonicalized RIP-relative candidates for closed storage/direct-store
    /// decoder kinds.  The data-flow decoder owns the interpretation; this
    /// helper only exposes instruction-derived module-relative targets, never
    /// an accepted result or a match order.
    pub fn rip_relative_targets(&self, target: PatternTargetKind) -> BTreeSet<u32> {
        let mut targets = BTreeSet::new();
        for entry in self.entries_for(target) {
            if matches!(
                entry.decoder,
                PatternDecoderKind::XeDecryptStorageV1
                    | PatternDecoderKind::XeDecryptStorageV2
                    | PatternDecoderKind::XeDecryptStorageV3
            ) {
                // XeDecrypt has a closed candidate type and a target-specific
                // accessor; never reinterpret its other RIP operands here.
                continue;
            }
            for candidate in &entry.decoded.candidates {
                for address in &candidate.rip_relative_targets {
                    if let Ok(rva) = u32::try_from(*address) {
                        targets.insert(rva);
                    }
                }
            }
        }
        targets
    }

    /// Per-family accounting used in typed evidence.  It intentionally does
    /// not expose raw site ordering or absolute addresses.
    pub fn pattern_accounting(&self, target: PatternTargetKind) -> BTreeMap<String, (u32, u32)> {
        self.entries_for(target)
            .map(|entry| {
                (
                    entry.id.clone(),
                    (
                        entry.decoded.raw_site_count,
                        entry.decoded.decoded_candidate_count,
                    ),
                )
            })
            .collect()
    }
}

fn validate_id(id: &str) -> anyhow::Result<()> {
    let mut characters = id.chars();
    let Some(first) = characters.next() else {
        anyhow::bail!("Pattern Catalog stable ID cannot be empty");
    };
    if !first.is_ascii_lowercase()
        || !characters.all(|character| {
            character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || character == '-'
                || character == '_'
        })
    {
        anyhow::bail!("Pattern Catalog stable ID '{id}' must match ^[a-z][a-z0-9_-]*$");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bootstrap::ExecutableSection;
    use crate::engine::ModuleIdentity;

    const CURRENT_XE_DIRECT_COLD_AOB: &str =
        "48 8B 05 ?? ?? ?? ?? 48 8B D1 B9 ?? ?? ?? ?? FF D0 48 8B D0 E9 ?? ?? ?? ??";
    const CURRENT_GOBJECTS_CONSUMER_AOB: &str = "3B 35 ?? ?? ?? ?? 7D ?? 48 39 1D ?? ?? ?? ?? 48 8B 05 ?? ?? ?? ?? 48 89 44 24 ?? 75 ?? 48 8B D0 B9 AA C2 3E 48 48 8B 05 ?? ?? ?? ?? FF D0 48 8B D0 EB ?? 05 ?? ?? ?? ?? C1 C8 10 2D ?? ?? ?? ?? C1 C8 10 35 ?? ?? ?? ?? 89 44 24 ?? 8B 44 24 ?? 05 ?? ?? ?? ?? C1 C8 08 2D ?? ?? ?? ?? C1 C8 08 35 ?? ?? ?? ?? 89 44 24 ?? 48 8B 54 24 ?? 48 63 C6 48 8D 0C 40 48 8D 04 CA EB 03 48 8B C3 F7 40 08 00 00 00 20";
    const VERIFIED_GNAMES_CONSUMER_AOB: &str = "E8 ?? ?? ?? ?? 48 8B 08 48 83 3D ?? ?? ?? ?? 00 75 ?? 48 8B D1 B9 ?? ?? ?? ?? 48 8B 05 ?? ?? ?? ?? FF D0 ?? 8B ??";

    fn materialize_aob(source: &str) -> Vec<u8> {
        source
            .split_ascii_whitespace()
            .map(|token| {
                if token == "??" {
                    0
                } else {
                    u8::from_str_radix(token, 16).expect("fixture AOB byte")
                }
            })
            .collect()
    }

    fn parse_hex_fixture(source: &str) -> Vec<u8> {
        source
            .split_ascii_whitespace()
            .map(|token| u8::from_str_radix(token, 16).expect("fixture byte"))
            .collect()
    }

    fn write_rel32(bytes: &mut [u8], displacement_offset: usize, target: u32) {
        let instruction_end = displacement_offset + 4;
        let displacement = i64::from(target) - instruction_end as i64;
        bytes[displacement_offset..instruction_end]
            .copy_from_slice(&(displacement as i32).to_le_bytes());
    }

    fn write_gnames_consumer(bytes: &mut [u8], site: usize, accessor_rva: u32, retained: [u8; 3]) {
        let mut consumer = materialize_aob(VERIFIED_GNAMES_CONSUMER_AOB);
        consumer[17] = 0x20;
        consumer[22..26].copy_from_slice(&0x483E_CE62u32.to_le_bytes());
        consumer[35..38].copy_from_slice(&retained);
        bytes[site..site + consumer.len()].copy_from_slice(&consumer);
        write_rel32(bytes, site + 1, accessor_rva);
        write_rel32(bytes, site + 11, 0x340);
        write_rel32(bytes, site + 29, 0x320);
    }

    #[test]
    fn current_gnames_consumers_close_the_reviewed_accessor_root_recipe() {
        let catalog = PatternCatalog::parse_yaml(&format!(
            r#"
schema_version: 1
patterns:
  - id: current-gnames
    target: g_names
    aob: "{VERIFIED_GNAMES_CONSUMER_AOB}"
    decoder: gnames_unreal_names_accessor_v1
    max_matches: 8
"#,
        ))
        .unwrap()
        .validate()
        .unwrap();
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 0x6A59_CC87,
                image_size: 0x19CE_9000,
            },
            sections: vec![
                ExecutableSection {
                    name: ".text.gnames-consumer-rsi".into(),
                    rva: 0x003A_D995,
                    bytes: parse_hex_fixture(include_str!(
                        "../tests/fixtures/pinned_sdk/current_gnames_consumer_rsi.hex"
                    )),
                },
                ExecutableSection {
                    name: ".text.gnames-consumer-r12".into(),
                    rva: 0x003A_E33D,
                    bytes: parse_hex_fixture(include_str!(
                        "../tests/fixtures/pinned_sdk/current_gnames_consumer_r12.hex"
                    )),
                },
                ExecutableSection {
                    name: ".text.gnames-accessor".into(),
                    rva: 0x02AB_85D0,
                    bytes: parse_hex_fixture(include_str!(
                        "../tests/fixtures/pinned_sdk/current_gnames_accessor.hex"
                    )),
                },
            ],
            writable_sections: Vec::new(),
        };

        let decoded = catalog.decode_all(&module).unwrap();
        assert_eq!(decoded.raw_site_count(PatternTargetKind::GNames), 2);
        assert_eq!(
            decoded.gnames_root_recipes(),
            BTreeSet::from([DecodedGNamesRootRecipe {
                storage_rva: 0x1208_2ED0,
                steps: vec![
                    DecodedGNamesXeStep {
                        key: 0x483E_CE07,
                        routine_storage_rva: 0x1048_9128,
                        dereference_after: true,
                    },
                    DecodedGNamesXeStep {
                        key: 0x483E_CE5E,
                        routine_storage_rva: 0x1048_9128,
                        dereference_after: true,
                    },
                    DecodedGNamesXeStep {
                        key: 0x483E_CE79,
                        routine_storage_rva: 0x1048_9128,
                        dereference_after: false,
                    },
                ],
            }])
        );
    }

    fn write_gnames_root_accessor(
        bytes: &mut [u8],
        accessor: usize,
        root_storage_rva: u32,
        routine_storage_rva: u32,
    ) {
        let mut code = vec![
            0x48, 0x8B, 0x0D, 0, 0, 0, 0, // mov rcx, [rip+root]
            0x48, 0x8B, 0xD1, // mov rdx, rcx
            0xB9, 0x07, 0xCE, 0x3E, 0x48, // mov ecx, key 1
            0x48, 0x8B, 0x05, 0, 0, 0, 0, // mov rax, [rip+routine]
            0xFF, 0xD0, // call rax
            0x48, 0x8B, 0x10, // mov rdx, [rax]
            0xB9, 0x5E, 0xCE, 0x3E, 0x48, // mov ecx, key 2
            0x48, 0x8B, 0x05, 0, 0, 0, 0, // mov rax, [rip+routine]
            0xFF, 0xD0, // call rax
            0x48, 0x8B, 0x10, // mov rdx, [rax]
            0xB9, 0x79, 0xCE, 0x3E, 0x48, // mov ecx, key 3
            0x48, 0x8B, 0x05, 0, 0, 0, 0, // mov rax, [rip+routine]
            0xFF, 0xD0, // call rax
            0xC3, // ret
        ];
        write_rel32(&mut code, 3, root_storage_rva - accessor as u32);
        write_rel32(&mut code, 18, routine_storage_rva - accessor as u32);
        write_rel32(&mut code, 35, routine_storage_rva - accessor as u32);
        write_rel32(&mut code, 52, routine_storage_rva - accessor as u32);
        bytes[accessor..accessor + code.len()].copy_from_slice(&code);
    }

    fn append_keyed_call(code: &mut Vec<u8>, accessor: usize, key: u32, routine_storage_rva: u32) {
        code.push(0xB9);
        code.extend_from_slice(&key.to_le_bytes());
        let displacement_offset = code.len() + 3;
        code.extend_from_slice(&[0x48, 0x8B, 0x05, 0, 0, 0, 0, 0xFF, 0xD0]);
        write_rel32(
            code,
            displacement_offset,
            routine_storage_rva - accessor as u32,
        );
    }

    fn write_branched_gnames_root_accessor(
        bytes: &mut [u8],
        accessor: usize,
        root_storage_rva: u32,
        routine_storage_rva: u32,
    ) {
        let mut code = vec![0x48, 0x8B, 0x0D, 0, 0, 0, 0];
        write_rel32(&mut code, 3, root_storage_rva - accessor as u32);
        code.extend_from_slice(&[0x48, 0x85, 0xDB, 0x75, 0x12, 0x48, 0x8B, 0xD1]);
        append_keyed_call(&mut code, accessor, 0x483E_CE07, routine_storage_rva);
        code.extend_from_slice(&[0xEB, 0x05, 0x48, 0x8B, 0xC1, 0x90, 0x90, 0x48, 0x8B, 0x10]);
        code.extend_from_slice(&[0x48, 0x85, 0xDB, 0x75, 0x0F]);
        append_keyed_call(&mut code, accessor, 0x483E_CE5E, routine_storage_rva);
        code.extend_from_slice(&[0xEB, 0x05, 0x48, 0x8B, 0xC2, 0x90, 0x90, 0x48, 0x8B, 0x10]);
        code.extend_from_slice(&[0x48, 0x85, 0xDB, 0x75, 0x0F]);
        append_keyed_call(&mut code, accessor, 0x483E_CE79, routine_storage_rva);
        code.extend_from_slice(&[0xEB, 0x05, 0x48, 0x8B, 0xC2, 0x90, 0x90, 0xC3]);
        bytes[accessor..accessor + code.len()].copy_from_slice(&code);
    }

    fn write_gnames_helper_accessor(bytes: &mut [u8], accessor: usize, helper_rva: u32) {
        let mut code = vec![
            0x48, 0x8D, 0x4C, 0x24, 0x30, // lea rcx, [rsp+30]
            0xE8, 0, 0, 0, 0,    // call helper
            0xC3, // ret
        ];
        write_rel32(&mut code, 6, helper_rva - accessor as u32);
        bytes[accessor..accessor + code.len()].copy_from_slice(&code);
    }

    fn write_gnames_root_helper(
        bytes: &mut [u8],
        helper: usize,
        root_storage_rva: u32,
        routine_storage_rva: u32,
    ) {
        let mut code = vec![
            0x48, 0x8B, 0x15, 0, 0, 0, 0, // mov rdx, [rip+root]
        ];
        write_rel32(&mut code, 3, root_storage_rva - helper as u32);
        append_keyed_call(&mut code, helper, 0x483E_C4DF, routine_storage_rva);
        code.extend_from_slice(&[0x4C, 0x8B, 0x00, 0x49, 0x8B, 0xD0]);
        append_keyed_call(&mut code, helper, 0x483E_C4F6, routine_storage_rva);
        code.extend_from_slice(&[0x4C, 0x8B, 0x00, 0x49, 0x8B, 0xD0]);
        append_keyed_call(&mut code, helper, 0x483E_C711, routine_storage_rva);
        code.push(0xC3);
        bytes[helper..helper + code.len()].copy_from_slice(&code);
    }

    fn write_inline_cached_gnames_root_accessor(
        bytes: &mut [u8],
        accessor: usize,
        cache_storage_rva: u32,
        root_storage_rva: u32,
        routine_storage_rva: u32,
    ) {
        let mut code = vec![
            0x48, 0x8B, 0x15, 0, 0, 0, 0, // mov rdx, [rip+cache]
            0x48, 0x85, 0xD2, // test rdx, rdx
            0x75, 0x07, // jne +7
            0x48, 0x8B, 0x15, 0, 0, 0, 0, // mov rdx, [rip+root]
        ];
        write_rel32(&mut code, 3, cache_storage_rva - accessor as u32);
        write_rel32(&mut code, 15, root_storage_rva - accessor as u32);
        append_keyed_call(&mut code, accessor, 0x483E_C214, routine_storage_rva);
        code.extend_from_slice(&[0x4C, 0x8B, 0x00, 0x49, 0x8B, 0xD0]);
        append_keyed_call(&mut code, accessor, 0x483E_C22F, routine_storage_rva);
        code.extend_from_slice(&[0x4C, 0x8B, 0x00, 0x49, 0x8B, 0xD0]);
        append_keyed_call(&mut code, accessor, 0x483E_C246, routine_storage_rva);
        code.push(0xC3);
        bytes[accessor..accessor + code.len()].copy_from_slice(&code);
    }

    #[test]
    fn current_gnames_helper_closes_one_three_step_root_recipe() {
        let repository = PatternCatalog::parse_yaml(include_str!("../pattern-catalog.yaml"))
            .unwrap()
            .validate()
            .unwrap();
        let entry = repository
            .entries()
            .iter()
            .find(|entry| entry.target == PatternTargetKind::GNames)
            .expect("repository catalog has a GNames locator");
        assert_eq!(entry.id, "tslgame-gnames-unreal-names-accessor-v2");
        assert_eq!(entry.aob, VERIFIED_GNAMES_CONSUMER_AOB);
        assert_eq!(
            entry.decoder,
            PatternDecoderKind::GNamesUnrealNamesAccessorV3
        );

        let catalog = PatternCatalog::parse_yaml(&format!(
            r#"
schema_version: 1
patterns:
  - id: current-gnames-helper
    target: g_names
    aob: "{VERIFIED_GNAMES_CONSUMER_AOB}"
    decoder: gnames_unreal_names_accessor_v2
    max_matches: 8
"#,
        ))
        .unwrap()
        .validate()
        .unwrap();
        let accessor = 0x100usize;
        let helper = 0x400usize;
        let root_storage_rva = 0x1000u32;
        let routine_storage_rva = 0x1200u32;
        let mut bytes = vec![0x90; 0x1400];
        write_gnames_consumer(&mut bytes, 0x00, accessor as u32, [0x48, 0x8B, 0xF0]);
        write_gnames_consumer(&mut bytes, 0x40, accessor as u32, [0x4C, 0x8B, 0xE0]);
        write_gnames_helper_accessor(&mut bytes, accessor, helper as u32);
        write_gnames_root_helper(&mut bytes, helper, root_storage_rva, routine_storage_rva);
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x2000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0,
                bytes,
            }],
            writable_sections: vec![],
        };

        let decoded = catalog.decode_all(&module).unwrap();
        assert_eq!(decoded.raw_site_count(PatternTargetKind::GNames), 2);
        assert_eq!(
            decoded.gnames_root_recipes(),
            BTreeSet::from([DecodedGNamesRootRecipe {
                storage_rva: root_storage_rva,
                steps: vec![
                    DecodedGNamesXeStep {
                        key: 0x483E_C4DF,
                        routine_storage_rva,
                        dereference_after: true,
                    },
                    DecodedGNamesXeStep {
                        key: 0x483E_C4F6,
                        routine_storage_rva,
                        dereference_after: true,
                    },
                    DecodedGNamesXeStep {
                        key: 0x483E_C711,
                        routine_storage_rva,
                        dereference_after: false,
                    },
                ],
            }])
        );
        assert_eq!(
            BTreeSet::from([decode_unique_gnames_helper_root_recipe(
                &module,
                "current-gnames-helper",
                VERIFIED_GNAMES_CONSUMER_AOB,
                8,
            )
            .unwrap()]),
            decoded.gnames_root_recipes()
        );

        let mut broken = module.clone();
        broken.sections[0].bytes[helper + 41] = 0x90;
        assert!(
            catalog
                .decode_all(&broken)
                .unwrap()
                .gnames_root_recipes()
                .is_empty()
        );
    }

    #[test]
    fn inline_gnames_accessor_rejects_cache_alias_and_closes_the_root_recipe() {
        let catalog = PatternCatalog::parse_yaml(&format!(
            r#"
schema_version: 1
patterns:
  - id: current-inline-gnames
    target: g_names
    aob: "{VERIFIED_GNAMES_CONSUMER_AOB}"
    decoder: gnames_unreal_names_accessor_v3
    max_matches: 8
"#,
        ))
        .unwrap()
        .validate()
        .unwrap();
        let accessor = 0x100usize;
        let cache_storage_rva = 0x1000u32;
        let root_storage_rva = 0x1100u32;
        let routine_storage_rva = 0x1200u32;
        let mut bytes = vec![0x90; 0x1400];
        write_gnames_consumer(&mut bytes, 0x00, accessor as u32, [0x48, 0x8B, 0xF0]);
        write_gnames_consumer(&mut bytes, 0x40, accessor as u32, [0x4C, 0x8B, 0xE8]);
        write_inline_cached_gnames_root_accessor(
            &mut bytes,
            accessor,
            cache_storage_rva,
            root_storage_rva,
            routine_storage_rva,
        );
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x2000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0,
                bytes,
            }],
            writable_sections: vec![],
        };

        let decoded = catalog.decode_all(&module).unwrap();
        assert_eq!(decoded.raw_site_count(PatternTargetKind::GNames), 2);
        assert_eq!(
            decoded.gnames_root_recipes(),
            BTreeSet::from([DecodedGNamesRootRecipe {
                storage_rva: root_storage_rva,
                steps: vec![
                    DecodedGNamesXeStep {
                        key: 0x483E_C214,
                        routine_storage_rva,
                        dereference_after: true,
                    },
                    DecodedGNamesXeStep {
                        key: 0x483E_C22F,
                        routine_storage_rva,
                        dereference_after: true,
                    },
                    DecodedGNamesXeStep {
                        key: 0x483E_C246,
                        routine_storage_rva,
                        dereference_after: false,
                    },
                ],
            }])
        );
        assert!(
            !decoded
                .gnames_root_recipes()
                .iter()
                .any(|recipe| recipe.storage_rva == cache_storage_rva)
        );
    }

    fn complete_catalog() -> String {
        r#"
schema_version: 1
patterns:
  - id: xe-primary
    target: xe_decrypt
    aob: "48 8B 05 ?? ?? ?? ??"
    decoder: xe_decrypt_storage_v1
    max_matches: 4
  - id: gnames-primary
    target: g_names
    aob: "48 8B 0D ?? ?? ?? ??"
    decoder: gnames_unreal_names_accessor_v1
    max_matches: 4
  - id: gobjects-primary
    target: g_objects
    aob: "48 8B 15 ?? ?? ?? ??"
    decoder: g_objects_storage_v1
    max_matches: 4
  - id: uobject-primary
    target: u_object_layout
    aob: "48 8B 1D ?? ?? ?? ??"
    decoder: u_object_layout_v1
    max_matches: 4
  - id: reflection-primary
    target: reflection_layout
    aob: "48 8B 35 ?? ?? ?? ??"
    decoder: reflection_layout_v1
    max_matches: 4
  - id: gworld-primary
    target: g_world
    aob: "48 89 05 ?? ?? ?? ??"
    decoder: g_world_direct_store_v1
    max_matches: 4
  - id: projectile-warning-primary
    target: projectile_warning
    aob: "80 BF 28 06 00 00 00"
    decoder: projectile_warning_v1
    max_matches: 1
  - id: last-update-velocity-primary
    target: last_update_velocity
    aob: "F3 0F 58 87 E0 03 00 00"
    decoder: last_update_velocity_v1
    max_matches: 1
  - id: item-definition-primary
    target: item_definition
    aob: "48 8B 81 ?? ?? ?? ?? 48 85 C0 74 0C 80 78 1F 01 75 06"
    decoder: item_definition_v1
    max_matches: 8
"#
        .into()
    }

    #[test]
    fn valid_catalog_is_closed_and_requires_all_capture_families() {
        let catalog = PatternCatalog::parse_yaml(&complete_catalog())
            .unwrap()
            .validate()
            .unwrap();
        catalog.require_capture_coverage().unwrap();
        assert_eq!(catalog.entries().len(), 9);
    }

    #[test]
    fn repository_catalog_keeps_the_verified_xedecrypt_direct_consumer_contract() {
        let catalog = PatternCatalog::parse_yaml(include_str!("../pattern-catalog.yaml"))
            .unwrap()
            .validate()
            .unwrap();
        let entry = catalog
            .entries()
            .iter()
            .find(|entry| entry.target == PatternTargetKind::XeDecrypt)
            .expect("repository catalog has an XeDecrypt locator");
        assert_eq!(entry.id, "tslgame-xedecrypt-direct-cold-consumers-v4");
        assert_eq!(entry.aob, CURRENT_XE_DIRECT_COLD_AOB);
        assert_eq!(entry.decoder, PatternDecoderKind::XeDecryptStorageV3);
        assert_eq!(entry.max_matches, 32);

        let site_rva = 0x1000u32;
        let storage_rva = 0x3000u32;
        let mut bytes = vec![0x90; 0x80];
        for start in [0usize, 0x30] {
            let mut site = materialize_aob(&entry.aob);
            assert_eq!(site.len(), 25);
            let site_start_rva = site_rva + u32::try_from(start).unwrap();
            let storage_displacement = i64::from(storage_rva) - i64::from(site_start_rva + 7);
            site[3..7].copy_from_slice(&(storage_displacement as i32).to_le_bytes());
            let continuation_displacement =
                i64::from(site_start_rva + 0x20) - i64::from(site_start_rva + 25);
            site[21..25].copy_from_slice(&(continuation_displacement as i32).to_le_bytes());
            bytes[start..start + site.len()].copy_from_slice(&site);
        }
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x4000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: site_rva,
                bytes,
            }],
            writable_sections: vec![],
        };

        let decoded = catalog.decode_all(&module).unwrap();
        assert_eq!(decoded.raw_site_count(PatternTargetKind::XeDecrypt), 2);
        assert_eq!(
            decoded.decoded_candidate_count(PatternTargetKind::XeDecrypt),
            1
        );
        assert_eq!(
            decoded.xe_decrypt_storage_candidates(),
            BTreeSet::from([DecodedXeDecryptStorageCandidate {
                routine_storage_rva: storage_rva,
            }]),
            "all direct consumers must canonicalize to one routine-storage target"
        );
        assert!(
            decoded
                .rip_relative_targets(PatternTargetKind::XeDecrypt)
                .is_empty(),
            "typed XeDecrypt candidates must not leak through the generic RIP-target accessor"
        );
        assert_eq!(
            decode_unique_xe_decrypt_direct_storage_candidate(
                &module,
                "current-xedecrypt",
                CURRENT_XE_DIRECT_COLD_AOB,
                32,
            )
            .unwrap(),
            DecodedXeDecryptStorageCandidate {
                routine_storage_rva: storage_rva,
            }
        );

        let mut broken = module.clone();
        for start in [0usize, 0x30] {
            let instruction_end = i64::from(site_rva + u32::try_from(start).unwrap() + 7);
            broken.sections[0].bytes[start + 3..start + 7]
                .copy_from_slice(&(-(instruction_end as i32)).to_le_bytes());
        }
        let rejected = catalog.decode_all(&broken).unwrap();
        assert!(rejected.xe_decrypt_storage_candidates().is_empty());
    }

    #[test]
    fn repository_gobjects_consumer_enumerates_only_instruction_derived_storage_targets() {
        let catalog = PatternCatalog::parse_yaml(include_str!("../pattern-catalog.yaml"))
            .unwrap()
            .validate()
            .unwrap();
        let entry = catalog
            .entries()
            .iter()
            .find(|entry| entry.target == PatternTargetKind::GObjects)
            .expect("repository catalog has a GObjects locator");
        assert_eq!(entry.id, "tslgame-gobjects-index-guard-and-storage-v4");
        assert_eq!(entry.aob, CURRENT_GOBJECTS_CONSUMER_AOB);
        assert_eq!(entry.decoder, PatternDecoderKind::GObjectsStorageV1);

        let site_rva = 0x1000u32;
        let count_rva = 0x3008u32;
        let flag_rva = 0x3200u32;
        let array_rva = 0x3000u32;
        let routine_rva = 0x3400u32;
        let mut bytes = materialize_aob(&entry.aob);
        for (offset, instruction_end, target) in [
            (0x02usize, 0x06u32, count_rva),
            (0x0Busize, 0x0Fu32, flag_rva),
            (0x12usize, 0x16u32, array_rva),
            (0x28usize, 0x2Cu32, routine_rva),
        ] {
            let displacement = i64::from(target) - i64::from(site_rva + instruction_end);
            bytes[offset..offset + 4].copy_from_slice(&(displacement as i32).to_le_bytes());
        }
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x4000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: site_rva,
                bytes,
            }],
            writable_sections: vec![],
        };

        let decoded = catalog.decode_all(&module).unwrap();
        assert_eq!(decoded.raw_site_count(PatternTargetKind::GObjects), 1);
        assert_eq!(
            decoded.rip_relative_targets(PatternTargetKind::GObjects),
            BTreeSet::from([array_rva, count_rva, flag_rva, routine_rva])
        );
    }

    #[test]
    fn repository_gobjects_catalog_replays_the_current_ce_derived_consumer() {
        let catalog = PatternCatalog::parse_yaml(include_str!("../pattern-catalog.yaml"))
            .unwrap()
            .validate()
            .unwrap();
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 0x6A79_AC3D,
                image_size: 0x1A3C_B000,
            },
            sections: vec![ExecutableSection {
                name: ".text.gobjects".into(),
                rva: 0x002B_122E,
                bytes: parse_hex_fixture(include_str!(
                    "../tests/fixtures/pinned_sdk/current_20260812_gobjects.hex"
                )),
            }],
            writable_sections: vec![],
        };

        let pattern = crate::bootstrap::AobPattern::parse(CURRENT_GOBJECTS_CONSUMER_AOB).unwrap();
        assert_eq!(module.sections[0].bytes.len(), 192);
        assert!(pattern.matches_at(&module.sections[0].bytes, 0x24));
        assert_eq!(pattern.matches(&module.sections[0]), vec![0x24]);
        let decoded = catalog.decode_all(&module).unwrap();
        let entry = decoded
            .entries_for(PatternTargetKind::GObjects)
            .next()
            .expect("current catalog has the GObjects entry");

        assert_eq!(
            crate::bootstrap::pattern_match_rvas(&module, CURRENT_GOBJECTS_CONSUMER_AOB).unwrap(),
            vec![0x002B_1252],
            "the bounded process-memory fixture must preserve the exact current locator"
        );
        assert_eq!(entry.decoded.raw_site_count, 1);
        assert_eq!(entry.decoded.raw_site_rvas, vec![0x002B_1252]);
        assert_eq!(entry.decoded.decoded_candidate_count, 1);
        assert_eq!(
            decoded.rip_relative_targets(PatternTargetKind::GObjects),
            BTreeSet::from([0x10B1_C300, 0x10B1_C328, 0x1249_31E0, 0x1249_31F0])
        );
    }

    #[test]
    fn repository_reflection_catalog_replays_current_v6_and_retains_historical_zero_matches() {
        let catalog = PatternCatalog::parse_yaml(include_str!("../pattern-catalog.yaml"))
            .unwrap()
            .validate()
            .unwrap();
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 0x6A79_AC3D,
                image_size: 0x1A3C_B000,
            },
            sections: vec![
                ExecutableSection {
                    name: ".text.reflection-linker".into(),
                    rva: 0x0053_5BF0,
                    bytes: parse_hex_fixture(include_str!(
                        "../tests/fixtures/reflection_layout/current_build_20260812_linker.hex"
                    )),
                },
                ExecutableSection {
                    name: ".text.reflection-native-dispatch".into(),
                    rva: 0x00DA_5877,
                    bytes: parse_hex_fixture(include_str!(
                        "../tests/fixtures/reflection_layout/current_build_20260812_function_flags.hex"
                    )),
                },
            ],
            writable_sections: vec![],
        };

        let decoded = catalog.decode_all(&module).unwrap();

        assert_eq!(
            decoded.pattern_accounting(PatternTargetKind::ReflectionLayout),
            BTreeMap::from([
                (
                    "tslgame-reflection-ufunction-native-dispatch-v3".into(),
                    (0, 0)
                ),
                (
                    "tslgame-reflection-ufunction-native-dispatch-v4".into(),
                    (0, 0)
                ),
                (
                    "tslgame-reflection-ufunction-native-dispatch-v5".into(),
                    (0, 0)
                ),
                (
                    "tslgame-reflection-ufunction-native-dispatch-v6".into(),
                    (1, 1)
                ),
                (
                    "tslgame-reflection-ufunction-native-dispatch-v7".into(),
                    (0, 0)
                ),
                ("tslgame-reflection-ustruct-linker-v3".into(), (0, 0)),
                ("tslgame-reflection-ustruct-linker-v4".into(), (0, 0)),
                ("tslgame-reflection-ustruct-linker-v5".into(), (0, 0)),
                ("tslgame-reflection-ustruct-linker-v6".into(), (1, 1)),
                // 2608.1.2.7 new-build variants: historical zero on this
                // 0x6A79AC3D fixture; accepted on the live 6A8C1594 module.
                ("tslgame-reflection-ustruct-linker-v7".into(), (0, 0)),
                // 2608.1.2.9 new-build variants: historical zero on this
                // 0x6A79AC3D fixture; accepted on the live 6A91588E module.
                ("tslgame-reflection-ustruct-linker-v8".into(), (0, 0)),
                (
                    "tslgame-reflection-ufunction-native-dispatch-v8".into(),
                    (0, 0)
                ),
                ("tslgame-reflection-uenum-names-consumer-v1".into(), (0, 0)),
                // Update-resilient variants: v9 linker/dispatch wildcard mask and
                // offset bytes; v2 UEnum wildcards member offsets.
                ("tslgame-reflection-ustruct-linker-v9".into(), (0, 0)),
                (
                    "tslgame-reflection-ufunction-native-dispatch-v9".into(),
                    (1, 1)
                ),
                ("tslgame-reflection-uenum-names-consumer-v2".into(), (0, 0)),
            ])
        );
    }

    #[test]
    fn repository_uobject_catalog_replays_current_ce_derived_instruction_windows() {
        let catalog = PatternCatalog::parse_yaml(include_str!("../pattern-catalog.yaml"))
            .unwrap()
            .validate()
            .unwrap();
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 0x6A79_AC3D,
                image_size: 0x1A3C_B000,
            },
            sections: vec![
                ExecutableSection {
                    name: ".text.uobject-internal-index".into(),
                    rva: 0x002B_122E,
                    bytes: parse_hex_fixture(include_str!(
                        "../tests/fixtures/pinned_sdk/current_20260812_gobjects.hex"
                    )),
                },
                ExecutableSection {
                    name: ".text.uobject-protected-header".into(),
                    rva: 0x0EBA_D015,
                    bytes: parse_hex_fixture(include_str!(
                        "../tests/fixtures/pinned_sdk/current_uobject_protected_header_6A79AC3D.hex"
                    )),
                },
            ],
            writable_sections: vec![],
        };

        let decoded = catalog.decode_all(&module).unwrap();

        assert_eq!(
            decoded.pattern_accounting(PatternTargetKind::UObjectLayout),
            BTreeMap::from([
                ("tslgame-uobject-internal-index-consumer-v4".into(), (1, 1)),
                (
                    "tslgame-uobject-protected-header-consumer-v4".into(),
                    (1, 1)
                ),
                // 2608.1.2.7 new-build UObject variants: zero on this 0x6A79AC3D
                // fixture (InternalIndex/FName layout shifted); accepted live on 6A8C1594.
                ("tslgame-uobject-internal-index-consumer-v5".into(), (0, 0)),
                ("tslgame-uobject-fname-header-consumer-v5".into(), (0, 0)),
                // 2608.1.2.9 FName variant: zero on this 0x6A79AC3D fixture;
                // accepted live on 6A91588E (FName moved to +0x0C/+0x10).
                ("tslgame-uobject-fname-header-consumer-v6".into(), (0, 0)),
                // Update-resilient: wildcarded FName member offsets.
                ("tslgame-uobject-fname-header-consumer-v7".into(), (0, 0)),
            ])
        );
    }

    #[test]
    fn repository_gworld_catalog_replays_every_current_ce_derived_direct_store() {
        let catalog = PatternCatalog::parse_yaml(include_str!("../pattern-catalog.yaml"))
            .unwrap()
            .validate()
            .unwrap();
        let sections =
            include_str!("../tests/fixtures/pinned_sdk/current_20260805_gworld_direct_stores.hex")
                .lines()
                .filter(|line| !line.trim().is_empty())
                .enumerate()
                .map(|(index, line)| {
                    let (rva, bytes) = line
                        .split_once(':')
                        .expect("current GWorld fixture contains an RVA and bytes");
                    ExecutableSection {
                        name: format!(".text.gworld-direct-store-{index}"),
                        rva: u32::from_str_radix(rva, 16).expect("fixture RVA"),
                        bytes: parse_hex_fixture(bytes),
                    }
                })
                .collect();
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 0x6A70_5790,
                image_size: 0x19C6_6000,
            },
            sections,
            writable_sections: vec![],
        };

        let decoded = catalog.decode_all(&module).unwrap();

        assert_eq!(
            decoded.pattern_accounting(PatternTargetKind::GWorld),
            BTreeMap::from([("tslgame-gworld-direct-store-v1".into(), (16, 16))])
        );
        assert_eq!(
            decoded
                .rip_relative_targets(PatternTargetKind::GWorld)
                .len(),
            16
        );
    }

    #[test]
    fn repository_xedecrypt_catalog_canonicalizes_every_current_direct_cold_consumer() {
        let catalog = PatternCatalog::parse_yaml(include_str!("../pattern-catalog.yaml"))
            .unwrap()
            .validate()
            .unwrap();
        let mut sections =
            include_str!("../tests/fixtures/pinned_sdk/current_20260805_xe_direct_consumers.hex")
                .lines()
                .filter(|line| !line.trim().is_empty())
                .enumerate()
                .map(|(index, line)| {
                    let (rva, bytes) = line
                        .split_once(':')
                        .expect("current XeDecrypt fixture contains an RVA and bytes");
                    ExecutableSection {
                        name: format!(".text.xe-direct-cold-{index}"),
                        rva: u32::from_str_radix(rva, 16).expect("fixture RVA"),
                        bytes: parse_hex_fixture(bytes),
                    }
                })
                .collect::<Vec<_>>();
        sections.extend(
            include_str!("../tests/fixtures/pinned_sdk/current_20260805_xe_direct_rejoins.hex")
                .lines()
                .filter(|line| !line.trim().is_empty())
                .enumerate()
                .map(|(index, line)| {
                    let (rva, bytes) = line
                        .split_once(':')
                        .expect("current XeDecrypt rejoin fixture contains an RVA and bytes");
                    ExecutableSection {
                        name: format!(".text.xe-direct-rejoin-{index}"),
                        rva: u32::from_str_radix(rva, 16).expect("fixture RVA"),
                        bytes: parse_hex_fixture(bytes),
                    }
                }),
        );
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 0x6A70_5790,
                image_size: 0x19C6_6000,
            },
            sections,
            writable_sections: vec![],
        };

        let decoded = catalog.decode_all(&module).unwrap();

        assert_eq!(
            decoded.pattern_accounting(PatternTargetKind::XeDecrypt),
            BTreeMap::from([("tslgame-xedecrypt-direct-cold-consumers-v4".into(), (14, 1))])
        );
        assert_eq!(
            decoded.xe_decrypt_storage_candidates(),
            BTreeSet::from([DecodedXeDecryptStorageCandidate {
                routine_storage_rva: 0x1056_5A28,
            }])
        );
    }

    #[test]
    fn repository_gnames_catalog_replays_the_current_inline_unreal_names_recipe() {
        let catalog = PatternCatalog::parse_yaml(include_str!("../pattern-catalog.yaml"))
            .unwrap()
            .validate()
            .unwrap();
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 0x6A79_AC3D,
                image_size: 0x1A3C_B000,
            },
            sections: vec![
                ExecutableSection {
                    name: ".text.gnames-consumer".into(),
                    rva: 0x002F_869F,
                    bytes: parse_hex_fixture(include_str!(
                        "../tests/fixtures/pinned_sdk/current_20260812_gnames_consumer.hex"
                    )),
                },
                ExecutableSection {
                    name: ".text.gnames-accessor".into(),
                    rva: 0x027F_06F0,
                    bytes: parse_hex_fixture(include_str!(
                        "../tests/fixtures/pinned_sdk/current_20260812_gnames_accessor.hex"
                    )),
                },
            ],
            writable_sections: vec![],
        };

        let decoded = catalog.decode_all(&module).unwrap();

        assert_eq!(
            decoded.pattern_accounting(PatternTargetKind::GNames),
            BTreeMap::from([
                ("tslgame-gnames-unreal-names-accessor-v2".into(), (1, 1)),
                // 2608.1.2.7 helper-indirection alternative: the same consumer
                // AOB matches this 0x6A79AC3D inline accessor (raw 1) but decodes
                // no helper recipe here (0); it recovers the recipe live on 6A8C1594.
                (
                    "tslgame-gnames-unreal-names-accessor-helper-v1".into(),
                    (1, 0)
                ),
            ])
        );
        assert_eq!(decoded.gnames_root_recipes().len(), 1);
    }

    #[test]
    fn research_init_is_a_structurally_valid_but_explicitly_incomplete_draft() {
        let draft = ResearchCatalogDraft::from_repository_research().unwrap();
        assert_eq!(draft.catalog().entries().len(), 3);
        assert_eq!(
            draft.missing_capture_targets(),
            vec![
                PatternTargetKind::GObjects,
                PatternTargetKind::UObjectLayout,
                PatternTargetKind::ReflectionLayout,
                PatternTargetKind::ProjectileWarning,
                PatternTargetKind::LastUpdateVelocity,
                PatternTargetKind::ItemDefinition,
            ]
        );
        let error = draft
            .catalog()
            .require_capture_coverage()
            .expect_err("research must not fabricate unresolved catalog families")
            .to_string();
        assert!(error.contains("g_objects"));
        assert!(error.contains("u_object_layout"));
        assert!(error.contains("reflection_layout"));
        assert!(error.contains("projectile_warning"));
        assert!(error.contains("last_update_velocity"));
        assert!(error.contains("item_definition"));
        assert!(draft.catalog().entries().iter().all(|entry| {
            !entry.aob.contains("0x")
                && !entry.id.contains('.')
                && entry.max_matches <= MAX_PATTERN_MATCHES
        }));
    }

    #[test]
    fn research_init_round_trips_and_never_overwrites_operator_work() {
        let root = std::env::temp_dir().join(format!(
            "dumper_pattern_catalog_init_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = root.join("pattern-catalog.yaml");
        let draft = ResearchCatalogDraft::from_repository_research().unwrap();
        draft.write_new(&path).unwrap();
        let loaded = ValidatedPatternCatalog::load(&path).unwrap();
        assert_eq!(loaded, draft.catalog().clone());

        let error = draft
            .write_new(&path)
            .expect_err("init must not overwrite an existing catalog");
        assert!(format!("{error:#}").contains("never overwritten"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), draft.source());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn research_probe_rejects_a_seed_that_no_longer_decodes_current_instructions() {
        let decoded = DecodedPatternCatalog {
            entries: vec![DecodedCatalogEntry {
                id: "stale-research-seed".into(),
                target: PatternTargetKind::GObjects,
                decoder: PatternDecoderKind::GObjectsStorageV1,
                decoded: DecodedCandidateCatalog {
                    pattern_family_id: "stale-research-seed".into(),
                    raw_site_count: 0,
                    decoded_candidate_count: 0,
                    raw_site_rvas: vec![],
                    candidates: vec![],
                },
                xe_decrypt_storage_candidates: vec![],
                gnames_root_recipes: vec![],
            }],
        };
        let error = decoded
            .require_every_entry_decoded()
            .expect_err("a zero-match seed must stop probed initialization")
            .to_string();
        assert!(error.contains("stale-research-seed"));
        assert!(error.contains("no decodable current-module candidate"));
    }

    #[test]
    fn catalog_rejects_static_or_executable_shapes_before_any_capture() {
        for forbidden in ["rva: 123", "offset: 16", "script: return 1", "fallback: 0"] {
            let source = complete_catalog().replacen(
                "max_matches: 4",
                &format!("max_matches: 4\n    {forbidden}"),
                1,
            );
            assert!(PatternCatalog::parse_yaml(&source).is_err(), "{forbidden}");
        }
    }

    #[test]
    fn catalog_rejects_duplicate_ids_unknown_kinds_and_decoder_mismatches() {
        let duplicate = complete_catalog().replace("gnames-primary", "xe-primary");
        assert!(
            PatternCatalog::parse_yaml(&duplicate)
                .unwrap()
                .validate()
                .is_err()
        );

        let unknown_target = complete_catalog().replace("xe_decrypt", "unknown_target");
        assert!(PatternCatalog::parse_yaml(&unknown_target).is_err());

        let mismatch = complete_catalog().replace(
            "decoder: xe_decrypt_storage_v1",
            "decoder: gnames_unreal_names_accessor_v1",
        );
        assert!(
            PatternCatalog::parse_yaml(&mismatch)
                .unwrap()
                .validate()
                .is_err()
        );

        // The catalog is a closed policy interface.  Convenient spellings are
        // aliases in disguise and would make a review unable to tell exactly
        // which vocabulary was accepted.
        let target_alias = complete_catalog().replace("xe_decrypt", "xedecrypt");
        assert!(PatternCatalog::parse_yaml(&target_alias).is_err());
        let decoder_alias =
            complete_catalog().replace("xe_decrypt_storage_v1", "xedecrypt_storage_v1");
        assert!(PatternCatalog::parse_yaml(&decoder_alias).is_err());
        let retired_gnames_decoder =
            complete_catalog().replace("gnames_unreal_names_accessor_v1", "g_names_storage_v1");
        assert!(PatternCatalog::parse_yaml(&retired_gnames_decoder).is_err());
    }

    #[test]
    fn decode_all_canonicalizes_equivalent_rip_targets_across_sites() {
        let catalog = PatternCatalog::parse_yaml(&complete_catalog())
            .unwrap()
            .validate()
            .unwrap();
        let mut bytes = vec![0x90; 0x40];
        for start in [0x00usize, 0x10] {
            bytes[start..start + 3].copy_from_slice(&[0x48, 0x8B, 0x15]);
            let target = 0x30i64;
            let displacement = target - (start as i64 + 7);
            bytes[start + 3..start + 7].copy_from_slice(&(displacement as i32).to_le_bytes());
        }
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x1000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0,
                bytes,
            }],
            writable_sections: vec![],
        };
        let decoded = catalog.decode_all(&module).unwrap();
        assert_eq!(decoded.raw_site_count(PatternTargetKind::GObjects), 2);
        assert_eq!(
            decoded.rip_relative_targets(PatternTargetKind::GObjects),
            BTreeSet::from([0x30])
        );
    }

    #[test]
    fn gnames_accessor_sites_canonicalize_to_one_root_recipe() {
        let catalog = PatternCatalog::parse_yaml(&format!(
            r#"
schema_version: 1
patterns:
  - id: gnames-accessor
    target: g_names
    aob: "{VERIFIED_GNAMES_CONSUMER_AOB}"
    decoder: gnames_unreal_names_accessor_v1
    max_matches: 4
"#
        ))
        .unwrap()
        .validate()
        .unwrap();
        let mut bytes = vec![0x90; 0x400];
        write_gnames_consumer(&mut bytes, 0x00, 0x100, [0x48, 0x8B, 0xF0]);
        write_gnames_consumer(&mut bytes, 0x40, 0x100, [0x4C, 0x8B, 0xE0]);
        write_gnames_root_accessor(&mut bytes, 0x100, 0x300, 0x320);
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x1000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0,
                bytes,
            }],
            writable_sections: vec![],
        };

        let decoded = catalog.decode_all(&module).unwrap();

        assert_eq!(decoded.raw_site_count(PatternTargetKind::GNames), 2);
        assert_eq!(
            decoded.decoded_candidate_count(PatternTargetKind::GNames),
            1
        );
        assert_eq!(
            decoded.gnames_root_recipes(),
            BTreeSet::from([DecodedGNamesRootRecipe {
                storage_rva: 0x300,
                steps: vec![
                    DecodedGNamesXeStep {
                        key: 0x483E_CE07,
                        routine_storage_rva: 0x320,
                        dereference_after: true,
                    },
                    DecodedGNamesXeStep {
                        key: 0x483E_CE5E,
                        routine_storage_rva: 0x320,
                        dereference_after: true,
                    },
                    DecodedGNamesXeStep {
                        key: 0x483E_CE79,
                        routine_storage_rva: 0x320,
                        dereference_after: false,
                    },
                ],
            }])
        );
    }

    #[test]
    fn gnames_accessor_follows_bounded_guarded_decrypt_paths() {
        let catalog = PatternCatalog::parse_yaml(&format!(
            r#"
schema_version: 1
patterns:
  - id: gnames-accessor
    target: g_names
    aob: "{VERIFIED_GNAMES_CONSUMER_AOB}"
    decoder: gnames_unreal_names_accessor_v1
    max_matches: 4
"#
        ))
        .unwrap()
        .validate()
        .unwrap();
        let mut bytes = vec![0x90; 0x400];
        write_gnames_consumer(&mut bytes, 0, 0x100, [0x48, 0x8B, 0xF0]);
        write_branched_gnames_root_accessor(&mut bytes, 0x100, 0x300, 0x320);
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x1000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0,
                bytes,
            }],
            writable_sections: vec![],
        };

        let decoded = catalog.decode_all(&module).unwrap();

        assert_eq!(
            decoded.decoded_candidate_count(PatternTargetKind::GNames),
            1
        );
        assert_eq!(decoded.gnames_root_recipes().len(), 1);
    }

    #[test]
    fn gnames_accessor_rejects_a_malformed_retained_result() {
        let catalog = PatternCatalog::parse_yaml(&format!(
            r#"
schema_version: 1
patterns:
  - id: gnames-accessor
    target: g_names
    aob: "{VERIFIED_GNAMES_CONSUMER_AOB}"
    decoder: gnames_unreal_names_accessor_v1
    max_matches: 4
"#
        ))
        .unwrap()
        .validate()
        .unwrap();
        let mut bytes = vec![0x90; 0x400];
        write_gnames_consumer(&mut bytes, 0, 0x100, [0x48, 0x8B, 0xC1]);
        write_gnames_root_accessor(&mut bytes, 0x100, 0x300, 0x320);
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x1000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0,
                bytes,
            }],
            writable_sections: vec![],
        };

        let decoded = catalog.decode_all(&module).unwrap();

        assert_eq!(decoded.raw_site_count(PatternTargetKind::GNames), 1);
        assert_eq!(
            decoded.decoded_candidate_count(PatternTargetKind::GNames),
            0
        );
        assert!(decoded.gnames_root_recipes().is_empty());
    }

    #[test]
    fn gnames_accessors_preserve_distinct_root_recipes() {
        let catalog = PatternCatalog::parse_yaml(&format!(
            r#"
schema_version: 1
patterns:
  - id: gnames-accessor
    target: g_names
    aob: "{VERIFIED_GNAMES_CONSUMER_AOB}"
    decoder: gnames_unreal_names_accessor_v1
    max_matches: 4
"#
        ))
        .unwrap()
        .validate()
        .unwrap();
        let mut bytes = vec![0x90; 0x500];
        write_gnames_consumer(&mut bytes, 0x00, 0x100, [0x48, 0x8B, 0xF0]);
        write_gnames_consumer(&mut bytes, 0x40, 0x200, [0x4C, 0x8B, 0xE0]);
        write_gnames_root_accessor(&mut bytes, 0x100, 0x300, 0x320);
        write_gnames_root_accessor(&mut bytes, 0x200, 0x308, 0x320);
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x1000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0,
                bytes,
            }],
            writable_sections: vec![],
        };

        let decoded = catalog.decode_all(&module).unwrap();

        assert_eq!(decoded.raw_site_count(PatternTargetKind::GNames), 2);
        assert_eq!(
            decoded.decoded_candidate_count(PatternTargetKind::GNames),
            2
        );
        assert_eq!(
            decoded
                .gnames_root_recipes()
                .into_iter()
                .map(|recipe| recipe.storage_rva)
                .collect::<BTreeSet<_>>(),
            BTreeSet::from([0x300, 0x308])
        );
    }
}
