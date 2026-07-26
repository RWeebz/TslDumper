use crate::bootstrap::{CapturedModule, decode_rip_relative_target, pattern_match_rvas};
use crate::bootstrap_discovery::{DiscoveredDecrypt, DiscoveredGNames, DiscoveredGObjects};
use crate::decrypt::PointerDecrypt;
use crate::engine::{
    BitMix32, BitMix64, GNamesXeKey, GNamesXeStep, ModuleIdentity, PropertyOffsetEncoding,
    UObjectTransforms, Ue4Layout,
};
use crate::memory::{MemoryReader, MemoryTuning};
use crate::names::{GNames, NameWalkStatus};
use crate::objects::{GObjects, ObjectSnapshot, ObjectWalkStatus};
use crate::reflection_layout::{DecodedPropertyOffsetProgram, PropertyOffsetProgramShape};
use crate::sdk_snapshot::{
    BuildIdentity, CaptureId, CaptureResult, RequestedOutputs, SdkProvenance,
};
use anyhow::Context;
use std::collections::BTreeSet;
use std::path::Path;

const CURRENT_TIMESTAMP: u32 = 0x6A59_CC87;
const CURRENT_IMAGE_SIZE: u32 = 0x19CE_9000;
const CURRENT_SHA256: [u8; 32] = [
    0x17, 0xF1, 0x3F, 0x0B, 0x9E, 0x10, 0x0C, 0xEC, 0x5A, 0x02, 0x15, 0x06, 0x04, 0xFF, 0xCC, 0x97,
    0x47, 0x7C, 0x7C, 0xBF, 0xCD, 0xCE, 0x60, 0x6F, 0x62, 0xBC, 0xBD, 0x86, 0x04, 0x5D, 0x9F, 0x20,
];

// Reviewed against docs/research/tslgame-production-aob-research.md for the
// exact CURRENT_* identity above. These are deliberately narrow consumers,
// not a general discovery catalog.
const XE_DECRYPT_AOB: &str = "48 89 5C 24 08 57 48 83 EC 30 48 8B F9 84 D2 0F 85 ?? ?? ?? ?? 8B 51 20 81 F2 ?? ?? ?? ?? 8B C2 8B DA C1 E8 ?? 25 ?? ?? ?? ?? C1 E2 ?? 0B C2 C1 CB ?? 35 ?? ?? ?? ?? 33 D8 3B 1D ?? ?? ?? ?? 7D ?? 48 83 3D ?? ?? ?? ?? 00 48 8B 0D ?? ?? ?? ?? 75 ?? 48 8B 05 ?? ?? ?? ?? 48 8B D1 B9 ?? ?? ?? ?? FF D0 48 8B D0";
const GNAMES_AOB: &str = "E8 ?? ?? ?? ?? 48 8B 08 48 83 3D ?? ?? ?? ?? 00 75 ?? 48 8B D1 B9 ?? ?? ?? ?? 48 8B 05 ?? ?? ?? ?? FF D0 ?? 8B ??";
const GOBJECTS_AOB: &str = "41 8B 51 20 81 F2 ?? ?? ?? ?? 8B C2 8B DA C1 E8 ?? 25 ?? ?? ?? ?? C1 E2 ?? 0B C2 C1 CB ?? 35 ?? ?? ?? ?? 33 D8 3B 1D ?? ?? ?? ?? 7D ?? 48 83 3D ?? ?? ?? ?? 00 48 8B 05 ?? ?? ?? ??";
#[derive(Debug, Clone, Copy)]
pub(crate) struct CapturedModuleDescription<'a> {
    pub module: &'a CapturedModule,
    pub image_sha256: [u8; 32],
}

#[derive(Debug, Clone, Copy)]
struct CompanionConstraint {
    instruction_offset: u32,
    displacement_offset: usize,
    instruction_end_offset: usize,
    expected_target_delta: i32,
}

#[derive(Debug, Clone)]
struct RootLocator {
    name: &'static str,
    pattern: &'static str,
    max_matches: usize,
    instruction_offset: u32,
    displacement_offset: usize,
    instruction_end_offset: usize,
    companion: Option<CompanionConstraint>,
}

#[derive(Debug, Clone)]
struct GNamesAccessorLocator {
    name: &'static str,
    pattern: &'static str,
    max_matches: usize,
    expected_steps: [(u32, bool); 3],
}

impl GNamesAccessorLocator {
    fn resolve(&self, module: &CapturedModule) -> anyhow::Result<u32> {
        let recipe = crate::pattern_catalog::decode_unique_gnames_accessor_root_recipe(
            module,
            self.name,
            self.pattern,
            self.max_matches,
        )?;
        let observed_steps = recipe
            .steps
            .iter()
            .map(|step| (step.key, step.dereference_after))
            .collect::<Vec<_>>();
        if observed_steps.as_slice() != self.expected_steps {
            anyhow::bail!(
                "pinned {} accessor root recipe steps differ from the reviewed current-build recipe: observed {observed_steps:?}, expected {:?}",
                self.name,
                self.expected_steps,
            );
        }
        Ok(recipe.storage_rva)
    }
}

impl RootLocator {
    fn resolve(&self, module: &CapturedModule) -> anyhow::Result<u32> {
        let sites = pattern_match_rvas(module, self.pattern)
            .with_context(|| format!("parse the pinned {} locator", self.name))?;
        if sites.is_empty() || sites.len() > self.max_matches {
            anyhow::bail!(
                "pinned {} locator failed: raw match count {} is outside 1..={}",
                self.name,
                sites.len(),
                self.max_matches
            );
        }

        let mut targets = BTreeSet::new();
        for site in &sites {
            let instruction = site
                .checked_add(self.instruction_offset)
                .context("pinned locator instruction RVA overflow")?;
            let target = decode_rip_relative_target(
                module,
                instruction,
                self.displacement_offset,
                self.instruction_end_offset,
            )
            .with_context(|| {
                format!(
                    "pinned {} locator could not extract a RIP-relative target at RVA 0x{site:08X}",
                    self.name
                )
            })?;
            if target == 0 || target >= module.identity.image_size {
                anyhow::bail!(
                    "pinned {} locator extracted out-of-range RVA 0x{target:08X} from site 0x{site:08X}",
                    self.name
                );
            }
            if let Some(companion_constraint) = self.companion {
                let companion_instruction = site
                    .checked_add(companion_constraint.instruction_offset)
                    .context("pinned companion instruction RVA overflow")?;
                let companion = decode_rip_relative_target(
                    module,
                    companion_instruction,
                    companion_constraint.displacement_offset,
                    companion_constraint.instruction_end_offset,
                )
                .with_context(|| {
                    format!(
                        "pinned {} locator could not extract its companion target",
                        self.name
                    )
                })?;
                let observed_delta = i64::from(companion) - i64::from(target);
                if observed_delta != i64::from(companion_constraint.expected_target_delta) {
                    anyhow::bail!(
                        "pinned {} locator companion delta is {observed_delta:+#X}, expected {:+#X}",
                        self.name,
                        companion_constraint.expected_target_delta,
                    );
                }
            }
            targets.insert(target);
        }
        if targets.len() != 1 {
            anyhow::bail!(
                "pinned {} locator is ambiguous: {} raw sites produced {} distinct valid targets",
                self.name,
                sites.len(),
                targets.len()
            );
        }
        Ok(*targets
            .first()
            .expect("one target after exact cardinality check"))
    }
}

#[derive(Debug, Clone)]
struct CurrentBuild6A59Cc87Definition {
    module: ModuleIdentity,
    sha256: [u8; 32],
    xe_decrypt: RootLocator,
    gnames: GNamesAccessorLocator,
    gobjects: RootLocator,
    reflection_setup_site_rva: u32,
    property_offset_shape: PropertyOffsetProgramShape,
    uobject_flags_offset: u64,
    layout: Ue4Layout,
}

#[derive(Debug, Clone)]
struct BoundCurrentBuild {
    decrypt: DiscoveredDecrypt,
    gnames: DiscoveredGNames,
    gobjects: DiscoveredGObjects,
    layout: Ue4Layout,
    uobject_flags_offset: u64,
    property_offset_program: DecodedPropertyOffsetProgram,
}

