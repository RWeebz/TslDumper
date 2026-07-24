//! Reflection ABI and layout selection from retained registry snapshots.
//!
//! Catalog patterns authorize bounded current-invocation code regions. The V2
//! decoder extracts only member-displacement candidates from those regions;
//! retained GNames/GObjects state assigns roles and must close exactly one
//! complete layout. No registry walk or static build table is available here.

use crate::bootstrap::CapturedModule;
use crate::objects::{ObjectInfo, ObjectSnapshot};
use crate::pattern_catalog::{DecodedPatternCatalog, PatternDecoderKind, PatternTargetKind};
use crate::sdk_snapshot::{
    CandidateAccounting, ReflectionAbi, ReflectionLayoutValue, SemanticAnchor, ValidationEvidence,
    ValidationPredicate,
};
use iced_x86::{Decoder, DecoderOptions, Register};
use std::collections::{BTreeMap, BTreeSet, HashSet};

const MAX_REFLECTION_MEMBER_OFFSET: u32 = 0x400;
const INSTRUCTION_WINDOW: usize = 0xB00;
const MAX_SEMANTIC_SAMPLES: usize = 1_024;
const MAX_LINKED_FIELDS: usize = 16_384;
const CPF_PARM: u64 = 0x80;

#[derive(Debug, Clone)]
pub(crate) struct SelectedReflectionLayout {
    pub value: ReflectionLayoutValue,
    pub accounting: CandidateAccounting,
    pub anchors: Vec<SemanticAnchor>,
    pub validations: Vec<ValidationEvidence>,
}

#[derive(Debug)]
pub(crate) struct ReflectionRoleFailure {
    role: String,
    accounting: CandidateAccounting,
    detail: String,
}

impl ReflectionRoleFailure {
    pub(crate) fn role(&self) -> &str {
        &self.role
    }

    pub(crate) fn accounting(&self) -> &CandidateAccounting {
        &self.accounting
    }
}

impl std::fmt::Display for ReflectionRoleFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.detail)
    }
}

impl std::error::Error for ReflectionRoleFailure {}

#[derive(Debug, Default)]
struct SiteMemberFacts {
    offsets: BTreeSet<u32>,
}

fn section_window(module: &CapturedModule, site_rva: u32) -> Option<(u32, &[u8])> {
    let section = module.sections.iter().find(|section| {
        let end = section
            .rva
            .saturating_add(u32::try_from(section.bytes.len()).unwrap_or(u32::MAX));
        site_rva >= section.rva && site_rva < end
    })?;
    let start = usize::try_from(site_rva.checked_sub(section.rva)?).ok()?;
    let end = start
        .saturating_add(INSTRUCTION_WINDOW)
        .min(section.bytes.len());
    (start < end).then_some((site_rva, &section.bytes[start..end]))
}

fn site_member_facts(module: &CapturedModule, site_rva: u32) -> SiteMemberFacts {
    let Some((ip, bytes)) = section_window(module, site_rva) else {
        return SiteMemberFacts::default();
    };
    let mut decoder = Decoder::with_ip(64, bytes, u64::from(ip), DecoderOptions::NONE);
    let mut offsets = BTreeSet::new();
    while decoder.can_decode() && decoder.position() < INSTRUCTION_WINDOW {
        let instruction = decoder.decode();
        if instruction.is_invalid() {
            break;
        }
        let base = instruction.memory_base();
        if !matches!(base, Register::RIP | Register::RSP | Register::RBP)
            && instruction.memory_displ_size() > 0
            && instruction.memory_displacement64() <= u64::from(MAX_REFLECTION_MEMBER_OFFSET)
        {
            offsets.insert(instruction.memory_displacement64() as u32);
        }
    }
    SiteMemberFacts { offsets }
}

fn decoded_member_candidates(
    module: &CapturedModule,
    entries: &[&crate::pattern_catalog::DecodedCatalogEntry],
) -> anyhow::Result<BTreeSet<u32>> {
    if entries.iter().any(|entry| {
        !matches!(
            entry.decoder,
            PatternDecoderKind::ReflectionLayoutV1 | PatternDecoderKind::ReflectionLayoutV2
        )
    }) {
        anyhow::bail!("reflection selection requires reviewed reflection-layout catalog entries");
    }
    let candidates = entries
        .iter()
        .flat_map(|entry| entry.decoded.raw_site_rvas.iter())
        .flat_map(|site| site_member_facts(module, *site).offsets)
        .collect::<BTreeSet<_>>();
    if candidates.is_empty() {
        anyhow::bail!(
            "catalog-authorized reflection_layout_v2 sites produced no bounded member-displacement candidates"
        );
    }
    Ok(candidates)
}

fn class_is(objects: &ObjectSnapshot, object: &ObjectInfo, names: &[&str]) -> bool {
    objects
        .class_name(object)
        .is_some_and(|class| names.contains(&class))
}

fn is_aggregate(objects: &ObjectSnapshot, object: &ObjectInfo) -> bool {
    class_is(objects, object, &["Class", "ScriptStruct"])
}

fn is_field(objects: &ObjectSnapshot, object: &ObjectInfo) -> bool {
    objects
        .class_name(object)
        .is_some_and(|class| class == "Function" || class.ends_with("Property"))
}

fn is_property(objects: &ObjectSnapshot, object: &ObjectInfo) -> bool {
    objects
        .class_name(object)
        .is_some_and(|class| class.ends_with("Property"))
}

fn cohort(objects: &ObjectSnapshot, predicate: impl Fn(&ObjectInfo) -> bool) -> Vec<&ObjectInfo> {
    objects
        .objects
        .iter()
        .filter(|object| predicate(object))
        .take(MAX_SEMANTIC_SAMPLES)
        .collect()
}

fn require_one<T>(label: &str, candidates: BTreeSet<T>, examined: usize) -> anyhow::Result<T>
where
    T: Ord + std::fmt::Debug,
{
    match candidates.len() {
        0 => Err(ReflectionRoleFailure {
            role: label.into(),
            accounting: CandidateAccounting {
                examined: u32::try_from(examined).unwrap_or(u32::MAX),
                viable: 0,
                accepted: 0,
            },
            detail: format!("reflection-layout role {label} has no closing candidate"),
        }
        .into()),
        1 => Ok(candidates.into_iter().next().expect("one candidate")),
        count => Err(ReflectionRoleFailure {
            role: label.into(),
            accounting: CandidateAccounting {
                examined: u32::try_from(examined).unwrap_or(u32::MAX),
                viable: u32::try_from(count).unwrap_or(u32::MAX),
                accepted: 0,
            },
            detail: format!(
                "reflection-layout role {label} is ambiguous across {count} closing candidates: {candidates:?}"
            ),
        }
        .into()),
    }
}

fn semantic_outlier_budget(sample_count: usize) -> usize {
    (sample_count / 20).max(1)
}

fn acyclic(edges: &BTreeMap<u64, u64>) -> bool {
    for start in edges.keys() {
        let mut seen = HashSet::from([*start]);
        let mut cursor = *start;
        while let Some(next) = edges.get(&cursor).copied() {
            if next == 0 {
                break;
            }
            if !seen.insert(next) {
                return false;
            }
            cursor = next;
        }
    }
    true
}

