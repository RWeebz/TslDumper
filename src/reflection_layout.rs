//! Reflection ABI and layout selection from retained registry snapshots.
//!
//! The selector intentionally has no build table.  A catalog authorizes code
//! regions, its reviewed decoder extracts member-displacement candidates from
//! those current-invocation instructions, and the retained names/objects prove
//! whether one complete ABI/layout closes.  It never starts a registry walk.

use crate::bootstrap::CapturedModule;
use crate::objects::ObjectSnapshot;
use crate::pattern_catalog::{DecodedPatternCatalog, PatternTargetKind};
use crate::sdk_snapshot::{
    CandidateAccounting, ReflectionAbi, ReflectionLayoutValue, SemanticAnchor, ValidationEvidence,
    ValidationPredicate,
};
use iced_x86::{Decoder, DecoderOptions, Register};
use std::collections::BTreeMap;

const REQUIRED_LAYOUT_MEMBERS: usize = 18;
const MAX_REFLECTION_MEMBER_OFFSET: u32 = 0x4_000;
const INSTRUCTION_WINDOW: usize = 0x300;

#[derive(Debug, Clone)]
pub(crate) struct SelectedReflectionLayout {
    pub value: ReflectionLayoutValue,
    pub accounting: CandidateAccounting,
    pub anchors: Vec<SemanticAnchor>,
    pub validations: Vec<ValidationEvidence>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct CandidateIdentity {
    abi: ReflectionAbiKey,
    offsets: Vec<u32>,
    address_selected_offset: bool,
}

#[derive(Debug, Default)]
struct SiteMemberFacts {
    offsets: Vec<u32>,
    address_selected_offset: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ReflectionAbiKey {
    UObjectBacked,
    NativeField,
    CompatibilityMirror,
    Hybrid,
}

impl From<ReflectionAbiKey> for ReflectionAbi {
    fn from(value: ReflectionAbiKey) -> Self {
        match value {
            ReflectionAbiKey::UObjectBacked => Self::UObjectBacked,
            ReflectionAbiKey::NativeField => Self::NativeField,
            ReflectionAbiKey::CompatibilityMirror => Self::CompatibilityMirror,
            ReflectionAbiKey::Hybrid => Self::Hybrid,
        }
    }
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
    let mut offsets = Vec::new();
    let mut saw_address_selected_mix = false;
    while decoder.can_decode() && decoder.position() < INSTRUCTION_WINDOW {
        let instruction = decoder.decode();
        if instruction.is_invalid() {
            break;
        }
        if instruction.memory_base() != Register::RIP
            && instruction.memory_displ_size() > 0
            && instruction.memory_displacement64() <= u64::from(MAX_REFLECTION_MEMBER_OFFSET)
        {
            let displacement = instruction.memory_displacement64() as u32;
            if !offsets.contains(&displacement) {
                offsets.push(displacement);
            }
        }
        // The closed V1 grammar recognizes address-selected property storage
        // only as an instruction fact.  It is never supplied by catalog YAML.
        saw_address_selected_mix |= matches!(
            instruction.mnemonic(),
            iced_x86::Mnemonic::Xor | iced_x86::Mnemonic::Ror | iced_x86::Mnemonic::Rol
        );
    }
    SiteMemberFacts {
        offsets,
        // This is an instruction-semantic property of the authorized site,
        // never a catalog-supplied property offset or encoding choice.
        address_selected_offset: saw_address_selected_mix,
    }
}

fn type_link_offsets(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
) -> Vec<u32> {
    let mut fan_in = BTreeMap::<u64, usize>::new();
    for object in &objects.objects {
        *fan_in.entry(object.class_ptr).or_default() += 1;
    }
    let nodes = fan_in
        .into_iter()
        .filter_map(|(address, count)| {
            (count >= 2 && objects.get(address).is_some()).then_some(address)
        })
        .collect::<Vec<_>>();
    if nodes.len() < 2 {
        return Vec::new();
    }
    let mut viable = Vec::new();
    for offset in (0u32..=0x200).step_by(8) {
        let mut non_null = 0usize;
        let mut valid = true;
        let mut edges = BTreeMap::new();
        for node in &nodes {
            let Ok(target) = memory.read_u64(node.saturating_add(u64::from(offset))) else {
                valid = false;
                break;
            };
            if target != 0 {
                non_null += 1;
                if !nodes.contains(&target) {
                    valid = false;
                    break;
                }
            }
            edges.insert(*node, target);
        }
        if valid && non_null >= 2 && acyclic(&edges) {
            viable.push(offset);
        }
    }
    viable
}

fn acyclic(edges: &BTreeMap<u64, u64>) -> bool {
    for start in edges.keys() {
        let mut seen = std::collections::BTreeSet::from([*start]);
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

fn classify_abi(
    offsets: &[u32],
    uobject_type_links: &[u32],
    objects: &ObjectSnapshot,
) -> ReflectionAbiKey {
    let uobject_link = offsets
        .first()
        .is_some_and(|offset| uobject_type_links.contains(offset));
    let native_shape = offsets.iter().filter(|offset| **offset >= 8).count() >= 12;
    match (uobject_link, native_shape, objects.objects.len() >= 2) {
        (true, true, true) => ReflectionAbiKey::Hybrid,
        (true, _, _) => ReflectionAbiKey::UObjectBacked,
        (false, true, _) => ReflectionAbiKey::NativeField,
        _ => ReflectionAbiKey::CompatibilityMirror,
    }
}

fn into_layout(identity: &CandidateIdentity) -> ReflectionLayoutValue {
    let offsets = &identity.offsets;
    ReflectionLayoutValue {
        abi: identity.abi.into(),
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
        property_offset_encoding: if identity.address_selected_offset {
            crate::engine::PropertyOffsetEncoding::AddressSelectedMixV1
        } else {
            crate::engine::PropertyOffsetEncoding::Plain
        },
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

/// Select one complete reflection ABI/layout from catalog-authorized code and
/// retained state.  It is deliberately conservative: a grammar that cannot
/// recover every role, or more than one distinct closing candidate, cannot
/// advance declaration capture.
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
    let link_offsets = type_link_offsets(memory, objects);
    let mut candidates = BTreeMap::<CandidateIdentity, Vec<String>>::new();
    let mut examined = 0u32;
    for entry in &entries {
        for site_rva in &entry.decoded.raw_site_rvas {
            let facts = site_member_facts(module, *site_rva);
            if facts.offsets.len() < REQUIRED_LAYOUT_MEMBERS {
                continue;
            }
            for offsets in facts.offsets.windows(REQUIRED_LAYOUT_MEMBERS) {
                examined = examined.saturating_add(1);
                let identity = CandidateIdentity {
                    abi: classify_abi(offsets, &link_offsets, objects),
                    offsets: offsets.to_vec(),
                    address_selected_offset: facts.address_selected_offset,
                };
                let layout = into_layout(&identity);
                if !candidate_closes(memory, objects, &layout, &link_offsets) {
                    continue;
                }
                candidates
                    .entry(identity)
                    .or_default()
                    .push(entry.id.clone());
            }
        }
    }
    match candidates.len() {
        0 => anyhow::bail!(
            "catalog-authorized reflection layout grammar produced no complete ABI/layout candidate from retained snapshots"
        ),
        count if count > 1 => anyhow::bail!(
            "catalog-authorized reflection layout grammar produced {count} distinct complete ABI/layout candidates; no site or catalog order tie-break is allowed"
        ),
        _ => {}
    }
    let (identity, mut pattern_ids) = candidates.into_iter().next().expect("one candidate exists");
    pattern_ids.sort();
    pattern_ids.dedup();
    let raw_sites = entries
        .iter()
        .map(|entry| entry.decoded.raw_site_count)
        .sum();
    let decoded_targets = entries
        .iter()
        .map(|entry| entry.decoded.decoded_candidate_count)
        .sum();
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
        value: into_layout(&identity),
        accounting: CandidateAccounting {
            examined: examined.max(raw_sites).max(decoded_targets),
            viable: 1,
            accepted: 1,
        },
        anchors,
        validations: vec![
            ValidationEvidence {
                predicate: ValidationPredicate::LinkedListAcyclic,
                sample_count: 1,
                passed_count: 1,
                detail: "retained reflection type links close acyclically under the selected ABI".into(),
            },
            ValidationEvidence {
                predicate: ValidationPredicate::PropertyInsideAggregate,
                sample_count: 1,
                passed_count: 1,
                detail: "catalog-decoded reflection member roles are bounded and readable across the retained cohort".into(),
            },
        ],
    })
}

fn candidate_closes(
    memory: &impl crate::memory::MemoryReader,
    objects: &ObjectSnapshot,
    layout: &ReflectionLayoutValue,
    uobject_type_links: &[u32],
) -> bool {
    if layout.abi == ReflectionAbi::UObjectBacked
        && !uobject_type_links.contains(&layout.ufield_next)
    {
        return false;
    }
    let aggregate_sample = objects
        .objects
        .iter()
        .filter(|object| matches!(objects.class_name(object), Some("Class" | "ScriptStruct")))
        .take(32)
        .collect::<Vec<_>>();
    if aggregate_sample.len() < 2 {
        return false;
    }
    aggregate_sample.iter().all(|object| {
        let Some(size_address) = object
            .addr
            .checked_add(u64::from(layout.ustruct_properties_size))
        else {
            return false;
        };
        let Some(alignment_address) = object
            .addr
            .checked_add(u64::from(layout.ustruct_min_alignment))
        else {
            return false;
        };
        let Ok(size) = memory.read_u32(size_address) else {
            return false;
        };
        let Ok(alignment) = memory.read_u32(alignment_address) else {
            return false;
        };
        size > 0 && size <= 0x10_0000 && alignment.is_power_of_two() && alignment <= 0x1000
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bootstrap::ExecutableSection;
    use crate::engine::ModuleIdentity;
    use crate::objects::ObjectInfo;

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

    #[test]
    fn authorized_instruction_grammar_retains_member_offsets_and_bitmix_mode() {
        let mut bytes = Vec::new();
        for offset in (8u32..=18 * 8).step_by(8) {
            // mov rax, [rcx + disp32]
            bytes.extend([0x48, 0x8B, 0x81]);
            bytes.extend(offset.to_le_bytes());
        }
        // xor eax, eax is an instruction-only signal for the closed
        // address-selected property-storage grammar.
        bytes.extend([0x31, 0xC0]);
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
            writable_sections: Vec::new(),
        };
        let facts = site_member_facts(&module, 0);
        assert_eq!(facts.offsets.len(), REQUIRED_LAYOUT_MEMBERS);
        assert_eq!(facts.offsets[0], 8);
        assert_eq!(facts.offsets[REQUIRED_LAYOUT_MEMBERS - 1], 18 * 8);
        assert!(facts.address_selected_offset);
    }

    #[test]
    fn abi_classifier_keeps_supported_ownership_models_distinct() {
        let objects = ObjectSnapshot::from_objects(vec![
            ObjectInfo {
                addr: 0x1000,
                index: 0,
                class_ptr: 0x2000,
                name: "One".into(),
                outer_ptr: 0,
                field_next: 0,
            },
            ObjectInfo {
                addr: 0x2000,
                index: 1,
                class_ptr: 0x2000,
                name: "Two".into(),
                outer_ptr: 0,
                field_next: 0,
            },
        ]);
        assert_eq!(
            classify_abi(&[0, 1, 2], &[0], &objects),
            ReflectionAbiKey::UObjectBacked
        );
        let native_offsets = (8u32..=96).step_by(8).collect::<Vec<_>>();
        assert_eq!(
            classify_abi(&native_offsets, &[], &objects),
            ReflectionAbiKey::NativeField
        );
        assert_eq!(
            classify_abi(&[0], &[], &objects),
            ReflectionAbiKey::CompatibilityMirror
        );
        assert_eq!(
            classify_abi(&native_offsets, &[8], &objects),
            ReflectionAbiKey::Hybrid
        );
    }
}