impl CurrentBuild6A59Cc87Definition {
    fn reviewed() -> Self {
        Self {
            module: ModuleIdentity {
                timestamp: CURRENT_TIMESTAMP,
                image_size: CURRENT_IMAGE_SIZE,
            },
            sha256: CURRENT_SHA256,
            xe_decrypt: RootLocator {
                name: "XeDecrypt",
                pattern: XE_DECRYPT_AOB,
                max_matches: 4,
                instruction_offset: 0x52,
                displacement_offset: 3,
                instruction_end_offset: 7,
                companion: None,
            },
            gnames: GNamesAccessorLocator {
                name: "GNames",
                pattern: GNAMES_AOB,
                max_matches: 8,
                expected_steps: [
                    (0x483E_CE07, true),
                    (0x483E_CE5E, true),
                    (0x483E_CE79, false),
                ],
            },
            gobjects: RootLocator {
                name: "GObjects",
                pattern: GOBJECTS_AOB,
                max_matches: 4,
                instruction_offset: 0x35,
                displacement_offset: 3,
                instruction_end_offset: 7,
                // The preceding `cmp ebx,[rip+disp32]` bounds the decoded
                // internal index with the count stored at array storage + 8.
                companion: Some(CompanionConstraint {
                    instruction_offset: 0x25,
                    displacement_offset: 2,
                    instruction_end_offset: 6,
                    expected_target_delta: 8,
                }),
            },
            // Reviewed current-build UProperty::SetupOffset linker site. It is
            // authorized only by the complete module identity above and is not
            // a fourth bootstrap locator.
            reflection_setup_site_rva: 0x0064_4CF0,
            property_offset_shape: PropertyOffsetProgramShape {
                selector_offset: 0x78,
                selector_modulus: 50,
                storage_offsets: [0x88, 0x50, 0x60, 0x3C],
                array_dim_offset: 0x38,
                element_size_offset: 0x64,
            },
            uobject_flags_offset: 0x08,
            layout: reviewed_layout(),
        }
    }

    fn verify_identity(&self, observed: CapturedModuleDescription<'_>) -> anyhow::Result<()> {
        if observed.module.identity != self.module || observed.image_sha256 != self.sha256 {
            anyhow::bail!(
                "current build-pinned definition does not apply: expected timestamp=0x{:08X}, SizeOfImage=0x{:08X}, SHA-256={}; observed timestamp=0x{:08X}, SizeOfImage=0x{:08X}, SHA-256={}. Update the reviewed pinned definition, or run `dumper run --semantic-discovery --pattern-catalog <PATH>` for research",
                self.module.timestamp,
                self.module.image_size,
                hex_sha256(&self.sha256),
                observed.module.identity.timestamp,
                observed.module.identity.image_size,
                hex_sha256(&observed.image_sha256),
            );
        }
        Ok(())
    }

    fn bind(&self, observed: CapturedModuleDescription<'_>) -> anyhow::Result<BoundCurrentBuild> {
        self.verify_identity(observed)?;
        let decrypt_rva = self.xe_decrypt.resolve(observed.module)?;
        let gnames_rva = self.gnames.resolve(observed.module)?;
        let gobjects_rva = self.gobjects.resolve(observed.module)?;

        let programs = crate::reflection_layout::setup_offset_programs_from_site(
            observed.module,
            self.reflection_setup_site_rva,
        );
        if programs.len() != 1 || programs[0].shape() != self.property_offset_shape {
            anyhow::bail!(
                "pinned V3 SetupOffset decoder did not produce one reviewed 50-case address-selected program"
            );
        }

        Ok(BoundCurrentBuild {
            decrypt: DiscoveredDecrypt {
                routine_storage_rva: decrypt_rva,
                routine_storage_aliases: vec![decrypt_rva],
                keyed_storage_rva: decrypt_rva,
                secondary_keyed_storage_rva: decrypt_rva,
                keyed_storage_pair_aliases: vec![[decrypt_rva, decrypt_rva]],
                executable_extent: 35,
            },
            gnames: DiscoveredGNames {
                storage_rva: gnames_rva,
                chunk_size: 0x41C8,
                chunks_offset: 0,
                element_count_offset: 0x10,
                chunk_count_offset: 0x08,
                count_width: 8,
                counts_encrypted: true,
                chunks_xe_key: Some(xe_key(0x483E_CEBE)),
                element_count_xe_key: Some(xe_key(0x483E_CE5F)),
                chunk_count_xe_key: Some(xe_key(0x483E_CE1A)),
                entry_header_xe_key: Some(xe_key(0x483E_CE91)),
                root_pointer_dereferences: 0,
                root_xe_steps: vec![
                    xe_step(0x483E_CE07, true),
                    xe_step(0x483E_CE5E, true),
                    xe_step(0x483E_CE79, false),
                ],
                root_steps: Vec::new(),
                entry_xe_keys: Vec::new(),
            },
            gobjects: DiscoveredGObjects {
                array_storage_rva: gobjects_rva,
                count_delta: 8,
                array_xe_key: 1,
                array_xe_secondary: false,
                pattern_raw_site_count: 1,
                pattern_decoded_candidate_count: 1,
            },
            layout: self.layout.clone(),
            uobject_flags_offset: self.uobject_flags_offset,
            property_offset_program: programs.into_iter().next().expect("one program"),
        })
    }
}

fn xe_key(key: u32) -> GNamesXeKey {
    GNamesXeKey {
        key,
        secondary: false,
    }
}

fn xe_step(key: u32, dereference_after: bool) -> GNamesXeStep {
    GNamesXeStep {
        key,
        secondary: false,
        dereference_after,
    }
}