fn select_aggregate_roles(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
    candidates: &BTreeSet<u32>,
) -> anyhow::Result<(u32, u32, u32)> {
    let aggregates = cohort(objects, |object| is_aggregate(objects, object));
    if aggregates.len() < 2 {
        anyhow::bail!("reflection selection requires at least two retained aggregate objects");
    }
    let aggregate_addresses = aggregates
        .iter()
        .map(|aggregate| aggregate.addr)
        .collect::<HashSet<_>>();
    let owned_properties = cohort(objects, |object| {
        is_property(objects, object) && aggregate_addresses.contains(&object.outer_ptr)
    });

    let super_candidates = candidates
        .iter()
        .copied()
        .filter(|offset| offset % 8 == 0)
        .filter(|offset| {
            let mut non_null = 0usize;
            let mut edges = BTreeMap::new();
            for aggregate in &aggregates {
                let Ok(target) = memory.read_u64(aggregate.addr + u64::from(*offset)) else {
                    return false;
                };
                if target != 0 {
                    non_null += 1;
                    let Some(target_object) = objects.get(target) else {
                        return false;
                    };
                    if !is_aggregate(objects, target_object) {
                        return false;
                    }
                }
                edges.insert(aggregate.addr, target);
            }
            non_null >= 2 && acyclic(&edges)
        })
        .collect();
    let super_offset = require_one("UStruct.SuperStruct", super_candidates, candidates.len())?;

    let alignment_candidates = candidates
        .iter()
        .copied()
        .filter(|offset| offset % 4 == 0 && *offset != super_offset)
        .filter(|offset| {
            aggregates.iter().all(|aggregate| {
                memory
                    .read_u32(aggregate.addr + u64::from(*offset))
                    .is_ok_and(|value| value > 0 && value.is_power_of_two() && value <= 0x1000)
            })
        })
        .collect();
    let alignment_offset = require_one(
        "UStruct.MinAlignment",
        alignment_candidates,
        candidates.len(),
    )?;

    let size_candidates = candidates
        .iter()
        .copied()
        .filter(|offset| offset % 4 == 0 && *offset != super_offset && *offset != alignment_offset)
        .filter(|offset| {
            let mut values = BTreeSet::new();
            let mut sizes_by_owner = BTreeMap::new();
            for aggregate in &aggregates {
                let Ok(value) = memory.read_u32(aggregate.addr + u64::from(*offset)) else {
                    return false;
                };
                let Ok(alignment) = memory.read_u32(aggregate.addr + u64::from(alignment_offset))
                else {
                    return false;
                };
                if value == 0 || value > 0x10_0000 || value < alignment.saturating_mul(2) {
                    return false;
                }
                values.insert(value);
                sizes_by_owner.insert(aggregate.addr, value);
            }
            if values.len() < 2 || owned_properties.len() < 3 {
                return false;
            }

            // In the current UObject-backed reflection ABI, the catalog-authorized
            // PropertiesSize member and legacy UProperty's owner-relative offset occupy
            // the same displacement. This cross-cohort boundary check prevents
            // unrelated small counters from impersonating PropertiesSize.
            let mut field_offsets = BTreeSet::new();
            let mut invalid_properties = 0usize;
            for property in &owned_properties {
                let Some(owner_size) = sizes_by_owner.get(&property.outer_ptr).copied() else {
                    invalid_properties += 1;
                    continue;
                };
                let Ok(field_offset) = memory.read_u32(property.addr + u64::from(*offset)) else {
                    invalid_properties += 1;
                    continue;
                };
                if field_offset < owner_size {
                    field_offsets.insert(field_offset);
                } else {
                    invalid_properties += 1;
                }
            }
            invalid_properties <= semantic_outlier_budget(owned_properties.len())
                && field_offsets.len() >= 2
        })
        .collect();
    let size_offset = require_one("UStruct.PropertiesSize", size_candidates, candidates.len())?;
    Ok((super_offset, size_offset, alignment_offset))
}

fn walk_fields(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
    owner: &ObjectInfo,
    head_offset: u32,
    next_offset: u32,
) -> Option<Vec<u64>> {
    let mut current = memory.read_u64(owner.addr + u64::from(head_offset)).ok()?;
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    while current != 0 {
        if result.len() >= MAX_LINKED_FIELDS || !seen.insert(current) {
            return None;
        }
        let field = objects.get(current)?;
        if field.outer_ptr != owner.addr || !is_field(objects, field) {
            return None;
        }
        result.push(current);
        current = memory.read_u64(current + u64::from(next_offset)).ok()?;
    }
    Some(result)
}

#[derive(Debug)]
struct NextCandidateEvidence {
    offset: u32,
    non_null: usize,
    retained_same_owner: usize,
    omitted: usize,
    retained_wrong: usize,
    read_failed: usize,
}

impl NextCandidateEvidence {
    fn summary(&self) -> String {
        format!(
            "0x{:X}: non_null={}, same_owner={}, omitted={}, wrong={}, read_failed={}",
            self.offset,
            self.non_null,
            self.retained_same_owner,
            self.omitted,
            self.retained_wrong,
            self.read_failed
        )
    }
}

#[derive(Debug)]
struct FieldTraversalEvidence {
    head_offset: u32,
    next_offset: u32,
    omitted: usize,
    nonempty: usize,
    properties: usize,
    functions: usize,
    property_heads: usize,
    function_heads: usize,
    mixed_chains: usize,
}

impl FieldTraversalEvidence {
    fn summary(&self) -> String {
        format!(
            "head=0x{:X}/next=0x{:X}: omitted={}, nonempty={}, properties={}, functions={}, property_heads={}, function_heads={}, mixed_chains={}",
            self.head_offset,
            self.next_offset,
            self.omitted,
            self.nonempty,
            self.properties,
            self.functions,
            self.property_heads,
            self.function_heads,
            self.mixed_chains
        )
    }
}