/// Reviewed UObject and V3 reflection geometry. Evidence: the current-build
/// research notes adjacent to the locator evidence and the closed SetupOffset
/// replay fixture. Flags live at UObject+0x08 and are checked by sanity code;
/// the renderer does not require a separate field for them.
fn reviewed_layout() -> Ue4Layout {
    Ue4Layout {
        gnames_chunks: 0,
        fuobject_item_size: 0x18,
        fuobject_item_object: 0,
        uobject_size: 0x30,
        uobject_internal_index: 0x20,
        uobject_class: 0x10,
        uobject_name_number: 0x28,
        uobject_name_index: 0x24,
        uobject_outer: 0x18,
        uobject_decrypt: UObjectTransforms {
            internal_index: Some(BitMix32 {
                xor_key: 0x1FB0_91F3,
                rotate_right: 20,
                shift_left: 28,
                left_mask: u32::MAX,
                shift_right: 4,
                right_mask: 0x0FFF_0000,
                final_xor: 0x70AC_6872,
            }),
            class: Some(BitMix64 {
                xor_key: 0x985B_286A_5D8E_9386,
                rotate_right: 42,
                shift_left: 54,
                left_mask: u64::MAX,
                shift_right: 10,
                right_mask: 0x003F_FFFF_0000_0000,
                final_xor: 0xA755_E96F_08EB_E572,
            }),
            class_low: None,
            class_high: None,
            name: None,
            name_low: Some(BitMix32 {
                xor_key: 0xF1A6_D750,
                rotate_right: 12,
                shift_left: 4,
                left_mask: 0xFFFF_0000,
                shift_right: 0,
                right_mask: 0,
                final_xor: 0x4892_5E3D,
            }),
            name_high: Some(BitMix32 {
                xor_key: 0x88DD_C39B,
                rotate_right: 8,
                shift_left: 8,
                left_mask: 0xFFFF_0000,
                shift_right: 0,
                right_mask: 0,
                final_xor: 0x2D80_59CE,
            }),
            name_index_high: false,
            name_secondary_index: false,
            outer: Some(BitMix64 {
                xor_key: 0x1E58_8523_A1A6_D74B,
                rotate_right: 63,
                shift_left: 33,
                left_mask: u64::MAX,
                shift_right: 31,
                right_mask: 0x0000_0001_0000_0000,
                final_xor: 0xFF4B_14C5_8EAF_5E37,
            }),
        },
        ufield_next: 0x30,
        ustruct_children: 0x70,
        ustruct_child_properties: 0x70,
        ustruct_properties_size: 0x50,
        ustruct_min_alignment: 0xD0,
        ustruct_super: 0x38,
        uproperty_array_dim: 0x38,
        uproperty_element_size: 0x64,
        uproperty_flags: 0x48,
        uproperty_offset: 0x88,
        uproperty_offset_encoding: PropertyOffsetEncoding::AddressSelectedCodeV1,
        uproperty_type_data: 0x90,
        uproperty_type_data_2: 0x98,
        bool_byte_offset: 0x91,
        bool_byte_mask: 0x92,
        bool_field_mask: 0x93,
        uenum_names: 0x48,
        uenum_name_index: 0,
        ufunction_flags: 0x124,
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct PinnedCaptureSummary {
    pub gnames_walks: u8,
    pub gobjects_walks: u8,
    pub names_reported: usize,
    pub names_accepted: usize,
    pub objects_reported: usize,
    pub objects_accepted: usize,
    pub object_sanity_samples: usize,
    pub aggregate_sanity_samples: usize,
    pub property_sanity_samples: usize,
    pub reflection_omissions: usize,
}

#[derive(Debug)]
pub(crate) struct PinnedCaptureResult {
    pub capture: CaptureResult,
    pub summary: PinnedCaptureSummary,
}

pub(crate) fn capture_live<M: MemoryReader>(
    memory: &M,
    module_base: u64,
    module: CapturedModuleDescription<'_>,
    tuning: MemoryTuning,
) -> anyhow::Result<PinnedCaptureResult> {
    let bound = CurrentBuild6A59Cc87Definition::reviewed().bind(module)?;
    let decrypt = crate::decrypt::XeDecrypt::from_discovery(memory, module_base, &bound.decrypt)
        .context("initialize the identity-gated pinned XeDecrypt recipe")?;
    capture_bound(
        memory,
        &decrypt,
        module_base,
        module.module.identity,
        bound,
        tuning,
    )
}

/// Offline feature seam: callers inject both the memory transport and pointer
/// decoder, while the captured-module description still passes through the
/// same exact identity and locator gate as a live pinned run.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn capture_with_decrypt<M: MemoryReader, D: PointerDecrypt>(
    memory: &M,
    decrypt: &D,
    module_base: u64,
    module: CapturedModuleDescription<'_>,
    tuning: MemoryTuning,
) -> anyhow::Result<PinnedCaptureResult> {
    let bound = CurrentBuild6A59Cc87Definition::reviewed().bind(module)?;
    capture_bound(
        memory,
        decrypt,
        module_base,
        module.module.identity,
        bound,
        tuning,
    )
}

fn capture_bound<M: MemoryReader, D: PointerDecrypt>(
    memory: &M,
    decrypt: &D,
    module_base: u64,
    module_identity: ModuleIdentity,
    bound: BoundCurrentBuild,
    tuning: MemoryTuning,
) -> anyhow::Result<PinnedCaptureResult> {
    let names = GNames::initialize_from_discovery(memory, decrypt, module_base, &bound.gnames)
        .context("pinned GNames root/metadata sanity check")?;
    let none = names
        .resolve(memory, decrypt, 0)
        .context("pinned GNames zero-name sanity check")?;
    if none != "None" {
        anyhow::bail!("pinned GNames zero-name sanity failed: expected `None`, observed `{none}`");
    }

    let objects =
        GObjects::initialize_from_discovery(memory, decrypt, module_base, &bound.gobjects)
            .context("pinned GObjects root/metadata sanity check")?;
    let sanity_snapshot =
        capture_fixed_object_sample(memory, decrypt, &names, &objects, &bound.layout)?;
    let sanity = run_fixed_sanity_suite(
        memory,
        &objects,
        &sanity_snapshot,
        &bound.layout,
        bound.uobject_flags_offset,
        &bound.property_offset_program,
    )?;

    let name_entries = names
        .walk(memory, decrypt, tuning.walk_batch_slots)
        .context("complete the one pinned GNames Walk")?;
    let names_accepted = name_entries
        .iter()
        .filter(|entry| entry.status == NameWalkStatus::Accepted)
        .count();
    if names_accepted == 0 {
        anyhow::bail!("pinned GNames Walk retained no accepted names");
    }

    let object_snapshot = objects
        .snapshot_windowed(
            memory,
            decrypt,
            &names,
            &bound.layout,
            tuning.walk_batch_slots,
        )
        .context("complete the one pinned GObjects Walk")?;
    let objects_accepted = object_snapshot
        .entries
        .iter()
        .filter(|entry| entry.status == ObjectWalkStatus::Accepted)
        .count();
    if objects_accepted == 0 {
        anyhow::bail!("pinned GObjects Walk retained no accepted objects");
    }

    let provenance = SdkProvenance {
        build: BuildIdentity {
            game_version: "build-pinned-6A59CC87".into(),
            module: module_identity,
        },
        capture_id: CaptureId::for_current_invocation(),
    };
    let capture = crate::sdk_dump::SdkGenerator::new(
        memory,
        decrypt,
        &names,
        &object_snapshot,
        &bound.layout,
    )
    .with_property_offset_program(Some(&bound.property_offset_program))
    .capture(provenance)
    .context("capture the pinned SDK model from retained registry records")?;
    if capture.snapshot.packages.is_empty() {
        anyhow::bail!("pinned reflection capture produced no SDK packages");
    }
    if !capture.snapshot.bootstrap_discoveries.is_empty()
        || !capture.snapshot.runtime_discoveries.is_empty()
    {
        anyhow::bail!("pinned SDK capture unexpectedly claimed semantic discovery provenance");
    }

    Ok(PinnedCaptureResult {
        summary: PinnedCaptureSummary {
            gnames_walks: u8::from(names.complete_entries().is_some()),
            gobjects_walks: objects.complete_walk_count(),
            names_reported: name_entries.len(),
            names_accepted,
            objects_reported: object_snapshot.entries.len(),
            objects_accepted,
            object_sanity_samples: sanity.objects,
            aggregate_sanity_samples: sanity.aggregates,
            property_sanity_samples: sanity.properties,
            reflection_omissions: capture.diagnostics.len(),
        },
        capture,
    })
}

fn capture_fixed_object_sample(
    memory: &impl MemoryReader,
    decrypt: &impl PointerDecrypt,
    names: &GNames,
    objects: &GObjects,
    layout: &Ue4Layout,
) -> anyhow::Result<ObjectSnapshot> {
    const FIXED_SLOT_LIMIT: usize = 4_096;
    const REFLECTION_OWNER_LIMIT: usize = 64;
    const REFLECTION_LINK_LIMIT: usize = 4_096;
    // Reviewed current-build reflection-only link roles. See
    // docs/research/tslgame-reflection-name-decoder-research.md.
    const USTRUCT_PROPERTY_LINK_OFFSET: u64 = 0x58;
    const UPROPERTY_LINK_NEXT_OFFSET: u64 = 0x80;

    let object_read_size = layout
        .uobject_size
        .max(layout.ufield_next.saturating_add(8) as usize);
    let mut entries = objects
        .sample_item_pointers(
            memory,
            layout.fuobject_item_size,
            layout.fuobject_item_object,
            FIXED_SLOT_LIMIT,
        )
        .into_iter()
        .map(|(slot, address)| {
            let result = memory
                .read_bytes(address, object_read_size)
                .with_context(|| {
                    format!("read pinned fixed UObject sample at slot {slot}")
                })
                .and_then(|raw| {
                    objects.parse_object_raw(memory, decrypt, names, address, &raw, layout)
                })
                .and_then(|object| {
                    if object.index != slot {
                        anyhow::bail!(
                            "decoded UObject internal index {} does not match fixed sample slot {slot}",
                            object.index
                        );
                    }
                    Ok(object)
                });
            match result {
                Ok(object) => crate::objects::ObjectWalkEntry {
                    slot,
                    status: ObjectWalkStatus::Accepted,
                    object: Some(object),
                    detail: None,
                },
                Err(error) => crate::objects::ObjectWalkEntry {
                    slot,
                    status: ObjectWalkStatus::DecodeFailed,
                    object: None,
                    detail: Some(format!("{error:#}")),
                },
            }
        })
        .collect::<Vec<_>>();

    let initial = ObjectSnapshot::from_entries(entries.clone());
    let mut pending = Vec::new();
    for aggregate in initial
        .objects
        .iter()
        .filter(|object| matches!(initial.class_name(object), Some("Class" | "ScriptStruct")))
        .take(REFLECTION_OWNER_LIMIT)
    {
        for (head_offset, next_offset, label) in [
            (layout.ustruct_children, layout.ufield_next, "children-link"),
            (
                USTRUCT_PROPERTY_LINK_OFFSET,
                UPROPERTY_LINK_NEXT_OFFSET,
                "property-link",
            ),
        ] {
            let head = memory
                .read_u64(
                    aggregate
                        .addr
                        .checked_add(head_offset)
                        .context("pinned reflection head address overflow")?,
                )
                .with_context(|| {
                    format!(
                        "read pinned {label} head at aggregate 0x{:016X}",
                        aggregate.addr
                    )
                })?;
            if head != 0 {
                pending.push((head, next_offset, label));
            }
        }
    }

    let mut known = initial
        .objects
        .iter()
        .map(|object| object.addr)
        .collect::<BTreeSet<_>>();
    let mut visited = BTreeSet::new();
    while let Some((address, next_offset, label)) = pending.pop() {
        if !visited.insert((address, next_offset)) {
            continue;
        }
        if visited.len() > REFLECTION_LINK_LIMIT {
            anyhow::bail!(
                "pinned reflection link expansion exceeded {REFLECTION_LINK_LIMIT} bounded nodes"
            );
        }
        let slot = objects
            .object_pointer_slot(memory, address, layout)
            .with_context(|| {
                format!(
                    "pinned fixed-slot sanity {label} node 0x{address:016X} did not close through GObjects"
                )
            })?;
        if known.insert(address) {
            let raw = memory
                .read_bytes(address, object_read_size)
                .with_context(|| format!("read pinned {label} UObject at slot {slot}"))?;
            let object = objects
                .parse_object_raw(memory, decrypt, names, address, &raw, layout)
                .with_context(|| format!("decode pinned {label} UObject at slot {slot}"))?;
            if object.index != slot {
                anyhow::bail!(
                    "decoded pinned {label} UObject internal index {} does not match slot {slot}",
                    object.index
                );
            }
            entries.push(crate::objects::ObjectWalkEntry {
                slot,
                status: ObjectWalkStatus::Accepted,
                object: Some(object),
                detail: None,
            });
        }
        let next = memory
            .read_u64(
                address
                    .checked_add(next_offset)
                    .context("pinned reflection successor address overflow")?,
            )
            .with_context(|| format!("read pinned {label} successor at 0x{address:016X}"))?;
        if next != 0 {
            let successor_label = if next_offset == layout.ufield_next {
                "next-link"
            } else {
                "property-link successor"
            };
            pending.push((next, next_offset, successor_label));
        }
    }

    Ok(ObjectSnapshot::from_entries(entries))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SanitySummary {
    objects: usize,
    aggregates: usize,
    properties: usize,
}

fn run_fixed_sanity_suite(
    memory: &impl MemoryReader,
    registry: &GObjects,
    retained: &ObjectSnapshot,
    layout: &Ue4Layout,
    uobject_flags_offset: u64,
    offset_program: &DecodedPropertyOffsetProgram,
) -> anyhow::Result<SanitySummary> {
    const OBJECT_SAMPLES: usize = 16;
    const AGGREGATE_SAMPLES: usize = 8;
    const PROPERTY_SAMPLES: usize = 16;

    for entry in retained.entries.iter().take(OBJECT_SAMPLES) {
        if !matches!(
            entry.status,
            ObjectWalkStatus::Accepted | ObjectWalkStatus::VisitedEmpty
        ) {
            anyhow::bail!(
                "pinned UObject fixed-slot sanity failed at slot {}: {:?}: {}",
                entry.slot,
                entry.status,
                entry.detail.as_deref().unwrap_or("no detail")
            );
        }
    }
    let object_samples = retained
        .entries
        .iter()
        .take(OBJECT_SAMPLES)
        .filter_map(|entry| entry.object.as_ref())
        .collect::<Vec<_>>();
    if object_samples.len() < 4 {
        anyhow::bail!("pinned UObject sanity requires four retained objects");
    }
    for object in &object_samples {
        registry
            .object_pointer_slot(memory, object.class_ptr, layout)
            .with_context(|| {
                format!(
                    "pinned UObject class-link sanity failed for slot {} at 0x{:016X}",
                    object.index, object.addr
                )
            })?;
        if object.outer_ptr != 0 {
            registry
                .object_pointer_slot(memory, object.outer_ptr, layout)
                .with_context(|| {
                    format!(
                        "pinned UObject outer-link sanity failed for slot {} at 0x{:016X}",
                        object.index, object.addr
                    )
                })?;
        }
        let _flags = memory
            .read_u32(object.addr + uobject_flags_offset)
            .context("read pinned UObject flags sample")?;
    }

    let aggregates = retained
        .objects
        .iter()
        .filter(|object| matches!(retained.class_name(object), Some("Class" | "ScriptStruct")))
        .take(AGGREGATE_SAMPLES)
        .collect::<Vec<_>>();
    if aggregates.is_empty() {
        anyhow::bail!("pinned reflection sanity found no Class/ScriptStruct sample");
    }
    for aggregate in &aggregates {
        let size = memory
            .read_u32(aggregate.addr + layout.ustruct_properties_size)
            .context("read pinned UStruct properties size sample")?;
        let alignment = memory
            .read_u32(aggregate.addr + layout.ustruct_min_alignment)
            .context("read pinned UStruct minimum alignment sample")?;
        if size == 0 || size > 0x0100_0000 || alignment == 0 || !alignment.is_power_of_two() {
            anyhow::bail!(
                "pinned UStruct size/alignment sanity failed at 0x{:016X}: size=0x{size:X}, alignment=0x{alignment:X}",
                aggregate.addr
            );
        }
        for (label, link) in [
            (
                "super",
                memory.read_u64(aggregate.addr + layout.ustruct_super)?,
            ),
            (
                "children",
                memory.read_u64(aggregate.addr + layout.ustruct_children)?,
            ),
        ] {
            if link != 0 {
                registry
                    .object_pointer_slot(memory, link, layout)
                    .with_context(|| {
                        format!(
                            "pinned UStruct {label}-link sanity failed at 0x{:016X}: 0x{link:016X} did not close through GObjects",
                            aggregate.addr
                        )
                    })?;
            }
        }
    }

    let properties = retained
        .objects
        .iter()
        .filter(|object| {
            retained
                .class_name(object)
                .is_some_and(|name| name.ends_with("Property"))
        })
        .take(PROPERTY_SAMPLES)
        .collect::<Vec<_>>();
    if properties.is_empty() {
        anyhow::bail!("pinned reflection sanity found no UObject-backed property sample");
    }
    for property in &properties {
        registry
            .object_pointer_slot(memory, property.outer_ptr, layout)
            .with_context(|| {
                format!(
                    "pinned property outer-link sanity failed at 0x{:016X}",
                    property.addr
                )
            })?;
        if property.field_next != 0 {
            registry
                .object_pointer_slot(memory, property.field_next, layout)
                .with_context(|| {
                    format!(
                        "pinned property next-link sanity failed at 0x{:016X}",
                        property.addr
                    )
                })?;
        }
        let array_dim = memory.read_u32(property.addr + layout.uproperty_array_dim)?;
        let element_size = memory.read_u32(property.addr + layout.uproperty_element_size)?;
        let _flags = memory.read_u64(property.addr + layout.uproperty_flags)?;
        if array_dim == 0 || array_dim > 0x1000 || element_size > 0x0100_0000 {
            anyhow::bail!(
                "pinned property shape sanity failed at 0x{:016X}: array_dim={array_dim}, element_size=0x{element_size:X}",
                property.addr
            );
        }
        let encoded = memory
            .read_bytes(property.addr, offset_program.required_read_size())
            .context("read pinned address-selected property offset sample")?;
        let offset = offset_program
            .decode(property.addr, &encoded)
            .context("decode pinned address-selected property offset sample")?;
        let owner_size = memory.read_u32(
            property
                .outer_ptr
                .checked_add(layout.ustruct_properties_size)
                .context("pinned property owner size address overflow")?,
        )?;
        let span = array_dim.checked_mul(element_size).with_context(|| {
            format!(
                "pinned property span overflow at 0x{:016X}: array_dim={array_dim}, element_size=0x{element_size:X}",
                property.addr
            )
        })?;
        let end = offset.checked_add(span).with_context(|| {
            format!(
                "pinned property end overflow at 0x{:016X}: offset=0x{offset:X}, span=0x{span:X}",
                property.addr
            )
        })?;
        if end > owner_size {
            anyhow::bail!(
                "pinned property offset sanity failed at 0x{:016X}: offset=0x{offset:X}, span=0x{span:X}, owner_size=0x{owner_size:X}",
                property.addr
            );
        }
    }
    Ok(SanitySummary {
        objects: object_samples.len(),
        aggregates: aggregates.len(),
        properties: properties.len(),
    })
}

pub(crate) fn publish(
    result: &PinnedCaptureResult,
    output: &Path,
    pe_image: Option<&[u8]>,
) -> anyhow::Result<()> {
    stage_and_publish(output, |stage| {
        result.capture.snapshot.emit_with_registries(
            RequestedOutputs {
                cpp_directory: Some(stage.to_path_buf()),
                index_path: None,
            },
            Some(&result.capture.registries),
        )?;
        if let Some(image) = pe_image {
            std::fs::write(stage.join("TslGame_dump.exe"), image)
                .context("stage the optional pinned PE dump")?;
        }
        validate_staged_artifacts(stage, pe_image.is_some())
    })
}

fn validate_staged_artifacts(stage: &Path, expect_pe: bool) -> anyhow::Result<()> {
    for required in ["NamesDump.txt", "ObjectsDump.txt"] {
        if !stage.join(required).is_file() {
            anyhow::bail!("pinned renderer did not stage {required}");
        }
    }
    let dump = stage.join("DUMP");
    let has_header = dump.is_dir()
        && std::fs::read_dir(&dump)
            .context("inspect staged pinned DUMP directory")?
            .filter_map(Result::ok)
            .any(|entry| entry.path().extension().is_some_and(|ext| ext == "h"));
    if !has_header {
        anyhow::bail!("pinned renderer staged no C++ headers under DUMP");
    }
    if expect_pe && !stage.join("TslGame_dump.exe").is_file() {
        anyhow::bail!("pinned renderer did not stage the requested PE dump");
    }
    Ok(())
}

fn stage_and_publish<F>(output: &Path, render: F) -> anyhow::Result<()>
where
    F: FnOnce(&Path) -> anyhow::Result<()>,
{
    let parent = output.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)
        .with_context(|| format!("create pinned output parent {}", parent.display()))?;
    let leaf = output
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("output");
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let stage = parent.join(format!(
        ".{leaf}.pinned-stage-{}-{nonce}",
        std::process::id()
    ));
    let backup = parent.join(format!(
        ".{leaf}.pinned-backup-{}-{nonce}",
        std::process::id()
    ));
    std::fs::create_dir(&stage).with_context(|| {
        format!(
            "create pinned artifact staging directory {}",
            stage.display()
        )
    })?;

    if let Err(error) = render(&stage) {
        let _ = std::fs::remove_dir_all(&stage);
        return Err(error.context("render the complete pinned artifact set before publication"));
    }

    let had_previous = output.exists();
    if had_previous && let Err(error) = std::fs::rename(output, &backup) {
        let _ = std::fs::remove_dir_all(&stage);
        return Err(error).with_context(|| {
            format!(
                "move the previous pinned artifact set {} to a rollback location",
                output.display()
            )
        });
    }
    if let Err(publish_error) = std::fs::rename(&stage, output) {
        let rollback_error = if had_previous {
            std::fs::rename(&backup, output).err()
        } else {
            None
        };
        let _ = std::fs::remove_dir_all(&stage);
        if let Some(rollback_error) = rollback_error {
            anyhow::bail!(
                "publish pinned artifacts failed ({publish_error}); restoring the previous artifact set also failed ({rollback_error})"
            );
        }
        return Err(publish_error)
            .context("transactionally publish the complete pinned artifact set");
    }
    if had_previous && let Err(error) = std::fs::remove_dir_all(&backup) {
        tracing::warn!(path = %backup.display(), %error, "Published pinned artifacts but could not remove the rollback directory");
    }
    Ok(())
}

fn hex_sha256(value: &[u8; 32]) -> String {
    use std::fmt::Write as _;
    let mut output = String::with_capacity(64);
    for byte in value {
        write!(output, "{byte:02X}").expect("write SHA-256 to String");
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bootstrap::ExecutableSection;
    use crate::memory::FakeMemory;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct IdentityDecrypt;

    impl PointerDecrypt for IdentityDecrypt {
        fn decrypt_ptr(&self, value: u64) -> u64 {
            value
        }
    }

    fn test_locator() -> RootLocator {
        RootLocator {
            name: "test",
            pattern: "48 8B 05 ?? ?? ?? ??",
            max_matches: 4,
            instruction_offset: 0,
            displacement_offset: 3,
            instruction_end_offset: 7,
            companion: None,
        }
    }

    fn locator_module(targets: &[u32], image_size: u32) -> CapturedModule {
        let rva = 0x1000u32;
        let mut bytes = vec![0x90; 0x100 * targets.len().max(1)];
        for (index, target) in targets.iter().enumerate() {
            let offset = index * 0x100;
            bytes[offset..offset + 3].copy_from_slice(&[0x48, 0x8B, 0x05]);
            let instruction_end = i64::from(rva) + offset as i64 + 7;
            let displacement = (i64::from(*target) - instruction_end) as i32;
            bytes[offset + 3..offset + 7].copy_from_slice(&displacement.to_le_bytes());
        }
        CapturedModule {
            identity: ModuleIdentity {
                timestamp: 1,
                image_size,
            },
            sections: vec![ExecutableSection {
                name: ".text".into(),
                rva,
                bytes,
            }],
            writable_sections: Vec::new(),
        }
    }

    fn parse_hex(source: &str) -> Vec<u8> {
        source
            .split_whitespace()
            .map(|byte| u8::from_str_radix(byte, 16).expect("fixture hex byte"))
            .collect()
    }

    fn materialize_pattern(source: &str) -> Vec<u8> {
        source
            .split_whitespace()
            .map(|token| match token {
                "?" | "??" => 0x11,
                byte => u8::from_str_radix(byte, 16).expect("pattern byte"),
            })
            .collect()
    }

    fn patch_rip(bytes: &mut [u8], section_rva: u32, instruction_offset: usize, target: u32) {
        patch_rip_with_end(bytes, section_rva, instruction_offset, 3, 7, target);
    }

    fn patch_rip_with_end(
        bytes: &mut [u8],
        section_rva: u32,
        instruction_offset: usize,
        displacement_offset: usize,
        instruction_end_offset: usize,
        target: u32,
    ) {
        let end =
            i64::from(section_rva) + instruction_offset as i64 + instruction_end_offset as i64;
        let displacement = i32::try_from(i64::from(target) - end).expect("fixture rel32");
        bytes[instruction_offset + displacement_offset
            ..instruction_offset + displacement_offset + 4]
            .copy_from_slice(&displacement.to_le_bytes());
    }

    fn current_fixture_module() -> CapturedModule {
        let mut linker = parse_hex(include_str!(
            "../tests/fixtures/reflection_layout/current_build_20260724_site.hex"
        ));
        linker.extend(parse_hex(include_str!(
            "../tests/fixtures/reflection_layout/current_build_20260724_linker_tail.hex"
        )));

        let xe_rva = 0x0100_0000;
        let mut xe = materialize_pattern(XE_DECRYPT_AOB);
        patch_rip(&mut xe, xe_rva, 0x52, 0x1047_DA28);

        let gobjects_rva = 0x0102_0000;
        let mut gobjects = materialize_pattern(GOBJECTS_AOB);
        patch_rip_with_end(&mut gobjects, gobjects_rva, 0x25, 2, 6, 0x11DB_ACE8);
        patch_rip(&mut gobjects, gobjects_rva, 0x35, 0x11DB_ACE0);

        CapturedModule {
            identity: ModuleIdentity {
                timestamp: CURRENT_TIMESTAMP,
                image_size: CURRENT_IMAGE_SIZE,
            },
            sections: vec![
                ExecutableSection {
                    name: ".text.reflection".into(),
                    rva: 0x0064_4CF0,
                    bytes: linker,
                },
                ExecutableSection {
                    name: ".text.setup-offset".into(),
                    rva: 0x00A5_23F4,
                    bytes: parse_hex(include_str!(
                        "../tests/fixtures/reflection_layout/current_build_20260724_setup_offset.hex"
                    )),
                },
                ExecutableSection {
                    name: ".text.initializer".into(),
                    rva: 0x6C_32F2,
                    bytes: parse_hex(include_str!(
                        "../tests/fixtures/reflection_layout/current_build_20260724_initializer.hex"
                    )),
                },
                ExecutableSection {
                    name: ".text.xe".into(),
                    rva: xe_rva,
                    bytes: xe,
                },
                ExecutableSection {
                    name: ".text.gnames-consumer-rsi".into(),
                    rva: 0x003A_D995,
                    bytes: parse_hex(include_str!(
                        "../tests/fixtures/pinned_sdk/current_gnames_consumer_rsi.hex"
                    )),
                },
                ExecutableSection {
                    name: ".text.gnames-consumer-r12".into(),
                    rva: 0x003A_E33D,
                    bytes: parse_hex(include_str!(
                        "../tests/fixtures/pinned_sdk/current_gnames_consumer_r12.hex"
                    )),
                },
                ExecutableSection {
                    name: ".text.gnames-accessor".into(),
                    rva: 0x02AB_85D0,
                    bytes: parse_hex(include_str!(
                        "../tests/fixtures/pinned_sdk/current_gnames_accessor.hex"
                    )),
                },
                ExecutableSection {
                    name: ".text.gobjects".into(),
                    rva: gobjects_rva,
                    bytes: gobjects,
                },
            ],
            writable_sections: Vec::new(),
        }
    }

    fn invert_affine32(transform: BitMix32, desired: u32) -> u32 {
        invert_affine(
            32,
            u64::from(transform.decrypt(0)),
            u64::from(desired),
            |bit| u64::from(transform.decrypt(1u32 << bit)),
        ) as u32
    }

    fn invert_affine64(transform: BitMix64, desired: u64) -> u64 {
        invert_affine(64, transform.decrypt(0), desired, |bit| {
            transform.decrypt(1u64 << bit)
        })
    }

    fn invert_affine(
        width: usize,
        base: u64,
        desired: u64,
        transformed_basis: impl Fn(usize) -> u64,
    ) -> u64 {
        let mut basis = [(0u64, 0u64); 64];
        for input_bit in 0..width {
            let mut vector = transformed_basis(input_bit) ^ base;
            let mut source = 1u64 << input_bit;
            for output_bit in (0..width).rev() {
                if vector & (1u64 << output_bit) == 0 {
                    continue;
                }
                if basis[output_bit].0 != 0 {
                    vector ^= basis[output_bit].0;
                    source ^= basis[output_bit].1;
                } else {
                    basis[output_bit] = (vector, source);
                    vector = 0;
                    break;
                }
            }
            assert_eq!(vector, 0, "reviewed transform must be bijective");
        }
        let mut target = desired ^ base;
        let mut source = 0u64;
        for output_bit in (0..width).rev() {
            if target & (1u64 << output_bit) != 0 {
                assert_ne!(
                    basis[output_bit].0, 0,
                    "transform output bit must be solvable"
                );
                target ^= basis[output_bit].0;
                source ^= basis[output_bit].1;
            }
        }
        assert_eq!(target, 0, "reviewed transform inverse must be complete");
        source
    }

    #[allow(clippy::too_many_arguments)]
    fn write_current_object(
        memory: &mut FakeMemory,
        layout: &Ue4Layout,
        address: u64,
        index: i32,
        class: u64,
        name_index: i32,
        outer: u64,
        field_next: u64,
    ) {
        memory.write(address, &vec![0u8; 0x200]);
        memory.write_u32(
            address + layout.uobject_internal_index,
            invert_affine32(
                layout
                    .uobject_decrypt
                    .internal_index
                    .expect("index transform"),
                index as u32,
            ),
        );
        memory.write_u64(
            address + layout.uobject_class,
            invert_affine64(
                layout.uobject_decrypt.class.expect("class transform"),
                class,
            ),
        );
        memory.write_u64(
            address + layout.uobject_outer,
            invert_affine64(
                layout.uobject_decrypt.outer.expect("outer transform"),
                outer,
            ),
        );
        memory.write_u32(
            address + layout.uobject_name_index,
            invert_affine32(
                layout
                    .uobject_decrypt
                    .name_low
                    .expect("name-index transform"),
                name_index as u32,
            ),
        );
        memory.write_u32(
            address + layout.uobject_name_number,
            invert_affine32(
                layout
                    .uobject_decrypt
                    .name_high
                    .expect("name-number transform"),
                0,
            ),
        );
        memory.write_u64(address + layout.ufield_next, field_next);
    }

    fn current_frozen_memory() -> FakeMemory {
        const MODULE_BASE: u64 = 0x1000_0000;
        let layout = reviewed_layout();
        let mut memory = FakeMemory::new();
        let root_one = 0x5000_0000;
        let root_two = 0x5000_1000;
        let root = 0x5000_2000;
        let chunks = 0x5000_3000;
        let chunk = 0x5000_4000;
        let names = [
            "None",
            "Class",
            "ScriptStruct",
            "Function",
            "Enum",
            "IntProperty",
            "BoolProperty",
            "StructProperty",
            "MapProperty",
            "Package",
            "Game",
            "Owner",
            "Value",
            "Count",
            "Enabled",
            "Payload",
            "Mapping",
            "Invoke",
            "DirectInvoke",
            "Input",
            "Mode",
        ];
        memory.write_u64(MODULE_BASE + 0x1208_2ED0, root_one);
        memory.write_u64(root_one, root_two);
        memory.write_u64(root_two, root);
        memory.write_u64(root, chunks);
        memory.write_u64(root + 0x08, 1);
        memory.write_u64(root + 0x10, names.len() as u64);
        memory.write_u64(chunks, chunk);
        for (index, name) in names.iter().enumerate() {
            let entry = 0x5100_0000 + index as u64 * 0x1000;
            memory.write_u64(chunk + index as u64 * 8, entry);
            let mut raw = vec![0u8; 16 + 512];
            raw[16..16 + name.len()].copy_from_slice(name.as_bytes());
            memory.write(entry, &raw);
        }

        let class = 0x6000_0000;
        let script_struct_class = 0x6000_1000;
        let function_class = 0x6000_2000;
        let enum_class = 0x6000_3000;
        let int_property_class = 0x6000_4000;
        let bool_property_class = 0x6000_5000;
        let struct_property_class = 0x6000_6000;
        let map_property_class = 0x6000_7000;
        let package_class = 0x6000_8000;
        let package = 0x6500_0000;
        let owner = 0x6100_0000;
        let struct_type = 0x6100_1000;
        let property = 0x6200_0000;
        let bool_property = 0x6200_1000;
        let struct_property = 0x6200_2000;
        let map_property = 0x6200_3000;
        let function = 0x6300_0000;
        let direct_function = 0x6300_2000;
        let parameter = 0x6300_1000;
        let enumeration = 0x6400_0000;
        let objects = [
            (class, class, 1, 0, 0),
            (script_struct_class, class, 2, 0, 0),
            (function_class, class, 3, 0, 0),
            (enum_class, class, 4, 0, 0),
            (int_property_class, class, 5, 0, 0),
            (bool_property_class, class, 6, 0, 0),
            (struct_property_class, class, 7, 0, 0),
            (map_property_class, class, 8, 0, 0),
            (package_class, class, 9, 0, 0),
            (package, package_class, 10, 0, 0),
            (owner, class, 11, package, property),
            (
                struct_type,
                script_struct_class,
                12,
                package,
                direct_function,
            ),
            (property, int_property_class, 13, owner, bool_property),
            (
                bool_property,
                bool_property_class,
                14,
                owner,
                struct_property,
            ),
            (
                struct_property,
                struct_property_class,
                15,
                owner,
                map_property,
            ),
            (map_property, map_property_class, 16, owner, function),
            (function, function_class, 17, owner, 0),
            (direct_function, function_class, 18, struct_type, 0),
            (parameter, int_property_class, 19, function, 0),
            (enumeration, enum_class, 20, package, 0),
        ];
        let array = 0x5200_0000;
        memory.write_u64(MODULE_BASE + 0x11DB_ACE0, array);
        memory.write_u32(MODULE_BASE + 0x11DB_ACE8, objects.len() as u32);
        for (index, (address, class_ptr, name, outer, next)) in objects.iter().enumerate() {
            memory.write_u64(array + index as u64 * layout.fuobject_item_size, *address);
            write_current_object(
                &mut memory,
                &layout,
                *address,
                index as i32,
                *class_ptr,
                *name,
                *outer,
                *next,
            );
        }

        for (index, (address, class_ptr, _, _, _)) in objects.iter().enumerate() {
            if *class_ptr == class || *class_ptr == script_struct_class {
                memory.write_u32(*address + 0x50, 0x200 + index as u32 * 0x10);
                memory.write_u32(*address + 0xD0, 8);
            }
        }
        memory.write_u64(owner + 0x70, property);
        memory.write_u64(struct_type + 0x70, direct_function);
        memory.write_u64(function + 0x70, parameter);
        for (address, element_size, cipher, flags) in [
            (property, 4u32, [0xEB, 0xFF, 0xEF, 0x75], 0u64),
            (bool_property, 1, [0xFF, 0xFF, 0xFF, 0xFF], 0),
            (struct_property, 8, [0x15, 0x7E, 0x3E, 0xB5], 0),
            (map_property, 16, [0x35, 0xA3, 0x16, 0x44], 0),
            (parameter, 4, [0x17, 0x2C, 0xE4, 0x1F], 0x80),
        ] {
            memory.write_u32(address + 0x38, 1);
            memory.write_u32(address + 0x64, element_size);
            memory.write_u64(address + 0x48, flags);
            for (offset, byte) in [0x88u64, 0x50, 0x60, 0x3C].into_iter().zip(cipher) {
                memory.write(address + offset, &[byte]);
            }
        }
        memory.write(bool_property + 0x90, &[1, 0, 1, 1]);
        memory.write_u64(struct_property + 0x90, struct_type);
        memory.write_u64(map_property + 0x90, property);
        memory.write_u64(map_property + 0x98, bool_property);
        memory.write_u32(function + 0x50, 0x40);
        memory.write_u32(function + 0xD0, 8);
        memory.write_u32(function + 0x124, 0x400);
        memory.write_u32(direct_function + 0x124, 0x400);
        let enum_data = 0x7000_0000;
        memory.write_u64(enumeration + 0x48, enum_data);
        memory.write_u32(enumeration + 0x50, 1);
        memory.write_u32(enumeration + 0x54, 1);
        memory.write_u32(enum_data, 0);
        memory.write_u64(enum_data + 8, 7);
        memory
    }

    fn capture_fixture(memory: &FakeMemory) -> anyhow::Result<PinnedCaptureResult> {
        let module = current_fixture_module();
        capture_with_decrypt(
            memory,
            &IdentityDecrypt,
            0x1000_0000,
            CapturedModuleDescription {
                module: &module,
                image_sha256: CURRENT_SHA256,
            },
            MemoryTuning::default(),
        )
    }

    #[test]
    fn exact_identity_mismatch_reports_every_expected_and_observed_field() {
        let module = locator_module(&[], 0x2000);
        let error = CurrentBuild6A59Cc87Definition::reviewed()
            .verify_identity(CapturedModuleDescription {
                module: &module,
                image_sha256: [0xAB; 32],
            })
            .expect_err("mismatch must fail before locators");
        let message = format!("{error:#}");
        assert!(message.contains("0x6A59CC87"));
        assert!(message.contains("0x19CE9000"));
        assert!(message.contains("17F13F0B"));
        assert!(message.contains("0x00000001"));
        assert!(message.contains("0x00002000"));
        assert!(message.contains("ABABABAB"));
    }

    #[test]
    fn exact_identity_mismatch_performs_no_pinned_memory_reads() {
        struct NoReadMemory(AtomicUsize);
        impl MemoryReader for NoReadMemory {
            fn read_bytes(&self, _address: u64, _size: usize) -> anyhow::Result<Vec<u8>> {
                self.0.fetch_add(1, Ordering::Relaxed);
                anyhow::bail!("memory must not be read")
            }
        }
        let memory = NoReadMemory(AtomicUsize::new(0));
        let module = locator_module(&[], 0x2000);
        capture_with_decrypt(
            &memory,
            &IdentityDecrypt,
            0x1000_0000,
            CapturedModuleDescription {
                module: &module,
                image_sha256: [0; 32],
            },
            MemoryTuning::default(),
        )
        .expect_err("identity mismatch must fail before pinned reads");
        assert_eq!(memory.0.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn pinned_locator_rejects_zero_and_ambiguous_matches() {
        let missing = locator_module(&[], 0x10_000);
        assert!(test_locator().resolve(&missing).is_err());

        let ambiguous = locator_module(&[0x5000, 0x6000], 0x10_000);
        let error = test_locator()
            .resolve(&ambiguous)
            .expect_err("distinct targets must be ambiguous");
        assert!(format!("{error:#}").contains("ambiguous"));
    }

    #[test]
    fn pinned_locator_accepts_one_canonical_target_and_rejects_out_of_range() {
        let unique = locator_module(&[0x5000, 0x5000], 0x10_000);
        assert_eq!(test_locator().resolve(&unique).unwrap(), 0x5000);

        let outside = locator_module(&[0x20_000], 0x10_000);
        let error = test_locator()
            .resolve(&outside)
            .expect_err("out-of-range extraction must fail");
        assert!(format!("{error:#}").contains("out-of-range"));
    }

    #[test]
    fn current_gobjects_consumer_closes_the_array_count_companion() {
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: CURRENT_TIMESTAMP,
                image_size: CURRENT_IMAGE_SIZE,
            },
            sections: vec![ExecutableSection {
                name: ".text.gobjects-current".into(),
                rva: 0x0039_811E,
                bytes: parse_hex(include_str!(
                    "../tests/fixtures/pinned_sdk/current_gobjects_consumer.hex"
                )),
            }],
            writable_sections: Vec::new(),
        };
        let target = CurrentBuild6A59Cc87Definition::reviewed()
            .gobjects
            .resolve(&module)
            .expect("current GObjects consumer must close array storage and adjacent count");
        assert_eq!(target, 0x11DB_ACE0);
    }

    #[test]
    fn current_pinned_gnames_binding_follows_the_accessor_root_recipe() {
        let module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: CURRENT_TIMESTAMP,
                image_size: CURRENT_IMAGE_SIZE,
            },
            sections: vec![
                ExecutableSection {
                    name: ".text.gnames-consumer-rsi".into(),
                    rva: 0x003A_D995,
                    bytes: parse_hex(include_str!(
                        "../tests/fixtures/pinned_sdk/current_gnames_consumer_rsi.hex"
                    )),
                },
                ExecutableSection {
                    name: ".text.gnames-consumer-r12".into(),
                    rva: 0x003A_E33D,
                    bytes: parse_hex(include_str!(
                        "../tests/fixtures/pinned_sdk/current_gnames_consumer_r12.hex"
                    )),
                },
                ExecutableSection {
                    name: ".text.gnames-accessor".into(),
                    rva: 0x02AB_85D0,
                    bytes: parse_hex(include_str!(
                        "../tests/fixtures/pinned_sdk/current_gnames_accessor.hex"
                    )),
                },
            ],
            writable_sections: Vec::new(),
        };

        let target = CurrentBuild6A59Cc87Definition::reviewed()
            .gnames
            .resolve(&module)
            .expect("current GNames consumer must close through its bounded accessor");
        assert_eq!(target, 0x1208_2ED0);
    }

    #[test]
    fn failed_staging_preserves_the_complete_previous_artifact_set() {
        let root = std::env::temp_dir().join(format!(
            "dumper-pinned-publication-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let output = root.join("output");
        std::fs::create_dir_all(output.join("DUMP")).unwrap();
        std::fs::write(output.join("NamesDump.txt"), "old names").unwrap();
        std::fs::write(output.join("ObjectsDump.txt"), "old objects").unwrap();
        std::fs::write(output.join("DUMP/Old.h"), "old header").unwrap();

        let error = stage_and_publish(&output, |stage| {
            std::fs::write(stage.join("NamesDump.txt"), "new names")?;
            anyhow::bail!("synthetic renderer failure")
        })
        .expect_err("render failure must abort publication");
        assert!(format!("{error:#}").contains("synthetic renderer failure"));
        assert_eq!(
            std::fs::read_to_string(output.join("NamesDump.txt")).unwrap(),
            "old names"
        );
        assert_eq!(
            std::fs::read_to_string(output.join("ObjectsDump.txt")).unwrap(),
            "old objects"
        );
        assert_eq!(
            std::fs::read_to_string(output.join("DUMP/Old.h")).unwrap(),
            "old header"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    fn capture_then_publish_fixture(
        memory: &FakeMemory,
        module: &CapturedModule,
        image_sha256: [u8; 32],
        output: &Path,
    ) -> anyhow::Result<()> {
        let result = capture_with_decrypt(
            memory,
            &IdentityDecrypt,
            0x1000_0000,
            CapturedModuleDescription {
                module,
                image_sha256,
            },
            MemoryTuning::default(),
        )?;
        publish(&result, output, None)
    }

    #[test]
    fn identity_bootstrap_sanity_and_capture_failures_preserve_previous_artifacts() {
        let root = std::env::temp_dir().join(format!(
            "dumper-pinned-phase-preservation-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let output = root.join("output");
        std::fs::create_dir_all(&output).unwrap();
        let sentinel = output.join("previous-success.txt");
        std::fs::write(&sentinel, "keep me").unwrap();

        let identity_module = locator_module(&[], 0x2000);
        capture_then_publish_fixture(&FakeMemory::new(), &identity_module, [0; 32], &output)
            .expect_err("identity phase must fail");
        assert_eq!(std::fs::read_to_string(&sentinel).unwrap(), "keep me");

        let root_module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: CURRENT_TIMESTAMP,
                image_size: CURRENT_IMAGE_SIZE,
            },
            sections: Vec::new(),
            writable_sections: Vec::new(),
        };
        capture_then_publish_fixture(&FakeMemory::new(), &root_module, CURRENT_SHA256, &output)
            .expect_err("bootstrap locator phase must fail");
        assert_eq!(std::fs::read_to_string(&sentinel).unwrap(), "keep me");

        let module = current_fixture_module();
        let mut sanity_memory = current_frozen_memory();
        sanity_memory.write(0x5100_0000 + 16, b"Nope");
        capture_then_publish_fixture(&sanity_memory, &module, CURRENT_SHA256, &output)
            .expect_err("sanity phase must fail");
        assert_eq!(std::fs::read_to_string(&sentinel).unwrap(), "keep me");

        let mut capture_memory = current_frozen_memory();
        let layout = reviewed_layout();
        let oversized_owner = 0x6100_0000;
        capture_memory.write_u32(
            oversized_owner + layout.ustruct_properties_size,
            0x0020_0000,
        );
        for aggregate in [
            0x6000_0000,
            0x6000_1000,
            0x6000_2000,
            0x6000_3000,
            0x6000_4000,
            0x6000_5000,
            0x6000_6000,
            0x6000_7000,
            0x6000_8000,
            oversized_owner,
            0x6100_1000,
        ] {
            capture_memory.write_u64(aggregate + layout.ustruct_super, oversized_owner);
        }
        let error = capture_then_publish_fixture(&capture_memory, &module, CURRENT_SHA256, &output)
            .expect_err("reflection capture phase must fail");
        assert!(
            format!("{error:#}").contains("produced no SDK packages"),
            "unexpected capture failure: {error:#}"
        );
        assert_eq!(std::fs::read_to_string(&sentinel).unwrap(), "keep me");

        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn frozen_sanity_rejects_name_object_link_structure_and_offset_corruption() {
        let unreadable = FakeMemory::new();
        assert!(
            format!("{:#}", capture_fixture(&unreadable).unwrap_err())
                .contains("pinned GNames root/metadata sanity check")
        );

        let mut gnames_count = current_frozen_memory();
        gnames_count.write_u64(0x5000_2000 + 0x10, 10_000_001);
        let message = format!("{:#}", capture_fixture(&gnames_count).unwrap_err());
        assert!(
            message.contains("GNames element count is outside bounds"),
            "{message}"
        );

        let mut gobjects_count = current_frozen_memory();
        gobjects_count.write_u32(0x1000_0000 + 0x11DB_ACE8, 1_000_001);
        let message = format!("{:#}", capture_fixture(&gobjects_count).unwrap_err());
        assert!(message.contains("invalid GObjects count"), "{message}");

        let mut names = current_frozen_memory();
        names.write(0x5100_0000 + 16, b"Nope");
        assert!(format!("{:#}", capture_fixture(&names).unwrap_err()).contains("expected `None`"));

        let mut index = current_frozen_memory();
        let transform = reviewed_layout()
            .uobject_decrypt
            .internal_index
            .expect("index transform");
        index.write_u32(0x6200_0000 + 0x20, invert_affine32(transform, 999));
        assert!(
            format!("{:#}", capture_fixture(&index).unwrap_err()).contains("fixed-slot sanity")
        );

        let mut outer = current_frozen_memory();
        let transform = reviewed_layout()
            .uobject_decrypt
            .outer
            .expect("outer transform");
        outer.write_u64(0x6100_0000 + 0x18, invert_affine64(transform, 0x6600_0000));
        assert!(format!("{:#}", capture_fixture(&outer).unwrap_err()).contains("outer-link"));

        let mut class = current_frozen_memory();
        let transform = reviewed_layout()
            .uobject_decrypt
            .class
            .expect("class transform");
        class.write_u64(
            0x6100_0000 + reviewed_layout().uobject_class,
            invert_affine64(transform, 0x6600_0000),
        );
        assert!(format!("{:#}", capture_fixture(&class).unwrap_err()).contains("class-link"));

        let mut super_link = current_frozen_memory();
        super_link.write_u64(0x6000_0000 + reviewed_layout().ustruct_super, 0x6600_0000);
        assert!(format!("{:#}", capture_fixture(&super_link).unwrap_err()).contains("super-link"));

        let mut children_link = current_frozen_memory();
        children_link.write_u64(
            0x6000_0000 + reviewed_layout().ustruct_children,
            0x6600_0000,
        );
        assert!(
            format!("{:#}", capture_fixture(&children_link).unwrap_err()).contains("children-link")
        );

        let mut next_link = current_frozen_memory();
        next_link.write_u64(0x6200_0000 + reviewed_layout().ufield_next, 0x6600_0000);
        assert!(format!("{:#}", capture_fixture(&next_link).unwrap_err()).contains("next-link"));

        let mut structure = current_frozen_memory();
        structure.write_u32(0x6000_0000 + 0x50, 0);
        let message = format!("{:#}", capture_fixture(&structure).unwrap_err());
        assert!(message.contains("size/alignment"), "{message}");

        let mut offset = current_frozen_memory();
        for location in [0x88u64, 0x50, 0x60, 0x3C] {
            offset.write(0x6200_0000 + location, &[0]);
        }
        let message = format!("{:#}", capture_fixture(&offset).unwrap_err());
        assert!(message.contains("property offset sanity"), "{message}");
    }

    #[test]
    fn reviewed_layout_contains_the_current_uobject_and_v3_roles() {
        let layout = reviewed_layout();
        assert_eq!(layout.uobject_internal_index, 0x20);
        assert_eq!(layout.uobject_class, 0x10);
        assert_eq!(layout.uobject_outer, 0x18);
        assert_eq!(layout.uobject_name_index, 0x24);
        assert_eq!(layout.uobject_name_number, 0x28);
        assert_eq!(layout.ufield_next, 0x30);
        assert_eq!(layout.ustruct_properties_size, 0x50);
        assert_eq!(layout.ustruct_children, 0x70);
        assert_eq!(layout.uproperty_offset, 0x88);
        assert_eq!(
            layout.uproperty_offset_encoding,
            PropertyOffsetEncoding::AddressSelectedCodeV1
        );
    }

    struct ProcessFixture<'a>(&'a FakeMemory);
    struct DriverFixture<'a>(&'a FakeMemory);

    impl MemoryReader for ProcessFixture<'_> {
        fn read_bytes(&self, address: u64, size: usize) -> anyhow::Result<Vec<u8>> {
            self.0.read_bytes(address, size)
        }
    }

    impl MemoryReader for DriverFixture<'_> {
        fn read_bytes(&self, address: u64, size: usize) -> anyhow::Result<Vec<u8>> {
            self.0.read_bytes(address, size)
        }
    }

    fn artifact_tree(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        fn visit(root: &Path, current: &Path, output: &mut Vec<(PathBuf, Vec<u8>)>) {
            for entry in std::fs::read_dir(current).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    visit(root, &path, output);
                } else {
                    output.push((
                        path.strip_prefix(root).unwrap().to_path_buf(),
                        std::fs::read(path).unwrap(),
                    ));
                }
            }
        }
        let mut output = Vec::new();
        visit(root, root, &mut output);
        output.sort_by(|left, right| left.0.cmp(&right.0));
        output
    }

    #[test]
    fn frozen_current_build_captures_once_and_renders_identically_by_transport() {
        const MODULE_BASE: u64 = 0x1000_0000;
        let memory = current_frozen_memory();
        let module = current_fixture_module();
        let description = CapturedModuleDescription {
            module: &module,
            image_sha256: CURRENT_SHA256,
        };
        let process = capture_with_decrypt(
            &ProcessFixture(&memory),
            &IdentityDecrypt,
            MODULE_BASE,
            description,
            MemoryTuning::default(),
        )
        .expect("capture frozen current build through process fixture");
        let driver = capture_with_decrypt(
            &DriverFixture(&memory),
            &IdentityDecrypt,
            MODULE_BASE,
            description,
            MemoryTuning::default(),
        )
        .expect("capture frozen current build through driver fixture");
        assert_eq!(process.summary.gnames_walks, 1);
        assert_eq!(process.summary.gobjects_walks, 1);
        assert!(process.summary.property_sanity_samples >= 1);
        assert!(process.capture.snapshot.bootstrap_discoveries.is_empty());
        assert!(process.capture.snapshot.runtime_discoveries.is_empty());

        let root = std::env::temp_dir().join(format!(
            "dumper-pinned-frozen-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let process_output = root.join("process");
        let driver_output = root.join("driver");
        publish(&process, &process_output, None).unwrap();
        publish(&driver, &driver_output, None).unwrap();
        assert_eq!(
            artifact_tree(&process_output),
            artifact_tree(&driver_output)
        );
        assert!(process_output.join("NamesDump.txt").is_file());
        assert!(process_output.join("ObjectsDump.txt").is_file());
        assert!(process_output.join("DUMP").is_dir());
        assert!(!process_output.join("sdk-index.json").exists());
        for (_, bytes) in artifact_tree(&process_output)
            .into_iter()
            .filter(|(path, _)| path.extension().is_some_and(|extension| extension == "h"))
        {
            assert!(
                !String::from_utf8_lossy(&bytes).contains("SDK_Basic.h"),
                "generated package headers must not include dumper-only helpers"
            );
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