fn select_field_links(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
    candidates: &BTreeSet<u32>,
) -> anyhow::Result<(u32, u32)> {
    let properties = cohort(objects, |object| is_property(objects, object));
    let aggregates = cohort(objects, |object| is_aggregate(objects, object));
    if properties.len() < 2 || aggregates.len() < 2 {
        anyhow::bail!("reflection selection requires retained fields and aggregates");
    }
    let mut next_candidates = Vec::new();
    let mut next_evidence = Vec::new();
    let minimum_retained_links = (properties.len() / 32).clamp(2, 32);
    for offset in candidates.iter().copied().filter(|offset| offset % 8 == 0) {
        let mut evidence = NextCandidateEvidence {
            offset,
            non_null: 0,
            retained_same_owner: 0,
            omitted: 0,
            retained_wrong: 0,
            read_failed: 0,
        };
        for field in &properties {
            let Ok(next) = memory.read_u64(field.addr + u64::from(offset)) else {
                evidence.read_failed += 1;
                continue;
            };
            if next == 0 {
                continue;
            }
            evidence.non_null += 1;
            let Some(target) = objects.get(next) else {
                evidence.omitted += 1;
                continue;
            };
            if target.outer_ptr == field.outer_ptr && is_field(objects, target) {
                evidence.retained_same_owner += 1;
            } else {
                evidence.retained_wrong += 1;
            }
        }
        if evidence.read_failed == 0
            && evidence.retained_wrong <= (evidence.non_null / 20).max(1)
            && evidence.retained_same_owner >= minimum_retained_links
            && evidence.retained_same_owner.saturating_mul(100)
                >= evidence.non_null.saturating_mul(75)
        {
            next_candidates.push(offset);
        }
        next_evidence.push(evidence);
    }

    let mut pairs = BTreeSet::new();
    let mut traversal_evidence = Vec::new();
    for head_offset in candidates.iter().copied().filter(|offset| offset % 8 == 0) {
        for next_offset in &next_candidates {
            let mut property_count = 0usize;
            let mut function_count = 0usize;
            let mut property_heads = 0usize;
            let mut function_heads = 0usize;
            let mut mixed_chains = 0usize;
            let mut nonempty = 0usize;
            let mut omitted = 0usize;
            for aggregate in &aggregates {
                let Some(fields) =
                    walk_fields(memory, objects, aggregate, head_offset, *next_offset)
                else {
                    omitted += 1;
                    continue;
                };
                nonempty += usize::from(!fields.is_empty());
                if let Some(head) = fields.first().and_then(|address| objects.get(*address)) {
                    let class = objects.class_name(head).unwrap_or_default();
                    property_heads += usize::from(class.ends_with("Property"));
                    function_heads += usize::from(class == "Function");
                }
                let mut chain_has_property = false;
                let mut chain_has_function = false;
                for address in fields {
                    let field = objects.get(address).expect("walk returned retained field");
                    let class = objects.class_name(field).unwrap_or_default();
                    property_count += usize::from(class.ends_with("Property"));
                    function_count += usize::from(class == "Function");
                    chain_has_property |= class.ends_with("Property");
                    chain_has_function |= class == "Function";
                }
                mixed_chains += usize::from(chain_has_property && chain_has_function);
            }
            let omission_budget = (aggregates.len() / 5).max(1);
            traversal_evidence.push(FieldTraversalEvidence {
                head_offset,
                next_offset: *next_offset,
                omitted,
                nonempty,
                properties: property_count,
                functions: function_count,
                property_heads,
                function_heads,
                mixed_chains,
            });
            if omitted <= omission_budget
                && nonempty > 0
                && property_count > 0
                && function_count > 0
                && property_heads > 0
                && function_heads > 0
                && mixed_chains > 0
            {
                pairs.insert((head_offset, *next_offset));
            }
        }
    }
    if pairs.is_empty() {
        let relevant_next = next_evidence
            .iter()
            .filter(|evidence| evidence.non_null > 0)
            .map(NextCandidateEvidence::summary)
            .collect::<Vec<_>>();
        let relevant_traversals = traversal_evidence
            .iter()
            .filter(|evidence| evidence.nonempty > 0)
            .map(FieldTraversalEvidence::summary)
            .collect::<Vec<_>>();
        return Err(ReflectionRoleFailure {
            role: "UStruct.Children/UField.Next".into(),
            accounting: CandidateAccounting {
                examined: traversal_evidence.len().try_into().unwrap_or(u32::MAX),
                viable: 0,
                accepted: 0,
            },
            detail: format!(
                "reflection-layout role UStruct.Children/UField.Next has no closing candidate; next evidence: {relevant_next:?}; nonempty traversal evidence: {relevant_traversals:?}"
            ),
        }
        .into());
    }
    let (children, next) = require_one(
        "UStruct.Children/UField.Next",
        pairs,
        traversal_evidence.len(),
    )?;
    Ok((children, next))
}

fn select_property_base_roles(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
    candidates: &BTreeSet<u32>,
    properties_size: u32,
    min_alignment: u32,
) -> anyhow::Result<(u32, u32, u32, u32)> {
    let properties = cohort(objects, |object| is_property(objects, object));
    if properties.len() < 3 {
        anyhow::bail!("reflection selection requires at least three retained properties");
    }

    let array_candidates = candidates
        .iter()
        .copied()
        .filter(|offset| offset % 4 == 0)
        .filter(|offset| {
            let mut ones = 0usize;
            let mut invalid = 0usize;
            for property in &properties {
                let Ok(array_dim) = memory.read_u32(property.addr + u64::from(*offset)) else {
                    invalid += 1;
                    continue;
                };
                let Ok(element_size) = memory.read_u32(property.addr + u64::from(*offset) + 4)
                else {
                    invalid += 1;
                    continue;
                };
                if (1..=65_536).contains(&array_dim) && (1..=0x10_0000).contains(&element_size) {
                    ones += usize::from(array_dim == 1);
                } else {
                    invalid += 1;
                }
            }
            let plausible = properties.len().saturating_sub(invalid);
            invalid <= (properties.len() / 20).max(1) && ones * 4 >= plausible.saturating_mul(3)
        })
        .collect();
    let array_dim = require_one(
        "UProperty.ArrayDim/ElementSize",
        array_candidates,
        candidates.len(),
    )?;
    let element_size = array_dim + 4;

    let flag_candidates = candidates
        .iter()
        .copied()
        .filter(|offset| offset % 8 == 0)
        .filter(|offset| {
            let mut parameters = 0usize;
            let mut ordinary = 0usize;
            let mut invalid = 0usize;
            for property in &properties {
                let Ok(flags) = memory.read_u64(property.addr + u64::from(*offset)) else {
                    invalid += 1;
                    continue;
                };
                let function_owned = objects
                    .get(property.outer_ptr)
                    .is_some_and(|owner| objects.class_name(owner) == Some("Function"));
                if function_owned {
                    if flags & CPF_PARM != 0 {
                        parameters += 1;
                    } else {
                        invalid += 1;
                    }
                } else if flags & CPF_PARM == 0 {
                    ordinary += 1;
                } else {
                    invalid += 1;
                }
            }
            invalid <= semantic_outlier_budget(properties.len()) && parameters > 0 && ordinary > 0
        })
        .collect();
    let flags = require_one("UProperty.PropertyFlags", flag_candidates, candidates.len())?;

    let offset_candidates = candidates
        .iter()
        .copied()
        .filter(|offset| {
            offset % 4 == 0 && *offset != array_dim && *offset != element_size && *offset != flags
        })
        .filter(|offset| {
            let mut sampled = 0usize;
            let mut nonzero = 0usize;
            let mut invalid = 0usize;
            let mut values = BTreeSet::new();
            for property in &properties {
                let Some(owner) = objects.get(property.outer_ptr) else {
                    continue;
                };
                if !is_aggregate(objects, owner) {
                    continue;
                }
                sampled += 1;
                let (Ok(owner_size), Ok(owner_alignment), Ok(array), Ok(element), Ok(value)) = (
                    memory.read_u32(owner.addr + u64::from(properties_size)),
                    memory.read_u32(owner.addr + u64::from(min_alignment)),
                    memory.read_u32(property.addr + u64::from(array_dim)),
                    memory.read_u32(property.addr + u64::from(element_size)),
                    memory.read_u32(property.addr + u64::from(*offset)),
                ) else {
                    invalid += 1;
                    continue;
                };
                let Some(end) = element
                    .checked_mul(array)
                    .and_then(|span| value.checked_add(span))
                else {
                    invalid += 1;
                    continue;
                };
                let divisor = element.min(owner_alignment).max(1);
                if end <= owner_size && value % divisor == 0 {
                    nonzero += usize::from(value != 0);
                    values.insert(value);
                } else {
                    invalid += 1;
                }
            }
            sampled >= 3
                && invalid <= semantic_outlier_budget(sampled)
                && nonzero > 0
                && values.len() >= 2
        })
        .collect();
    let offset = require_one(
        "UProperty.Offset_Internal",
        offset_candidates,
        candidates.len(),
    )?;
    Ok((array_dim, element_size, flags, offset))
}

fn primary_type_target_matches(
    objects: &ObjectSnapshot,
    property_class: &str,
    target: &ObjectInfo,
) -> bool {
    let target_class = objects.class_name(target).unwrap_or_default();
    match property_class {
        "StructProperty" => target_class == "ScriptStruct",
        "ObjectProperty"
        | "EncryptedObjectProperty"
        | "WeakObjectProperty"
        | "LazyObjectProperty"
        | "SoftObjectProperty"
        | "AssetObjectProperty"
        | "InterfaceProperty"
        | "ClassProperty"
        | "SoftClassProperty"
        | "AssetClassProperty" => target_class == "Class",
        "ByteProperty" => target_class == "Enum",
        "EnumProperty" => target_class == "Enum" || target_class.ends_with("Property"),
        "ArrayProperty" | "SetProperty" | "MapProperty" => target_class.ends_with("Property"),
        _ => false,
    }
}

fn secondary_type_target_matches(
    objects: &ObjectSnapshot,
    property_class: &str,
    target: &ObjectInfo,
) -> bool {
    let target_class = objects.class_name(target).unwrap_or_default();
    match property_class {
        "MapProperty" => target_class.ends_with("Property"),
        "EnumProperty" => target_class == "Enum",
        "ClassProperty" | "SoftClassProperty" | "AssetClassProperty" => target_class == "Class",
        _ => false,
    }
}

fn has_primary_type_role(property_class: &str) -> bool {
    matches!(
        property_class,
        "StructProperty"
            | "ObjectProperty"
            | "EncryptedObjectProperty"
            | "WeakObjectProperty"
            | "LazyObjectProperty"
            | "SoftObjectProperty"
            | "AssetObjectProperty"
            | "InterfaceProperty"
            | "ClassProperty"
            | "SoftClassProperty"
            | "AssetClassProperty"
            | "ByteProperty"
            | "EnumProperty"
            | "ArrayProperty"
            | "SetProperty"
            | "MapProperty"
    )
}

fn has_secondary_type_role(property_class: &str) -> bool {
    matches!(
        property_class,
        "MapProperty"
            | "EnumProperty"
            | "ClassProperty"
            | "SoftClassProperty"
            | "AssetClassProperty"
    )
}

fn select_property_type_roles(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
    candidates: &BTreeSet<u32>,
) -> anyhow::Result<(u32, u32)> {
    let properties = cohort(objects, |object| is_property(objects, object));
    let type_candidates = candidates
        .iter()
        .copied()
        .filter(|offset| offset % 8 == 0)
        .filter(|offset| {
            let mut primary = 0usize;
            let mut secondary = 0usize;
            let mut primary_samples = 0usize;
            let mut secondary_samples = 0usize;
            let mut primary_invalid = 0usize;
            let mut secondary_invalid = 0usize;
            for property in &properties {
                let class = objects.class_name(property).unwrap_or_default();
                if has_primary_type_role(class) {
                    primary_samples += 1;
                    match memory.read_u64(property.addr + u64::from(*offset)) {
                        Ok(0) => {}
                        Ok(raw) => match objects.get(raw) {
                            Some(target) if primary_type_target_matches(objects, class, target) => {
                                primary += 1;
                            }
                            _ => primary_invalid += 1,
                        },
                        Err(_) => primary_invalid += 1,
                    }
                }
                if has_secondary_type_role(class) {
                    secondary_samples += 1;
                    match memory.read_u64(property.addr + u64::from(*offset) + 8) {
                        Ok(0) => {}
                        Ok(raw) => match objects.get(raw) {
                            Some(target)
                                if secondary_type_target_matches(objects, class, target) =>
                            {
                                secondary += 1;
                            }
                            _ => secondary_invalid += 1,
                        },
                        Err(_) => secondary_invalid += 1,
                    }
                }
            }
            primary >= 2
                && secondary >= 1
                && primary_invalid <= semantic_outlier_budget(primary_samples)
                && secondary_invalid <= semantic_outlier_budget(secondary_samples)
        })
        .collect();
    let primary = require_one(
        "UProperty type references",
        type_candidates,
        candidates.len(),
    )?;
    Ok((primary, primary + 8))
}

fn select_bool_roles(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
    candidates: &BTreeSet<u32>,
) -> anyhow::Result<(u32, u32, u32)> {
    let bools = cohort(objects, |object| {
        objects.class_name(object) == Some("BoolProperty")
    });
    if bools.is_empty() {
        anyhow::bail!("reflection selection requires a retained BoolProperty cohort");
    }
    let bases = candidates
        .iter()
        .copied()
        .filter(|offset| {
            let mut valid = 0usize;
            let mut invalid = 0usize;
            for property in &bools {
                let Ok(raw) = memory.read_bytes(property.addr + u64::from(*offset), 4) else {
                    invalid += 1;
                    continue;
                };
                let field_size = raw[0];
                let byte_offset = raw[1];
                let byte_mask = raw[2];
                let field_mask = raw[3];
                if (1..=8).contains(&field_size)
                    && byte_offset < field_size
                    && byte_mask.is_power_of_two()
                    && (field_mask.is_power_of_two() || field_mask == u8::MAX)
                {
                    valid += 1;
                } else {
                    invalid += 1;
                }
            }
            valid > 0 && invalid <= semantic_outlier_budget(bools.len())
        })
        .collect();
    let base = require_one("UBoolProperty mask tuple", bases, candidates.len())?;
    Ok((base + 1, base + 2, base + 3))
}

fn select_enum_roles(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
    names: &crate::names::GNames,
    candidates: &BTreeSet<u32>,
) -> anyhow::Result<(u32, u32)> {
    let enums = cohort(objects, |object| objects.class_name(object) == Some("Enum"));
    if enums.is_empty() {
        anyhow::bail!("reflection selection requires a retained UEnum cohort");
    }
    let mut pairs = BTreeSet::new();
    for offset in candidates.iter().copied().filter(|offset| offset % 8 == 0) {
        for name_index_offset in [0u32, 4] {
            let mut nonempty = 0usize;
            let mut non_none = 0usize;
            let mut invalid = 0usize;
            for enumeration in &enums {
                let (Ok(data), Ok(count), Ok(capacity)) = (
                    memory.read_u64(enumeration.addr + u64::from(offset)),
                    memory.read_u32(enumeration.addr + u64::from(offset) + 8),
                    memory.read_u32(enumeration.addr + u64::from(offset) + 12),
                ) else {
                    invalid += 1;
                    continue;
                };
                if count > 65_536 || capacity < count {
                    invalid += 1;
                    continue;
                }
                if count == 0 {
                    continue;
                }
                if data == 0 {
                    invalid += 1;
                    continue;
                }
                let mut sample_non_none = 0usize;
                let mut sample_valid = true;
                for index in 0..count.min(32) {
                    let Some(entry) = u64::from(index)
                        .checked_mul(16)
                        .and_then(|delta| data.checked_add(delta))
                    else {
                        sample_valid = false;
                        break;
                    };
                    let Ok(name_index) = memory.read_u32(entry + u64::from(name_index_offset))
                    else {
                        sample_valid = false;
                        break;
                    };
                    let Some(name) = names.cached(name_index as i32) else {
                        sample_valid = false;
                        break;
                    };
                    sample_non_none += usize::from(name != "None");
                }
                if sample_valid {
                    nonempty += 1;
                    non_none += sample_non_none;
                } else {
                    invalid += 1;
                }
            }
            if invalid <= semantic_outlier_budget(enums.len()) && nonempty > 0 && non_none > 0 {
                pairs.insert((offset, name_index_offset));
            }
        }
    }
    require_one(
        "UEnum.Names/name-index",
        pairs,
        candidates.len().saturating_mul(2),
    )
}

fn select_function_flags(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
    candidates: &BTreeSet<u32>,
    properties_size: u32,
    min_alignment: u32,
) -> anyhow::Result<u32> {
    let functions = cohort(objects, |object| {
        objects.class_name(object) == Some("Function")
    });
    if functions.is_empty() {
        anyhow::bail!("reflection selection requires a retained UFunction cohort");
    }
    let flag_candidates = candidates
        .iter()
        .copied()
        .filter(|offset| offset % 4 == 0 && *offset != properties_size && *offset != min_alignment)
        .filter(|offset| {
            let mut nonzero = 0usize;
            let mut invalid = 0usize;
            for function in &functions {
                match memory.read_u32(function.addr + u64::from(*offset)) {
                    Ok(value) if value <= 0x0FFF_FFFF => {
                        nonzero += usize::from(value != 0);
                    }
                    _ => invalid += 1,
                }
            }
            let plausible = functions.len().saturating_sub(invalid);
            invalid <= semantic_outlier_budget(functions.len()) && nonzero * 2 >= plausible
        })
        .collect();
    require_one("UFunction.FunctionFlags", flag_candidates, candidates.len())
}

#[cfg(test)]
const LEGACY_V1_LAYOUT_MEMBERS: usize = 18;

#[cfg(test)]
fn legacy_v1_layout(offsets: &[u32]) -> ReflectionLayoutValue {
    ReflectionLayoutValue {
        abi: ReflectionAbi::UObjectBacked,
        ufield_next: offsets[0],
        ustruct_children: offsets[1],
        ustruct_child_properties: offsets[2],
        ustruct_properties_size: offsets[3],
        ustruct_min_alignment: offsets[4],
        ustruct_super: offsets[5],
        uproperty_array_dim: offsets[6],
        uproperty_element_size: offsets[7],
        uproperty_flags: offsets[8],
        property_offset_storage: offsets[9],
        property_offset_encoding: crate::engine::PropertyOffsetEncoding::Plain,
        uproperty_type_data: offsets[10],
        uproperty_type_data_2: offsets[11],
        bool_byte_offset: offsets[12],
        bool_byte_mask: offsets[13],
        bool_field_mask: offsets[14],
        uenum_names: offsets[15],
        uenum_name_index: offsets[16],
        ufunction_flags: offsets[17],
    }
}

#[cfg(test)]
fn legacy_v1_candidate_closes(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
    layout: &ReflectionLayoutValue,
) -> bool {
    let aggregates = cohort(objects, |object| is_aggregate(objects, object));
    aggregates.len() >= 2
        && aggregates.iter().all(|aggregate| {
            let Ok(size) =
                memory.read_u32(aggregate.addr + u64::from(layout.ustruct_properties_size))
            else {
                return false;
            };
            let Ok(alignment) =
                memory.read_u32(aggregate.addr + u64::from(layout.ustruct_min_alignment))
            else {
                return false;
            };
            size > 0
                && size <= 0x10_0000
                && alignment > 0
                && alignment.is_power_of_two()
                && alignment <= 0x1000
        })
}

#[cfg(test)]
fn select_legacy_v1(
    memory: &impl crate::memory::MemoryReader,
    module: &CapturedModule,
    entries: &[&crate::pattern_catalog::DecodedCatalogEntry],
    objects: &ObjectSnapshot,
) -> anyhow::Result<SelectedReflectionLayout> {
    let mut examined = 0u32;
    let mut candidates = BTreeMap::<Vec<u32>, Vec<String>>::new();
    for entry in entries {
        for site_rva in &entry.decoded.raw_site_rvas {
            let offsets = site_member_facts(module, *site_rva)
                .offsets
                .into_iter()
                .collect::<Vec<_>>();
            for window in offsets.windows(LEGACY_V1_LAYOUT_MEMBERS) {
                examined = examined.saturating_add(1);
                let layout = legacy_v1_layout(window);
                if legacy_v1_candidate_closes(memory, objects, &layout) {
                    candidates
                        .entry(window.to_vec())
                        .or_default()
                        .push(entry.id.clone());
                }
            }
        }
    }
    if candidates.len() != 1 {
        anyhow::bail!(
            "reviewed reflection_layout_v1 grammar produced {} complete ordered layouts (expected one)",
            candidates.len()
        );
    }
    let offsets = candidates.into_keys().next().expect("one V1 layout");
    let raw_sites = entries
        .iter()
        .map(|entry| entry.decoded.raw_site_count)
        .sum::<u32>();
    let mut anchors = entries
        .iter()
        .map(|entry| SemanticAnchor::PatternCandidate {
            pattern_id: entry.id.clone(),
            raw_match_count: entry.decoded.raw_site_count,
            decoded_target_count: entry.decoded.decoded_candidate_count,
        })
        .collect::<Vec<_>>();
    anchors.extend([
        SemanticAnchor::AggregateGraphConsistency,
        SemanticAnchor::PropertyBoundaryConsistency,
    ]);
    Ok(SelectedReflectionLayout {
        value: legacy_v1_layout(&offsets),
        accounting: CandidateAccounting {
            examined: examined.max(raw_sites),
            viable: 1,
            accepted: 1,
        },
        anchors,
        validations: vec![
            ValidationEvidence {
                predicate: ValidationPredicate::LinkedListAcyclic,
                sample_count: 1,
                passed_count: 1,
                detail: "one reviewed legacy ordered reflection grammar closed".into(),
            },
            ValidationEvidence {
                predicate: ValidationPredicate::PropertyInsideAggregate,
                sample_count: 1,
                passed_count: 1,
                detail: "legacy ordered properties-size/alignment roles closed across retained aggregates".into(),
            },
        ],
    })
}

/// Select one complete reflection ABI/layout from catalog-authorized code and
/// retained state. Every role fails closed when absent or ambiguous.
pub(crate) fn select_from_catalog(
    memory: &impl crate::memory::MemoryReader,
    module: &CapturedModule,
    catalog: &DecodedPatternCatalog,
    names: &crate::names::GNames,
    objects: &ObjectSnapshot,
) -> anyhow::Result<SelectedReflectionLayout> {
    let entries = catalog
        .entries_for(PatternTargetKind::ReflectionLayout)
        .collect::<Vec<_>>();
    if entries.is_empty() {
        anyhow::bail!("validated Pattern Catalog has no reflection-layout alternatives");
    }
    if names.cached_entries().is_empty() || objects.objects.is_empty() {
        anyhow::bail!(
            "reflection selection requires the retained complete GNames and GObjects snapshots"
        );
    }

    if entries
        .iter()
        .all(|entry| entry.decoder == PatternDecoderKind::ReflectionLayoutV1)
    {
        #[cfg(test)]
        {
            return select_legacy_v1(memory, module, &entries, objects);
        }
        #[cfg(not(test))]
        anyhow::bail!(
            "legacy ordered reflection_layout_v1 is test-only; production requires semantic reflection_layout_v2"
        );
    }
    if entries
        .iter()
        .any(|entry| entry.decoder != PatternDecoderKind::ReflectionLayoutV2)
    {
        anyhow::bail!("reflection catalog cannot mix ordered V1 and semantic V2 decoder grammars");
    }

    let candidates = decoded_member_candidates(module, &entries)?;
    let (super_offset, properties_size, min_alignment) =
        select_aggregate_roles(memory, objects, &candidates)?;
    let (children, field_next) = select_field_links(memory, objects, &candidates)?;
    let (array_dim, element_size, property_flags, property_offset) =
        select_property_base_roles(memory, objects, &candidates, properties_size, min_alignment)?;
    let (type_data, type_data_2) = select_property_type_roles(memory, objects, &candidates)?;
    let (bool_byte_offset, bool_byte_mask, bool_field_mask) =
        select_bool_roles(memory, objects, &candidates)?;
    let (enum_names, enum_name_index) = select_enum_roles(memory, objects, names, &candidates)?;
    let function_flags =
        select_function_flags(memory, objects, &candidates, properties_size, min_alignment)?;

    let value = ReflectionLayoutValue {
        abi: ReflectionAbi::UObjectBacked,
        ufield_next: field_next,
        ustruct_children: children,
        // This build's UObject-backed legacy ABI exposes properties and
        // functions through the same UField Children chain. A separate
        // PropertyLink chain exists but uses a different next member and is
        // deliberately not consumed as ChildProperties.
        ustruct_child_properties: children,
        ustruct_properties_size: properties_size,
        ustruct_min_alignment: min_alignment,
        ustruct_super: super_offset,
        uproperty_array_dim: array_dim,
        uproperty_element_size: element_size,
        uproperty_flags: property_flags,
        property_offset_storage: property_offset,
        property_offset_encoding: crate::engine::PropertyOffsetEncoding::Plain,
        uproperty_type_data: type_data,
        uproperty_type_data_2: type_data_2,
        bool_byte_offset,
        bool_byte_mask,
        bool_field_mask,
        uenum_names: enum_names,
        uenum_name_index: enum_name_index,
        ufunction_flags: function_flags,
    };

    let raw_sites = entries
        .iter()
        .map(|entry| entry.decoded.raw_site_count)
        .sum::<u32>();
    let decoded_targets = entries
        .iter()
        .map(|entry| entry.decoded.decoded_candidate_count)
        .sum::<u32>();
    let mut anchors = entries
        .iter()
        .map(|entry| SemanticAnchor::PatternCandidate {
            pattern_id: entry.id.clone(),
            raw_match_count: entry.decoded.raw_site_count,
            decoded_target_count: entry.decoded.decoded_candidate_count,
        })
        .collect::<Vec<_>>();
    anchors.extend([
        SemanticAnchor::AggregateGraphConsistency,
        SemanticAnchor::PropertyBoundaryConsistency,
    ]);
    Ok(SelectedReflectionLayout {
        value,
        accounting: CandidateAccounting {
            examined: u32::try_from(candidates.len())
                .unwrap_or(u32::MAX)
                .max(raw_sites)
                .max(decoded_targets),
            viable: 1,
            accepted: 1,
        },
        anchors,
        validations: vec![
            ValidationEvidence {
                predicate: ValidationPredicate::LinkedListAcyclic,
                sample_count: 1,
                passed_count: 1,
                detail: "one catalog-derived UObject-backed Children/Next pair closes acyclically through retained exact-owner fields".into(),
            },
            ValidationEvidence {
                predicate: ValidationPredicate::PropertyInsideAggregate,
                sample_count: 1,
                passed_count: 1,
                detail: "one complete catalog-derived reflection layout closes aggregate, property, bool, enum, type-reference, and function cohorts".into(),
            },
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bootstrap::ExecutableSection;
    use crate::decrypt::PointerDecrypt;
    use crate::engine::ModuleIdentity;
    use crate::memory::FakeMemory;
    use crate::pattern_catalog::PatternCatalog;

    struct IdentityDecrypt;

    impl PointerDecrypt for IdentityDecrypt {
        fn decrypt_ptr(&self, value: u64) -> u64 {
            value
        }
    }

    fn parse_hex(source: &str) -> Vec<u8> {
        source
            .split_whitespace()
            .map(|byte| u8::from_str_radix(byte, 16).expect("valid fixture byte"))
            .collect()
    }

    fn current_build_module() -> CapturedModule {
        let mut linker = parse_hex(include_str!(
            "../tests/fixtures/reflection_layout/current_build_20260724_site.hex"
        ));
        linker.extend(parse_hex(include_str!(
            "../tests/fixtures/reflection_layout/current_build_20260724_linker_tail.hex"
        )));
        CapturedModule {
            identity: ModuleIdentity {
                timestamp: 0x6A59_CC87,
                image_size: 0x19CE_9000,
            },
            sections: vec![
                ExecutableSection {
                    name: ".text".into(),
                    rva: 0,
                    bytes: linker,
                },
                ExecutableSection {
                    name: ".text.ctor".into(),
                    rva: 0x2000,
                    bytes: parse_hex(include_str!(
                        "../tests/fixtures/reflection_layout/current_build_20260724_initializer.hex"
                    )),
                },
            ],
            writable_sections: Vec::new(),
        }
    }

    fn reflection_catalog(module: &CapturedModule) -> DecodedPatternCatalog {
        let catalog = PatternCatalog::parse_yaml(include_str!("../pattern-catalog.yaml"))
            .expect("parse repository Pattern Catalog");
        let reflection_entries = catalog
            .patterns
            .into_iter()
            .filter(|entry| entry.target == PatternTargetKind::ReflectionLayout)
            .collect::<Vec<_>>();
        assert_eq!(reflection_entries.len(), 2);
        PatternCatalog {
            schema_version: catalog.schema_version,
            patterns: reflection_entries,
        }
        .validate()
        .expect("validate reflection replay catalog")
        .decode_all(module)
        .expect("decode current-build reflection sites")
    }

    fn retained_names(memory: &mut FakeMemory) -> crate::names::GNames {
        let module_base = 0x1000_0000;
        let global_rva = 0x2000;
        let root = 0x5000_0000;
        let chunks = 0x5000_1000;
        let block = 0x5000_2000;
        let none = 0x5000_3000;
        let variant = 0x5000_4000;
        memory.write_u64(module_base + global_rva, root);
        memory.write_u64(root + 0x10, chunks);
        memory.write_u64(chunks, block);
        memory.write_u64(block, none);
        memory.write_u64(block + 8, variant);
        let mut entry = vec![0u8; 16 + 512];
        entry[16..20].copy_from_slice(b"None");
        memory.write(none, &entry);
        entry.fill(0);
        entry[16..23].copy_from_slice(b"Variant");
        memory.write(variant, &entry);
        let names = crate::names::GNames::initialize_with_metadata(
            memory,
            &IdentityDecrypt,
            module_base,
            global_rva as u32,
            4,
            &[],
            0x10,
            2,
            1,
        )
        .expect("initialize retained names fixture");
        names
            .walk(memory, &IdentityDecrypt, 2)
            .expect("complete retained names fixture walk");
        names
    }

    fn retained_objects(memory: &mut FakeMemory) -> ObjectSnapshot {
        let mut next_index = 0;
        let mut make = |addr, class_ptr, name: &str, outer_ptr| {
            let object = ObjectInfo {
                addr,
                index: next_index,
                class_ptr,
                name: name.into(),
                outer_ptr,
                field_next: 0,
            };
            next_index += 1;
            object
        };
        let class = make(0x6000_0000, 0x6000_0000, "Class", 0);
        let script_struct_class = make(0x6000_1000, class.addr, "ScriptStruct", 0);
        let function_class = make(0x6000_2000, class.addr, "Function", 0);
        let enum_class = make(0x6000_3000, class.addr, "Enum", 0);
        let int_property_class = make(0x6000_4000, class.addr, "IntProperty", 0);
        let bool_property_class = make(0x6000_5000, class.addr, "BoolProperty", 0);
        let struct_property_class = make(0x6000_6000, class.addr, "StructProperty", 0);
        let map_property_class = make(0x6000_7000, class.addr, "MapProperty", 0);
        let owner = make(0x6100_0000, class.addr, "Owner", 0);
        let struct_type = make(0x6100_1000, script_struct_class.addr, "Value", 0);
        let property = make(0x6200_0000, int_property_class.addr, "Count", owner.addr);
        let bool_property = make(0x6200_1000, bool_property_class.addr, "Enabled", owner.addr);
        let struct_property = make(
            0x6200_2000,
            struct_property_class.addr,
            "Payload",
            owner.addr,
        );
        let map_property = make(0x6200_3000, map_property_class.addr, "Mapping", owner.addr);
        let function = make(0x6300_0000, function_class.addr, "Invoke", owner.addr);
        let direct_function = make(
            0x6300_2000,
            function_class.addr,
            "DirectInvoke",
            struct_type.addr,
        );
        let parameter = make(0x6300_1000, int_property_class.addr, "Input", function.addr);
        let enumeration = make(0x6400_0000, enum_class.addr, "Mode", 0);
        let objects = vec![
            class.clone(),
            script_struct_class.clone(),
            function_class,
            enum_class,
            int_property_class,
            bool_property_class,
            struct_property_class,
            map_property_class,
            owner.clone(),
            struct_type.clone(),
            property.clone(),
            bool_property.clone(),
            struct_property.clone(),
            map_property.clone(),
            function.clone(),
            direct_function.clone(),
            parameter.clone(),
            enumeration.clone(),
        ];
        for object in &objects {
            memory.write(object.addr, &vec![0u8; 0x200]);
        }

        let aggregate_addresses = objects
            .iter()
            .filter(|object| {
                object.class_ptr == class.addr || object.class_ptr == script_struct_class.addr
            })
            .map(|object| object.addr)
            .collect::<Vec<_>>();
        for (index, address) in aggregate_addresses.iter().enumerate() {
            memory.write_u64(
                *address + 0x38,
                index
                    .checked_sub(1)
                    .map_or(0, |previous| aggregate_addresses[previous]),
            );
            memory.write_u32(*address + 0x50, 0x100 + index as u32 * 0x10);
            memory.write_u32(*address + 0xD0, 8);
        }
        memory.write_u64(owner.addr + 0x70, property.addr);
        memory.write_u64(struct_type.addr + 0x70, direct_function.addr);
        memory.write_u64(property.addr + 0x30, bool_property.addr);
        memory.write_u64(bool_property.addr + 0x30, struct_property.addr);
        memory.write_u64(struct_property.addr + 0x30, map_property.addr);
        memory.write_u64(map_property.addr + 0x30, function.addr);
        memory.write_u64(function.addr + 0x70, parameter.addr);

        for (property, element_size, offset, flags) in [
            (&property, 4u32, 0x20u32, 0u64),
            (&bool_property, 1, 0x24, 0),
            (&struct_property, 8, 0x28, 0),
            (&map_property, 16, 0x30, 0),
            (&parameter, 4, 0, CPF_PARM),
        ] {
            memory.write_u32(property.addr + 0x38, 1);
            memory.write_u32(property.addr + 0x3C, element_size);
            memory.write_u64(property.addr + 0x48, flags);
            memory.write_u32(property.addr + 0x50, offset);
        }
        memory.write(bool_property.addr + 0x90, &[1, 0, 1, 1]);
        memory.write_u64(struct_property.addr + 0x90, struct_type.addr);
        memory.write_u64(map_property.addr + 0x90, property.addr);
        memory.write_u64(map_property.addr + 0x98, bool_property.addr);
        memory.write_u32(function.addr + 0x50, 0x40);
        memory.write_u32(function.addr + 0xD0, 8);
        memory.write_u32(function.addr + 0x124, 0x400);
        memory.write_u32(direct_function.addr + 0x124, 0x400);

        let enum_data = 0x7000_0000;
        memory.write_u64(enumeration.addr + 0x48, enum_data);
        memory.write_u32(enumeration.addr + 0x50, 1);
        memory.write_u32(enumeration.addr + 0x54, 1);
        memory.write_u32(enum_data, 1);
        memory.write_u32(enum_data + 4, 0);
        memory.write_u64(enum_data + 8, 7);
        ObjectSnapshot::from_objects(objects)
    }

    #[test]
    fn current_build_replay_selects_one_complete_reflection_layout() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("current-build replay must select one complete reflection ABI/layout");

        assert_eq!(selected.accounting.accepted, 1);
        assert_eq!(selected.value.ufield_next, 0x30);
        assert_eq!(selected.value.ustruct_children, 0x70);
        assert_eq!(selected.value.ustruct_child_properties, 0x70);
        assert_eq!(selected.value.ustruct_properties_size, 0x50);
        assert_eq!(selected.value.ustruct_min_alignment, 0xD0);
        assert_eq!(selected.value.ustruct_super, 0x38);
        assert_eq!(selected.value.uproperty_array_dim, 0x38);
        assert_eq!(selected.value.uproperty_element_size, 0x3C);
        assert_eq!(selected.value.uproperty_flags, 0x48);
        assert_eq!(selected.value.property_offset_storage, 0x50);
        assert_eq!(
            selected.value.property_offset_encoding,
            crate::engine::PropertyOffsetEncoding::Plain
        );
        assert_eq!(selected.value.uproperty_type_data, 0x90);
        assert_eq!(selected.value.uproperty_type_data_2, 0x98);
        assert_eq!(selected.value.bool_byte_offset, 0x91);
        assert_eq!(selected.value.bool_byte_mask, 0x92);
        assert_eq!(selected.value.bool_field_mask, 0x93);
        assert_eq!(selected.value.uenum_names, 0x48);
        assert_eq!(selected.value.uenum_name_index, 0);
        assert_eq!(selected.value.ufunction_flags, 0x124);
    }

    #[test]
    fn unrelated_aggregate_counter_cannot_impersonate_properties_size() {
        let mut module = current_build_module();
        module.sections[0]
            .bytes
            .extend_from_slice(&[0x8B, 0x81, 0x80, 0x02, 0x00, 0x00]);
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        for (index, aggregate) in objects
            .objects
            .iter()
            .filter(|object| is_aggregate(&objects, object))
            .enumerate()
        {
            memory.write_u32(aggregate.addr + 0x280, 0x200 + index as u32 * 8);
        }

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("unrelated aggregate counters must not close PropertiesSize");
        assert_eq!(selected.value.ustruct_properties_size, 0x50);
    }

    #[test]
    fn unlinked_field_omission_does_not_invalidate_the_retained_children_chain() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let parameter = objects
            .objects
            .iter()
            .find(|object| object.name == "Input")
            .expect("parameter fixture");
        memory.write_u64(parameter.addr + 0x30, 0xDEAD_B000);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("an unlinked omitted target must not erase the closing field-chain evidence");
        assert_eq!(selected.value.ustruct_children, 0x70);
        assert_eq!(selected.value.ufield_next, 0x30);
    }

    #[test]
    fn one_retained_property_link_outlier_does_not_erase_the_dominant_chain() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let parameter = objects
            .objects
            .iter()
            .find(|object| object.name == "Input")
            .expect("parameter fixture");
        let owner = objects
            .objects
            .iter()
            .find(|object| object.name == "Owner")
            .expect("owner fixture");
        memory.write_u64(parameter.addr + 0x30, owner.addr);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("one retained outlier must not erase the dominant same-owner chain");
        assert_eq!(selected.value.ustruct_children, 0x70);
        assert_eq!(selected.value.ufield_next, 0x30);
    }

    #[test]
    fn one_property_metadata_outlier_does_not_erase_array_dim_and_element_size() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let parameter = objects
            .objects
            .iter()
            .find(|object| object.name == "Input")
            .expect("parameter fixture");
        memory.write_u32(parameter.addr + 0x38, 0);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("one metadata outlier must not erase dominant UProperty array metadata");
        assert_eq!(selected.value.uproperty_array_dim, 0x38);
        assert_eq!(selected.value.uproperty_element_size, 0x3C);
    }

    #[test]
    fn isolated_property_and_function_metadata_outliers_do_not_erase_roles() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let address = |name: &str| {
            objects
                .objects
                .iter()
                .find(|object| object.name == name)
                .expect("metadata fixture")
                .addr
        };
        memory.write_u64(address("Count") + 0x48, CPF_PARM);
        memory.write_u32(address("Enabled") + 0x50, 0xFFFF_FFFF);
        memory.write_u32(address("DirectInvoke") + 0x124, 0xFFFF_FFFF);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("isolated metadata outliers must not erase dominant semantic roles");
        assert_eq!(selected.value.uproperty_flags, 0x48);
        assert_eq!(selected.value.property_offset_storage, 0x50);
        assert_eq!(selected.value.ufunction_flags, 0x124);
    }

    #[test]
    fn scalar_property_payload_noise_does_not_erase_typed_property_references() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let scalar = objects
            .objects
            .iter()
            .find(|object| object.name == "Count")
            .expect("scalar property fixture");
        let owner = objects
            .objects
            .iter()
            .find(|object| object.name == "Owner")
            .expect("owner fixture");
        memory.write_u64(scalar.addr + 0x90, owner.addr);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("untyped scalar payload bytes must not constrain type-reference roles");
        assert_eq!(selected.value.uproperty_type_data, 0x90);
        assert_eq!(selected.value.uproperty_type_data_2, 0x98);
    }

    #[test]
    fn one_bool_mask_outlier_does_not_erase_the_dominant_tuple() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let original = objects
            .objects
            .iter()
            .find(|object| object.name == "Enabled")
            .expect("bool property fixture");
        let owner = objects
            .objects
            .iter()
            .find(|object| object.name == "Owner")
            .expect("owner fixture");
        let mut retained = objects.objects.clone();
        let extra = ObjectInfo {
            addr: 0x6200_4000,
            index: retained.len() as i32,
            class_ptr: original.class_ptr,
            name: "ExtraFlag".into(),
            outer_ptr: owner.addr,
            field_next: 0,
        };
        memory.write(extra.addr, &vec![0u8; 0x200]);
        memory.write_u32(extra.addr + 0x38, 1);
        memory.write_u32(extra.addr + 0x3C, 1);
        memory.write_u64(extra.addr + 0x48, 0);
        memory.write_u32(extra.addr + 0x50, 0x34);
        memory.write(extra.addr + 0x90, &[1, 0, 1, 1]);
        memory.write(original.addr + 0x90, &[0, 4, 3, 0]);
        retained.push(extra);
        let objects = ObjectSnapshot::from_objects(retained);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("one bool tuple outlier must not erase the retained valid evidence");
        assert_eq!(selected.value.bool_byte_offset, 0x91);
        assert_eq!(selected.value.bool_byte_mask, 0x92);
        assert_eq!(selected.value.bool_field_mask, 0x93);
    }

    #[test]
    fn one_enum_array_outlier_does_not_erase_the_dominant_name_layout() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let original = objects
            .objects
            .iter()
            .find(|object| object.name == "Mode")
            .expect("enum fixture");
        let mut retained = objects.objects.clone();
        let extra = ObjectInfo {
            addr: 0x6400_1000,
            index: retained.len() as i32,
            class_ptr: original.class_ptr,
            name: "ExtraMode".into(),
            outer_ptr: 0,
            field_next: 0,
        };
        let enum_data = 0x7000_1000;
        memory.write(extra.addr, &vec![0u8; 0x200]);
        memory.write_u64(extra.addr + 0x48, enum_data);
        memory.write_u32(extra.addr + 0x50, 1);
        memory.write_u32(extra.addr + 0x54, 1);
        memory.write_u32(enum_data, 1);
        memory.write_u32(enum_data + 4, 0);
        memory.write_u64(enum_data + 8, 9);
        memory.write_u32(original.addr + 0x50, 2);
        memory.write_u32(original.addr + 0x54, 1);
        retained.push(extra);
        let objects = ObjectSnapshot::from_objects(retained);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("one enum array outlier must not erase the retained valid evidence");
        assert_eq!(selected.value.uenum_names, 0x48);
        assert_eq!(selected.value.uenum_name_index, 0);
    }

    #[test]
    fn property_only_head_cannot_impersonate_legacy_ustruct_children() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let owner = objects
            .objects
            .iter()
            .find(|object| object.name == "Owner")
            .expect("owner fixture");
        let property = objects
            .objects
            .iter()
            .find(|object| object.name == "Count")
            .expect("property fixture");
        memory.write_u64(owner.addr + 0x58, property.addr);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("a property-only head must not impersonate legacy UStruct::Children");
        assert_eq!(selected.value.ustruct_children, 0x70);
        assert_eq!(selected.value.ufield_next, 0x30);
    }

    #[test]
    fn sparse_coincidental_links_cannot_impersonate_legacy_ufield_next() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let address = |name: &str| {
            objects
                .objects
                .iter()
                .find(|object| object.name == name)
                .expect("field fixture")
                .addr
        };
        memory.write_u64(address("Count") + 0x40, address("Invoke"));

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("a sparse coincidental chain must not impersonate legacy UField::Next");
        assert_eq!(selected.value.ustruct_children, 0x70);
        assert_eq!(selected.value.ufield_next, 0x30);
    }

    #[test]
    fn omitted_aggregate_head_does_not_erase_an_independent_complete_chain() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        let class = objects
            .objects
            .iter()
            .find(|object| object.name == "Class")
            .expect("class fixture");
        memory.write_u64(class.addr + 0x70, 0xDEAD_B000);

        let selected = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect("one omitted aggregate head must not erase another complete mixed chain");
        assert_eq!(selected.value.ustruct_children, 0x70);
        assert_eq!(selected.value.ufield_next, 0x30);
    }

    #[test]
    fn current_build_replay_rejects_two_closing_alignment_roles() {
        let module = current_build_module();
        let catalog = reflection_catalog(&module);
        let mut memory = FakeMemory::new();
        let names = retained_names(&mut memory);
        let objects = retained_objects(&mut memory);
        for aggregate in objects
            .objects
            .iter()
            .filter(|object| is_aggregate(&objects, object))
        {
            memory.write_u32(aggregate.addr + 0xF0, 8);
        }

        let error = select_from_catalog(&memory, &module, &catalog, &names, &objects)
            .expect_err("two semantic alignments must fail closed");
        let failure = error
            .downcast_ref::<ReflectionRoleFailure>()
            .expect("role failure retains structured candidate accounting");
        assert_eq!(failure.role(), "UStruct.MinAlignment");
        assert_eq!(failure.accounting().viable, 2);
        assert_eq!(failure.accounting().accepted, 0);
        let error = error.to_string();
        assert!(error.contains("UStruct.MinAlignment"));
        assert!(error.contains("ambiguous"));
    }

    #[test]
    fn decoder_ignores_stack_frame_displacements() {
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x1000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0,
                bytes: vec![
                    0x48, 0x8B, 0x84, 0x24, 0x30, 0, 0, 0, // mov rax,[rsp+30]
                    0x48, 0x8B, 0x81, 0x38, 0, 0, 0, // mov rax,[rcx+38]
                ],
            }],
            writable_sections: Vec::new(),
        };
        assert_eq!(
            site_member_facts(&module, 0).offsets,
            BTreeSet::from([0x38])
        );
    }

    #[test]
    fn selector_refuses_incomplete_instruction_grammar() {
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size: 0x1000,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva: 0,
                bytes: vec![0x90; 32],
            }],
            writable_sections: Vec::new(),
        };
        assert!(site_member_facts(&module, 0).offsets.is_empty());
    }
}
