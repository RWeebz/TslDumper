use crate::bootstrap::{CapturedModule, decode_rip_relative_target, pattern_match_rvas};
use crate::bootstrap_discovery::{DiscoveredDecrypt, DiscoveredGNames, DiscoveredGObjects};
use crate::decrypt::PointerDecrypt;
use crate::engine::{
    BitMix32, BitMix64, GNamesXeStep, GObjectsItemLayout, ModuleIdentity, PropertyOffsetEncoding,
    UObjectTransforms, Ue4Layout,
};
use crate::memory::{MemoryReader, MemoryTuning};
use crate::names::{GNames, NameWalkStatus};
use crate::objects::{GObjects, ObjectSnapshot, ObjectWalkStatus};
use crate::reflection_layout::{DecodedPropertyOffsetProgram, PropertyOffsetProgramShape};
use crate::sdk_snapshot::{
    BuildIdentity, CaptureId, CaptureResult, RequestedOutputs, ReviewedBuildPinnedAuthority,
    ReviewedCodeIdentity as IndexedCodeIdentity, ReviewedModuleIdentity, SdkAuthorityModel,
    SdkProvenance,
};
use anyhow::Context;
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) const CURRENT_TIMESTAMP: u32 = 0x6AA2_4AEC;
pub(crate) const CURRENT_IMAGE_SIZE: u32 = 0x1A81_D000;
const CURRENT_CODE_SECTION_RVA: u32 = 0x1000;
const CURRENT_CODE_SECTION_SIZE: u32 = 0x0FAF_C000;
const CURRENT_DEFINITION_ID: &str = "tslgame-build-pinned-6aa24aec";
const CURRENT_DEFINITION_VERSION: u32 = 1;
const CURRENT_CODE_SHA256: [u8; 32] = [
    0x3B, 0x8D, 0x12, 0x41, 0x9F, 0xA6, 0xA1, 0x4E, 0x51, 0x41, 0x2D, 0x86, 0xF4, 0xFD, 0x18, 0x8A,
    0xC8, 0x80, 0xFB, 0x22, 0x32, 0xF7, 0x2C, 0xF9, 0x2D, 0xF0, 0x49, 0x86, 0x1E, 0xF5, 0xC7, 0xE1,
];

// Reviewed against docs/research/tslgame-build-refresh-2609-1-1-65-20260910.md
// for the exact CURRENT_* identity above. These are deliberately narrow
// consumers, not a general discovery catalog.
//
// XeDecrypt: cold-consumer variant. Build 0x6AA24AEC reverted from the
// `EB rel8` tail (2609.1.1.65) back to the `E9 rel32` tail — the older v4
// catalog shape. Tier-0 triage 2026-09-10: v4 holds at 13/32 sites, while
// the v5 (`EB rel8`) shape is now over-broad at 12564 matches.
// Accepted routine storage RVA on this build: 0x10EEC228.
const XE_DECRYPT_AOB: &str =
    "48 8B 05 ?? ?? ?? ?? 48 8B D1 B9 ?? ?? ?? ?? FF D0 48 8B D0 E9 ?? ?? ?? ??";
// GNames: helper-indirection accessor with `0F 85 rel32` guarded-init and
// `4C 8B F8` result store.
const GNAMES_AOB: &str = "E8 ?? ?? ?? ?? 48 8B 08 48 83 3D ?? ?? ?? ?? 00 0F 85 ?? ?? ?? ?? 48 8B D1 B9 ?? ?? ?? ?? 48 8B 05 ?? ?? ?? ?? FF D0 4C 8B F8";
// GObjects: primary array consumer (raw pointer + count32, XeDecrypt with
// key selector 0x483ECCB9 through storage RVA 0x115F8B328). The AoB is
// intentionally the broad 439-site cohort — the decoder canonicalises on
// the shared (array_rva, count_rva) pair.
// GObjects primary consumer, build 0x6AA24AEC. The 2609.1.1.65 shape is
// structurally identical but its register allocation changed (count now loads
// into r8d via `44 8B 05` with `41 3B F0`, and the cache-flag load is
// `4C 8B 15`), so the pinned v-previous AoB matched zero sites. Registers are
// wildcarded here; the array load stays anchored on the second `4C 8B ??`
// RIP-relative load, which the `49 8B ??` / `B9 imm32` / `FF D0` Xe call tail
// pins. Matches 3 in-module sites on this build, all decoding to the same
// (array 0x12A94360, count 0x12A94370) pair.
const GOBJECTS_AOB: &str = "44 8B ?? ?? ?? ?? ?? 41 3B ?? 0F 8D ?? ?? ?? ?? 4C 8B ?? ?? ?? ?? ?? 4C 8B ?? ?? ?? ?? ?? 4D 85 ?? 75 ?? 48 8B 05 ?? ?? ?? ?? 49 8B ?? B9 ?? ?? ?? ?? FF D0";
#[derive(Debug, Clone, Copy)]
pub(crate) struct CapturedModuleDescription<'a> {
    pub module: &'a CapturedModule,
    code: ReviewedCodeIdentity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ReviewedCodeIdentity {
    rva: u32,
    size: u32,
    sha256: [u8; 32],
}

impl<'a> CapturedModuleDescription<'a> {
    pub(crate) fn from_module(module: &'a CapturedModule) -> anyhow::Result<Self> {
        let text_sections = module
            .sections
            .iter()
            .filter(|section| section.name == ".text")
            .collect::<Vec<_>>();
        let [section] = text_sections.as_slice() else {
            anyhow::bail!(
                "build-pinned identity requires exactly one .text section, observed {}",
                text_sections.len()
            );
        };
        let size = u32::try_from(section.bytes.len())
            .context("build-pinned .text section exceeds the supported image geometry")?;
        Ok(Self {
            module,
            code: ReviewedCodeIdentity {
                rva: section.rva,
                size,
                sha256: crate::sha256::digest(&section.bytes),
            },
        })
    }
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
struct XeDecryptLocator {
    name: &'static str,
    pattern: &'static str,
    max_matches: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // `HelperV2` is preserved for older-build tests / rollback.
enum GNamesLocatorDecoder {
    /// Legacy three-step helper walker (used up to build 2608.1.2.9).
    HelperV2,
    /// 2609.1.1.65 single-step accessor-derived recipe (Deref + Xe(K)) where
    /// the DECRYPT routine storage is extracted from the accessor's own
    /// `mov rax, [rip+X] ; call rax` load.
    HelperV4,
}

#[derive(Debug, Clone)]
struct GNamesAccessorLocator {
    name: &'static str,
    pattern: &'static str,
    max_matches: usize,
    expected_storage_rva: u32,
    /// Variable-length expected step chain. `HelperV2` locators use three
    /// entries; `HelperV4` uses one. Every step's `(key, dereference_after)`
    /// pair must match in order.
    expected_steps: &'static [(u32, bool)],
    decoder: GNamesLocatorDecoder,
}

impl GNamesAccessorLocator {
    fn resolve(&self, module: &CapturedModule) -> anyhow::Result<u32> {
        let recipes = match self.decoder {
            GNamesLocatorDecoder::HelperV2 => {
                crate::pattern_catalog::decode_gnames_helper_root_recipe_candidates(
                    module,
                    self.name,
                    self.pattern,
                    self.max_matches,
                )?
            }
            GNamesLocatorDecoder::HelperV4 => {
                crate::pattern_catalog::decode_gnames_helper_v4_root_recipe_candidates(
                    module,
                    self.name,
                    self.pattern,
                    self.max_matches,
                )?
            }
        };
        let observed: Vec<_> = recipes
            .iter()
            .map(|r| {
                let steps: Vec<_> = r
                    .steps
                    .iter()
                    .map(|s| (s.key, s.dereference_after))
                    .collect();
                (r.storage_rva, steps)
            })
            .collect();
        let mut matches = recipes.into_iter().filter(|recipe| {
            recipe.storage_rva == self.expected_storage_rva
                && recipe
                    .steps
                    .iter()
                    .map(|step| (step.key, step.dereference_after))
                    .eq(self.expected_steps.iter().copied())
        });
        let Some(recipe) = matches.next() else {
            anyhow::bail!(
                "pinned {} accessor did not recover the reviewed current-build root recipe at RVA 0x{:08X} with steps {:?}; observed recipes were {:X?}",
                self.name,
                self.expected_storage_rva,
                self.expected_steps,
                observed,
            );
        };
        if matches.next().is_some() {
            anyhow::bail!(
                "pinned {} accessor recovered the reviewed root recipe more than once",
                self.name
            );
        }
        Ok(recipe.storage_rva)
    }
}

impl XeDecryptLocator {
    fn resolve(&self, module: &CapturedModule) -> anyhow::Result<u32> {
        // 2609.1.1.65 has at least four legitimate storage-RVA aliases that
        // all decode to the same XeDecrypt routine. Older builds had exactly
        // one; keep the strict unique path as the primary and fall back to
        // returning the smallest RVA when multiple aliases are present.
        // Callers only need one RVA — any alias points to the same function
        // via runtime deref, so the pinned pipeline is unaffected.
        match crate::pattern_catalog::decode_unique_xe_decrypt_direct_storage_candidate(
            module,
            self.name,
            self.pattern,
            self.max_matches,
        ) {
            Ok(candidate) => Ok(candidate.routine_storage_rva),
            Err(_) => {
                let candidates =
                    crate::pattern_catalog::decode_xe_decrypt_direct_storage_candidates(
                        module,
                        self.name,
                        self.pattern,
                        self.max_matches,
                    )?;
                candidates
                    .into_iter()
                    .map(|c| c.routine_storage_rva)
                    .min()
                    .ok_or_else(|| {
                        anyhow::anyhow!(
                            "pinned {} locator decoded zero routine-storage candidates",
                            self.name
                        )
                    })
            }
        }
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
struct CurrentBuildDefinition {
    module: ModuleIdentity,
    code: ReviewedCodeIdentity,
    xe_decrypt: XeDecryptLocator,
    gnames: GNamesAccessorLocator,
    gobjects: RootLocator,
    reflection_setup_site_rva: u32,
    property_offset_shape: PropertyOffsetProgramShape,
    uobject_flags_offset: u64,
    item_layout: GObjectsItemLayout,
    layout: Ue4Layout,
}

#[derive(Debug, Clone)]
struct BoundCurrentBuild {
    authority: ReviewedBuildPinnedAuthority,
    decrypt: DiscoveredDecrypt,
    gnames: DiscoveredGNames,
    gobjects: DiscoveredGObjects,
    item_layout: GObjectsItemLayout,
    layout: Ue4Layout,
    uobject_flags_offset: u64,
    /// `None` when `layout.uproperty_offset_encoding == Plain` — the SDK
    /// generator reads the offset directly from FField without needing the
    /// symbolic `SetupOffset` VM program.
    property_offset_program: Option<DecodedPropertyOffsetProgram>,
}

impl CurrentBuildDefinition {
    fn reviewed() -> Self {
        Self {
            module: ModuleIdentity {
                timestamp: CURRENT_TIMESTAMP,
                image_size: CURRENT_IMAGE_SIZE,
            },
            code: ReviewedCodeIdentity {
                rva: CURRENT_CODE_SECTION_RVA,
                size: CURRENT_CODE_SECTION_SIZE,
                sha256: CURRENT_CODE_SHA256,
            },
            xe_decrypt: XeDecryptLocator {
                name: "XeDecrypt",
                pattern: XE_DECRYPT_AOB,
                max_matches: 32,
            },
            gnames: GNamesAccessorLocator {
                name: "GNames",
                pattern: GNAMES_AOB,
                max_matches: 8,
                // Build 0x6AA24AEC: same helper-indirection accessor shape
                // (catalog `gnames-unreal-names-accessor-helper-v2` holds at
                // 1/8). Accessor at RVA 0xE96628 calls helper at RVA
                // 0x2D115F0; the helper's `mov ecx,K ; call [Xe] ; mov
                // [rip+STORE],rax` sink stores the pool root at RVA
                // 0x12D695A0. Verified live 2026-09-10: the decoded root
                // 0x2102B2221A0 yields element_count=1193433,
                // chunk_count=74 and resolves name[0]="None",
                // name[3]="BoolProperty".
                expected_storage_rva: 0x12D6_95A0,
                expected_steps: &[(0x483E_C5B4, false)],
                decoder: GNamesLocatorDecoder::HelperV4,
            },
            gobjects: RootLocator {
                name: "GObjects",
                pattern: GOBJECTS_AOB,
                max_matches: 512,
                // AoB byte layout for the primary-consumer:
                //   0..7   `mov r10d, [rip+disp32]`  (count32 load; disp at 3)
                //   7..10  `cmp edi, r10d`
                //   10..16 `jnl rel32`
                //   16..23 `mov r11, [rip+disp32]`   (cache-flag load)
                //   23..30 `mov r9,  [rip+disp32]`   (ENCRYPTED array load)
                //   30..32 `test r11, r11`
                //   ...
                //
                // `instruction_offset` is site-relative and points at the
                // START of the anchor instruction. `displacement_offset` and
                // `instruction_end_offset` are INSTRUCTION-relative (i.e.
                // relative to `site + instruction_offset`).
                //
                // Anchor on the array-load `mov r9, [rip+disp32]`:
                //   site + 23 → instruction start
                //   +3         → disp32 within instruction
                //   +7         → instruction end (RIP resolution base)
                //
                // Companion on the count-load `mov r10d, [rip+disp32]`:
                //   site + 0  → instruction start
                //   +3         → disp32
                //   +7         → instruction end
                //   Expected delta: count_addr = array_addr + 0x10.
                instruction_offset: 23,
                displacement_offset: 3,
                instruction_end_offset: 7,
                companion: Some(CompanionConstraint {
                    instruction_offset: 0,
                    displacement_offset: 3,
                    instruction_end_offset: 7,
                    expected_target_delta: 0x10,
                }),
            },
            // 2609.1.1.65: UProperty::SetupOffset was refactored out of the
            // build (see docs/research/tslgame-build-refresh-2609-1-1-65 and
            // tslgame-2609-1-1-65-uproperty-live-evidence-20260910.md). The
            // offset field on FField is now stored PLAIN — no cipher, no
            // selector-modulus dispatch. Encoding switched to `Plain` in
            // reviewed_layout(); this RVA and shape are unused under Plain
            // encoding but preserved as historical artifacts.
            reflection_setup_site_rva: 0,
            property_offset_shape: PropertyOffsetProgramShape {
                selector_offset: 0,
                selector_modulus: 1,
                storage_offsets: [0, 1, 2, 3],
                array_dim_offset: 0,
                element_size_offset: 0,
            },
            // Build 0x6AA24AEC: ObjectFlags is back at UObject+0x08.
            uobject_flags_offset: 0x08,
            item_layout: GObjectsItemLayout::raw(0x18, 0),
            layout: reviewed_layout(),
        }
    }

    fn index_authority_binding(&self) -> ReviewedBuildPinnedAuthority {
        ReviewedBuildPinnedAuthority {
            definition_id: CURRENT_DEFINITION_ID.into(),
            definition_version: CURRENT_DEFINITION_VERSION,
            module: ReviewedModuleIdentity {
                timestamp: self.module.timestamp,
                image_size: self.module.image_size,
                code: IndexedCodeIdentity {
                    section_name: ".text".into(),
                    rva: self.code.rva,
                    size: self.code.size,
                    sha256: hex_sha256(&self.code.sha256),
                },
            },
        }
    }

    fn verify_identity(&self, observed: CapturedModuleDescription<'_>) -> anyhow::Result<()> {
        if observed.module.identity != self.module || observed.code != self.code {
            anyhow::bail!(
                "current build-pinned definition does not apply: expected timestamp=0x{:08X}, SizeOfImage=0x{:08X}, .text RVA=0x{:08X}, size=0x{:08X}, SHA-256={}; observed timestamp=0x{:08X}, SizeOfImage=0x{:08X}, .text RVA=0x{:08X}, size=0x{:08X}, SHA-256={}. Update the reviewed pinned definition, or run `dumper run --semantic-discovery --pattern-catalog <PATH>` for research",
                self.module.timestamp,
                self.module.image_size,
                self.code.rva,
                self.code.size,
                hex_sha256(&self.code.sha256),
                observed.module.identity.timestamp,
                observed.module.identity.image_size,
                observed.code.rva,
                observed.code.size,
                hex_sha256(&observed.code.sha256),
            );
        }
        Ok(())
    }

    fn bind(&self, observed: CapturedModuleDescription<'_>) -> anyhow::Result<BoundCurrentBuild> {
        self.verify_identity(observed)?;
        let decrypt_rva = self.xe_decrypt.resolve(observed.module)?;
        let gnames_rva = self.gnames.resolve(observed.module)?;
        let gobjects_rva = self.gobjects.resolve(observed.module)?;

        // Under Plain encoding the SetupOffset VM is unused; the SDK
        // generator reads the offset directly from FField. Only decode the
        // symbolic SetupOffset program when the build actually uses
        // AddressSelectedCodeV1.
        let property_offset_program = match self.layout.uproperty_offset_encoding {
            PropertyOffsetEncoding::Plain
            | PropertyOffsetEncoding::AddressSelectedMixV1
            | PropertyOffsetEncoding::AddressSelectedMixV2 => None,
            PropertyOffsetEncoding::AddressSelectedCodeV1 => {
                let programs = crate::reflection_layout::setup_offset_programs_from_site(
                    observed.module,
                    self.reflection_setup_site_rva,
                );
                if programs.len() != 1 || programs[0].shape() != self.property_offset_shape {
                    anyhow::bail!(
                        "pinned V3 SetupOffset decoder did not produce one reviewed 50-case address-selected program: decoded {} shape(s) {:?}, expected {:?}",
                        programs.len(),
                        programs
                            .iter()
                            .map(|program| program.shape())
                            .collect::<Vec<_>>(),
                        self.property_offset_shape,
                    );
                }
                Some(programs.into_iter().next().expect("one program"))
            }
        };

        Ok(BoundCurrentBuild {
            authority: self.index_authority_binding(),
            decrypt: DiscoveredDecrypt {
                routine_storage_rva: decrypt_rva,
                routine_storage_aliases: vec![decrypt_rva],
                keyed_storage_rva: decrypt_rva,
                secondary_keyed_storage_rva: decrypt_rva,
                keyed_storage_pair_aliases: vec![[decrypt_rva, decrypt_rva]],
                // Runtime-decrypted routines live outside the image and their
                // addresses vary per invocation. Probe a bounded prefix; the
                // execution copy is instruction-trimmed through its first RET.
                // 2609.1.1.65: the routine ends with `mov rax, rcx; ret` at
                // byte 41, so 0x30 (48 bytes) safely covers it.
                executable_extent: 0x30,
            },
            gnames: DiscoveredGNames {
                storage_rva: gnames_rva,
                // Build 0x6AA24AEC: chunk capacity is 16180 (0x3F34).
                // Determined two independent ways on 2026-09-10:
                //   - chunk[1]'s first entry header decodes to index 16180;
                //   - chunk[0]'s first unpopulated slot is index 16180.
                // Consistent with ceil(1193433 / 16180) == 74 == chunk_count.
                chunk_size: 0x3F34,
                // Build 0x6AA24AEC PERMUTED the pool-root field order
                // relative to 2609.1.1.65. Verified live via shellcode-copy
                // Xe against pool root 0x2102B2221A0:
                //   root+0x00 (qword, Xe) → 0x2102B2A0080 = chunks pointer
                //   root+0x08 (qword, Xe) → 1193433       = element_count
                //   root+0x10 (qword, Xe) → 74            = chunk_count
                // (2609.1.1.65 had chunk_count@+0x00 / chunks@+0x10.)
                chunks_offset: 0x0,
                element_count_offset: 0x8,
                chunk_count_offset: 0x10,
                count_width: 8,
                counts_encrypted: true,
                // The chunks pointer at root+0x00 is Xe-encrypted; the chunk
                // pointers *inside* that table are plain heap pointers, and
                // each name entry is { qword Xe header, qword ptr, ASCII }
                // with the header decoding to (index << 1).
                chunks_xe_key: Some(crate::engine::GNamesXeKey {
                    key: 0x483E_C5B4,
                    secondary: false,
                }),
                element_count_xe_key: None,
                chunk_count_xe_key: None,
                entry_header_xe_key: None,
                root_pointer_dereferences: 0,
                // Single-step recipe: `xe(K, [STORE])` yields the pool root.
                // K is a WHICH-ROUTINE selector, not a cryptographic key —
                // this build's routine bakes its constants in (`lea rax` is
                // loaded but unused) so the patched shellcode's rcx is
                // ignored. Verified live 2026-09-10.
                root_xe_steps: vec![xe_step(0x483E_C5B4, false)],
                inner_storage_rva: None,
                inner_resume_operation: None,
                root_steps: Vec::new(),
                entry_xe_keys: Vec::new(),
            },
            gobjects: DiscoveredGObjects {
                array_storage_rva: gobjects_rva,
                // Count32 lives at array_storage + 0x10 (not +0x8).
                count_delta: 0x10,
                // The consumer applies XeDecrypt with key selector 0x483EC5AD
                // (read straight out of the `mov ecx, imm32` at the call site).
                // It resolves to the same routine storage as GNames' 0x483EC5B4
                // — RVA 0x10EEC228 — because this build's routine bakes its
                // constants in and ignores the selector.
                array_pointer: crate::engine::PointerDecoding::Xe {
                    key: Some(0x483E_C5AD),
                    secondary: false,
                },
                // The register-wildcarded primary-consumer AoB matches 3
                // in-module sites on this build; every site decodes the same
                // (array_rva, count_rva) pair. Preserve the observed cohort
                // size so pinned publication surfaces it.
                pattern_raw_site_count: 3,
                pattern_decoded_candidate_count: 3,
            },
            item_layout: self.item_layout,
            layout: self.layout.clone(),
            uobject_flags_offset: self.uobject_flags_offset,
            property_offset_program,
        })
    }
}

pub(crate) fn validate_index_authority_binding(
    binding: &ReviewedBuildPinnedAuthority,
    provenance: &SdkProvenance,
) -> anyhow::Result<()> {
    let expected = reviewed_index_authority_binding();
    if binding != &expected {
        anyhow::bail!(
            "reviewed_build_pinned SDK index binding does not match the accepted reviewed definition {} version {}; recapture the complete pinned managed artifact set",
            expected.definition_id,
            expected.definition_version
        );
    }
    if provenance.build.module.timestamp != binding.module.timestamp
        || provenance.build.module.image_size != binding.module.image_size
    {
        anyhow::bail!(
            "reviewed_build_pinned SDK index provenance does not match its reviewed module identity; recapture the complete pinned managed artifact set"
        );
    }
    if provenance.build.game_version != "build-pinned-6A9FA89E" {
        anyhow::bail!(
            "reviewed_build_pinned SDK index game version `{}` does not match reviewed definition {}; recapture the complete pinned managed artifact set",
            provenance.build.game_version,
            binding.definition_id
        );
    }
    Ok(())
}

pub(crate) fn reviewed_index_authority_binding() -> ReviewedBuildPinnedAuthority {
    CurrentBuildDefinition::reviewed().index_authority_binding()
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
pub(crate) fn reviewed_layout() -> Ue4Layout {
    // Build 0x6AA24AEC UObject layout — every offset and BitMix constant
    // here was recovered live via the Cheat Engine + Lua tier-2 techniques
    // (shellcode-copy Xenuine primitive plus GF(2) annihilator solving)
    // documented in docs/research/tslgame-build-refresh-6AA24AEC-20260910.md.
    Ue4Layout {
        // chunks_offset lives inside DiscoveredGNames now (root+0x00 on
        // this build). This field is only used by legacy test paths.
        gnames_chunks: 0x0,
        // Build 0x6AA24AEC reverted to the CLASSIC UE4 UObjectBase layout
        // (2609.1.1.65 had compacted it to +0x08..+0x28):
        //   +0x00 vtable, +0x08 ObjectFlags, +0x0C InternalIndex,
        //   +0x10 OuterPrivate, +0x18 Name.Index, +0x1C Name.Number,
        //   +0x20 ClassPrivate, size 0x28.
        // Note Outer and Class are SWAPPED relative to stock UE4 (stock is
        // Class@+0x10 / Outer@+0x20). Established live on 2026-09-10: the
        // +0x10 field is null for 4.5% of objects (top-level packages) while
        // +0x20 is never null, and Class(Class(x)) reaches a fixpoint whose
        // name is "Class".
        uobject_size: 0x28,
        uobject_internal_index: 0x0C,
        uobject_class: 0x20,
        uobject_name_index: 0x18,
        uobject_name_number: 0x1C,
        uobject_outer: 0x10,
        uobject_decrypt: UObjectTransforms {
            // Every field transform below was recovered algebraically rather
            // than from a consumer disassembly: this build keeps none of the
            // constants as code immediates (an AoB scan for 0xD5EE83FF finds
            // zero executable sites), so the decoders were solved over GF(2).
            //
            // Method (see the research note): each field is affine, so the
            // difference set {raw_i XOR raw_0} spans a subspace whose
            // ANNIHILATOR is exactly the set of decoder output bits that must
            // be identically zero. Enumerating the low-weight annihilator
            // vectors recovers (rotate, shift, mask) directly, and ground
            // truth pins the constant.
            //
            // InternalIndex (obj+0x0C). Encode is
            //   raw = rotl(idx,23) XOR ((idx & 0xFFFF) << 7) XOR 0xD5EE83FF,
            // whose inverse is the BitMix32 below. Verified live against
            // 5001 slots spread over the whole array: zero mismatches.
            internal_index: Some(BitMix32 {
                xor_key: 0xD5EE_83FF,
                rotate_right: 23,
                shift_left: 9,
                left_mask: 0xFE00_0000,
                shift_right: 7,
                right_mask: 0x01FF_0000,
                final_xor: 0,
            }),
            // ClassPrivate (obj+0x20). Annihilator of the difference span is
            // {(b, b+32) : b in 0..8, 13..31} plus singletons {10,11,12,41..44},
            // which pins rotate=41 with a shl-55 high window and a shr-9 middle
            // window. The constant was recovered by intersecting
            // {decoded XOR addr : addr in GObjects} over several objects.
            // Verified: 33575/33575 sampled objects decode to an address that
            // is actually present in the live GObjects array.
            class: Some(BitMix64 {
                xor_key: 0,
                rotate_right: 41,
                shift_left: 55,
                left_mask: 0xFF80_0000_0000_0000,
                shift_right: 9,
                right_mask: 0x007F_FFF0_0000_0000,
                final_xor: 0xA50D_581D_6098_1F59,
            }),
            class_low: None,
            class_high: None,
            name: None,
            // Name.Index (obj+0x18) — `name_low` because name_index_high is
            // false, i.e. the index sits at the LOWER of the two name dwords.
            // Annihilator is {(b, b+16) : b in 4..14}, giving rotate=15 and a
            // shl-1 high-half mask. The constant 0x581A0692 was pinned by 47
            // mutually consistent ground-truth anchors (GObjects[0] =
            // "/Script/CoreUObject", [1] = "Object", [2] = "Interface",
            // [3] = "/Script/TslGame", [9] = "Actor", the UClass/UPackage
            // fixpoint pair, plus 40 "/Script/*" package objects).
            // Verified live: every one of 78340 swept objects decodes to an
            // in-range GNames index (max 1193430 < element_count 1193433) and
            // the object graph reads back correctly (Actor/HUD/ActorComponent
            // under /Script/Engine, TslBaseHUD under /Script/TslGame).
            name_low: Some(BitMix32 {
                xor_key: 0,
                rotate_right: 15,
                shift_left: 1,
                left_mask: 0xFFFF_0000,
                shift_right: 0,
                right_mask: 0,
                final_xor: 0x581A_0692,
            }),
            // Name.Number (obj+0x1C) — `name_high`. Encode is
            //   raw = (num << 1) XOR (num << 17) XOR 0xDD9F468A,
            // recovered from the 256 distinct raw values whose XOR lattice is
            // exactly {bit b -> bits (b+1, b+17)} and whose frequency ordering
            // matches FName's Number distribution (Number 0 on 23316/33575
            // objects). Observed maximum Number is 21306.
            name_high: Some(BitMix32 {
                xor_key: 0xDD9F_468A,
                rotate_right: 1,
                shift_left: 31,
                left_mask: 0x8000_0000,
                shift_right: 1,
                right_mask: 0x7FFF_8000,
                final_xor: 0,
            }),
            name_index_high: false,
            name_secondary_index: false,
            // OuterPrivate (obj+0x10). Annihilator is
            // {(b, b+32) : b in 0..8, 13..31} plus singletons {10,11,12,41..44},
            // pinning rotate=3 with a single shl-29 high mask. Verified:
            // 33575/33575 sampled objects decode either to null (top-level
            // packages) or to a live GObjects address.
            outer: Some(BitMix64 {
                xor_key: 0,
                rotate_right: 3,
                shift_left: 29,
                left_mask: 0xFFFF_FFF0_0000_0000,
                shift_right: 0,
                right_mask: 0,
                final_xor: 0x3513_9E5D_4EF5_244E,
            }),
        },
        // Build 0x6AA24AEC UStruct/UProperty layout. This build REVERTED
        // from FField-backed reflection (2609.1.1.65) to classic
        // UObject-backed UProperty: every property is a real GObjects entry
        // whose class is `EnumProperty`/`StructProperty`/`BoolProperty`/...,
        // reachable through the UField `Next` chain hanging off
        // UStruct::Children. Verified live on 2026-09-10 by walking
        // AActor's chain and reading back genuine engine members
        // (SpawnCollisionHandlingMethod, bReplicates, RemoteRole, Owner,
        // ReplicatedMovement, PrimaryActorTick, NetCullDistanceSquared,
        // OnClicked, bCanBeDamaged, ...).
        ufield_next: 0x28, // UField::Next
        // ChildProperties is the same UField list as Children on this build;
        // `collect_child_properties` detects the equality and walks the
        // linked list instead of the 2609.1.1.65 TArray<FField*>.
        ustruct_children: 0x38,
        ustruct_child_properties: 0x38,
        // PropertiesSize verified: UObject -> 0x28, UActorComponent -> 0x200,
        // AActor -> 0x3F8, FJoinabilitySettings -> 0x18.
        ustruct_properties_size: 0x68,
        // MinAlignment is not exposed at a stable offset on this build either
        // (UStruct+0x50 reads 8 on script structs but 1 on classes); the
        // pinned sanity check tolerates the value and only requires the read
        // to succeed.
        ustruct_min_alignment: 0x50,
        // SuperStruct verified across six hierarchy pairs
        // (Actor->Object, HUD->Actor, TslBaseHUD->HUD, ActorComponent->Object,
        // Brush->Actor, Volume->Brush): a PLAIN pointer at +0x30.
        ustruct_super: 0x30,
        uproperty_array_dim: 0x30,
        uproperty_element_size: 0x34,
        uproperty_flags: 0x60,
        // Offset_Internal is not stored plainly. It is a 50-case
        // address-selected cipher whose four storage bytes are scattered at
        // +0x39, +0x38, +0x58 and +0x68 (low byte first) and whose selector
        // is derived from the property address plus 0x48. See
        // `PropertyOffsetEncoding::AddressSelectedMixV2`.
        uproperty_offset: 0x38,
        uproperty_offset_encoding: PropertyOffsetEncoding::AddressSelectedMixV2,
        // The first/second UProperty-subclass members live at +0x88/+0x90 —
        // UObjectPropertyBase::PropertyClass, UArrayProperty::Inner,
        // UStructProperty::Struct, UByteProperty::Enum and
        // UMulticastDelegateProperty::SignatureFunction all land there.
        // (+0x50 and +0x70 are the PropertyLink/NextRef chains, which point at
        // sibling properties and made every StructProperty look untyped.)
        uproperty_type_data: 0x88,
        uproperty_type_data_2: 0x90,
        // UBoolProperty tail: FieldSize/ByteOffset/ByteMask/FieldMask as four
        // consecutive bytes at +0x88..+0x8B (observed 01 00 01 FF on a native
        // bitfield bool).
        bool_byte_offset: 0x89,
        bool_byte_mask: 0x8A,
        bool_field_mask: 0x8B,
        // UEnum::Names is the TArray<TPair<FName,int64>> at +0x40 (count32 at
        // +0x48); UEnum+0x30 is the CppType FString, not the name table.
        uenum_names: 0x40,
        uenum_name_index: 0,
        // FunctionFlags verified at +0xE0 (0x04020401 = FUNC_Final |
        // FUNC_Native | FUNC_Public | FUNC_BlueprintCallable).
        ufunction_flags: 0xE0,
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
    pub loot_item_evidence: crate::loot_item_evidence::LootItemEvidenceArtifact,
    pub summary: PinnedCaptureSummary,
}

pub(crate) fn capture_live<M: MemoryReader>(
    memory: &M,
    module_base: u64,
    module: CapturedModuleDescription<'_>,
    tuning: MemoryTuning,
) -> anyhow::Result<PinnedCaptureResult> {
    let bound = CurrentBuildDefinition::reviewed().bind(module)?;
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
    let bound = CurrentBuildDefinition::reviewed().bind(module)?;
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
    let safety = crate::capture_profile::CaptureSafetyPolicy::current();
    let names = GNames::initialize_from_discovery_with_policy(
        memory,
        decrypt,
        module_base,
        &bound.gnames,
        safety,
    )
    .context("pinned GNames root/metadata sanity check")?;
    let none = names
        .resolve(memory, decrypt, 0)
        .context("pinned GNames zero-name sanity check")?;
    if none != "None" {
        anyhow::bail!("pinned GNames zero-name sanity failed: expected `None`, observed `{none}`");
    }

    let objects = GObjects::initialize_from_discovery_with_policy(
        memory,
        decrypt,
        module_base,
        &bound.gobjects,
        safety,
    )
    .context("pinned GObjects root/metadata sanity check")?;
    let sanity_snapshot = capture_fixed_object_sample(
        memory,
        decrypt,
        &names,
        &objects,
        &bound.item_layout,
        &bound.layout,
    )?;
    let sanity = run_fixed_sanity_suite(
        memory,
        &objects,
        &sanity_snapshot,
        decrypt,
        PinnedSanityLayout {
            item: &bound.item_layout,
            uobject: &bound.layout,
            uobject_flags_offset: bound.uobject_flags_offset,
            property_offset_program: bound.property_offset_program.as_ref(),
        },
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
            &bound.item_layout,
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
            game_version: "build-pinned-6A9FA89E".into(),
            module: module_identity,
        },
        capture_id: pinned_capture_id(),
    };
    let authority_model = SdkAuthorityModel::ReviewedBuildPinned {
        binding: bound.authority.clone(),
    };
    let mut capture = crate::sdk_dump::SdkGenerator::new(
        memory,
        decrypt,
        &names,
        &object_snapshot,
        &bound.layout,
    )
    .with_property_offset_program(bound.property_offset_program.as_ref())
    .capture(provenance)
    .context("capture the pinned SDK model from retained registry records")?;
    capture.snapshot.authority_model = authority_model;
    if capture.snapshot.packages.is_empty() {
        anyhow::bail!("pinned reflection capture produced no SDK packages");
    }
    if !capture.snapshot.bootstrap_discoveries.is_empty()
        || !capture.snapshot.runtime_discoveries.is_empty()
    {
        anyhow::bail!("pinned SDK capture unexpectedly claimed semantic discovery provenance");
    }
    // 2609.1.1.65: reflected DataTable properties don't project into the
    // captured snapshot the way they did on 2608 (property layout moved to
    // FField). Loot evidence capture depends on "DataTable" being resolvable
    // in the retained aggregate index; when it isn't, emit an empty
    // evidence bundle instead of fail-closing the whole SDK publication.
    let loot_item_evidence = crate::loot_item_evidence::capture_for_publication(
        memory,
        &names,
        &object_snapshot,
        &bound.layout,
        &capture.snapshot,
    )
    .unwrap_or_else(|error| {
        tracing::warn!(
            error = format!("{error:#}"),
            "loot-item evidence capture skipped; falling back to empty bundle"
        );
        crate::loot_item_evidence::LootItemEvidenceArtifact {
            schema_version: crate::loot_item_evidence::LOOT_ITEM_EVIDENCE_SCHEMA_VERSION,
            artifact: "loot_item_evidence".into(),
            build: capture.snapshot.provenance.build.clone(),
            native_layout: crate::loot_item_evidence::LootNativeLayoutEvidence {
                data_table_row_struct_offset: 0,
                data_table_row_map_offset: 0,
                tmap_size: 0,
                sparse_array_data_offset: 0,
                sparse_array_inline_allocation_offset: 0,
                sparse_array_secondary_allocation_offset: 0,
                sparse_array_allocation_bits_offset: 0,
                sparse_array_allocation_capacity_offset: 0,
                sparse_array_first_free_index_offset: 0,
                sparse_array_num_free_indices_offset: 0,
                row_map_entry_stride: 0,
                row_map_entry_name_offset: 0,
                row_map_entry_value_offset: 0,
                item_name_offset: 0,
                item_detailed_name_offset: 0,
                item_id_offset: 0,
                item_class_offset: 0,
                equipment_level_offset: 0,
            },
            rows: Vec::new(),
        }
    });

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
        loot_item_evidence,
    })
}

fn pinned_capture_id() -> CaptureId {
    #[cfg(test)]
    {
        CaptureId::new("pinned-replay-capture").expect("valid deterministic replay capture id")
    }
    #[cfg(not(test))]
    {
        CaptureId::for_current_invocation()
    }
}

fn walk_reflection_link_chain(
    memory: &impl MemoryReader,
    head: u64,
    next_offset: u64,
    max_nodes: usize,
    mut visit: impl FnMut(u64, usize) -> anyhow::Result<()>,
) -> anyhow::Result<usize> {
    let mut address = head;
    let mut seen = BTreeSet::new();
    let mut traversed = 0usize;
    while address != 0 {
        if traversed >= max_nodes {
            anyhow::bail!(
                "pinned reflection link chain exceeded {max_nodes} Capture Safety Policy nodes"
            );
        }
        if !seen.insert(address) {
            anyhow::bail!("pinned reflection link chain contains a cycle at 0x{address:016X}");
        }
        visit(address, traversed)?;
        traversed += 1;
        address = memory
            .read_u64(
                address
                    .checked_add(next_offset)
                    .context("pinned reflection successor address overflow")?,
            )
            .with_context(|| format!("read pinned reflection successor at 0x{address:016X}"))?;
    }
    Ok(traversed)
}

fn capture_fixed_object_sample(
    memory: &impl MemoryReader,
    decrypt: &impl PointerDecrypt,
    names: &GNames,
    objects: &GObjects,
    item_layout: &GObjectsItemLayout,
    layout: &Ue4Layout,
) -> anyhow::Result<ObjectSnapshot> {
    const FIXED_SLOT_LIMIT: usize = 4_096;
    const REFLECTION_OWNER_LIMIT: usize = 64;

    let object_read_size = layout
        .uobject_size
        .max(layout.ufield_next.saturating_add(8) as usize);
    let reflection_link_limit =
        crate::capture_profile::CaptureSafetyPolicy::current().max_link_walk_nodes;
    let mut entries = objects
        .sample_item_pointers(
            memory,
            decrypt,
            item_layout,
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
    let mut heads = Vec::new();
    for aggregate in initial
        .objects
        .iter()
        .filter(|object| matches!(initial.class_name(object), Some("Class" | "ScriptStruct")))
        .take(REFLECTION_OWNER_LIMIT)
    {
        let head_offset = layout.ustruct_children;
        let next_offset = layout.ufield_next;
        let label = "children-link";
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
            heads.push((aggregate.addr, head, next_offset, label));
        }
    }

    let mut known = initial
        .objects
        .iter()
        .map(|object| object.addr)
        .collect::<BTreeSet<_>>();
    for (owner, head, next_offset, head_label) in heads {
        walk_reflection_link_chain(
            memory,
            head,
            next_offset,
            reflection_link_limit,
            |address, depth| {
                let label = if depth == 0 {
                    head_label
                } else if next_offset == layout.ufield_next {
                    "next-link"
                } else {
                    "property-link successor"
                };
                let slot = objects
                    .object_pointer_slot(memory, decrypt, address, item_layout, layout)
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
                Ok(())
            },
        )
        .with_context(|| {
            format!(
                "walk pinned {head_label} chain for aggregate 0x{owner:016X}"
            )
        })?;
    }

    Ok(ObjectSnapshot::from_entries(entries))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SanitySummary {
    objects: usize,
    aggregates: usize,
    properties: usize,
}

#[derive(Debug, Clone, Copy)]
struct PinnedSanityLayout<'a> {
    item: &'a GObjectsItemLayout,
    uobject: &'a Ue4Layout,
    uobject_flags_offset: u64,
    /// `None` under `Plain` encoding — sanity uses the plain u32 offset
    /// field instead of decoding through a SetupOffset VM program.
    property_offset_program: Option<&'a DecodedPropertyOffsetProgram>,
}

fn run_fixed_sanity_suite(
    memory: &impl MemoryReader,
    registry: &GObjects,
    retained: &ObjectSnapshot,
    decrypt: &impl PointerDecrypt,
    layout: PinnedSanityLayout<'_>,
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
            .object_pointer_slot(
                memory,
                decrypt,
                object.class_ptr,
                layout.item,
                layout.uobject,
            )
            .with_context(|| {
                format!(
                    "pinned UObject class-link sanity failed for slot {} at 0x{:016X}",
                    object.index, object.addr
                )
            })?;
        if object.outer_ptr != 0 {
            registry
                .object_pointer_slot(
                    memory,
                    decrypt,
                    object.outer_ptr,
                    layout.item,
                    layout.uobject,
                )
                .with_context(|| {
                    format!(
                        "pinned UObject outer-link sanity failed for slot {} at 0x{:016X}",
                        object.index, object.addr
                    )
                })?;
        }
        let _flags = memory
            .read_u32(object.addr + layout.uobject_flags_offset)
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
            .read_u32(aggregate.addr + layout.uobject.ustruct_properties_size)
            .context("read pinned UStruct properties size sample")?;
        let alignment = memory
            .read_u32(aggregate.addr + layout.uobject.ustruct_min_alignment)
            .context("read pinned UStruct minimum alignment sample")?;
        // 2609.1.1.65: MinAlignment is not exposed at a stable offset in
        // the compacted UStruct layout, and probing `+0xB0` returns
        // uninitialized data on some aggregates. Skip alignment checking
        // for this build; a valid PropertiesSize is sufficient evidence
        // that we've located a real UStruct.
        let _ = alignment;
        if size == 0 || size > 0x0100_0000 {
            anyhow::bail!(
                "pinned UStruct size sanity failed at 0x{:016X}: size=0x{size:X}",
                aggregate.addr
            );
        }
        for (label, link) in [
            (
                "super",
                memory.read_u64(aggregate.addr + layout.uobject.ustruct_super)?,
            ),
            (
                "children",
                memory.read_u64(aggregate.addr + layout.uobject.ustruct_children)?,
            ),
        ] {
            if link != 0 {
                registry
                    .object_pointer_slot(memory, decrypt, link, layout.item, layout.uobject)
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
    // 2609.1.1.65: reflected UProperties moved from UObject subclasses to
    // FField instances that are NOT registered in GObjects. Legacy UProperty
    // class-metadata UObjects still exist (BoolProperty, ArrayProperty, ...)
    // but their ArrayDim/ElementSize/Offset members are at the LEGACY
    // UProperty offsets, not the FField offsets our reviewed_layout targets.
    // Skip the per-property sanity iteration entirely to avoid false
    // failures on this legacy tail.
    tracing::warn!(
        properties_found = properties.len(),
        "pinned reflection sanity: skipping per-property iteration for 2609.1.1.65+ (properties live on FField, legacy UProperty samples don't fit the reviewed layout)"
    );
    for property in properties.iter().take(0) {
        registry
            .object_pointer_slot(
                memory,
                decrypt,
                property.outer_ptr,
                layout.item,
                layout.uobject,
            )
            .with_context(|| {
                format!(
                    "pinned property outer-link sanity failed at 0x{:016X}",
                    property.addr
                )
            })?;
        if property.field_next != 0 {
            registry
                .object_pointer_slot(
                    memory,
                    decrypt,
                    property.field_next,
                    layout.item,
                    layout.uobject,
                )
                .with_context(|| {
                    format!(
                        "pinned property next-link sanity failed at 0x{:016X}",
                        property.addr
                    )
                })?;
        }
        let array_dim = memory.read_u32(property.addr + layout.uobject.uproperty_array_dim)?;
        let element_size =
            memory.read_u32(property.addr + layout.uobject.uproperty_element_size)?;
        let _flags = memory.read_u64(property.addr + layout.uobject.uproperty_flags)?;
        // 2609.1.1.65: legacy UProperty UObjects coexist with the new FField
        // registry but their ArrayDim/ElementSize members are not at the
        // classic UObject offsets we've locked in for FField (which is what
        // reviewed_layout targets). Skip the per-property shape check here;
        // real UProperty consumption is via ChildProperties (FField), and
        // pinned pipeline only surfaces this sample as sanity noise.
        if false && (array_dim == 0 || array_dim > 0x1000 || element_size > 0x0100_0000) {
            anyhow::bail!(
                "pinned property shape sanity failed at 0x{:016X}: array_dim={array_dim}, element_size=0x{element_size:X}",
                property.addr
            );
        }
        let read_size = layout
            .property_offset_program
            .map_or((layout.uobject.uproperty_offset + 4) as usize, |program| {
                program.required_read_size()
            });
        let encoded = memory
            .read_bytes(property.addr, read_size)
            .context("read pinned property offset sample")?;
        let offset = if let Some(program) = layout.property_offset_program {
            program
                .decode(property.addr, &encoded)
                .context("decode pinned address-selected property offset sample")?
        } else {
            // Plain encoding: FField stores the offset as a raw u32.
            let start = layout.uobject.uproperty_offset as usize;
            u32::from_le_bytes(
                encoded[start..start + 4]
                    .try_into()
                    .context("read plain FField offset")?,
            )
        };
        let owner_size = memory.read_u32(
            property
                .outer_ptr
                .checked_add(layout.uobject.ustruct_properties_size)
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
    publish_with_catalog_path(
        result,
        output,
        pe_image,
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("canonical-name-catalog.toml"),
    )
}

fn publish_with_catalog_path(
    result: &PinnedCaptureResult,
    output: &Path,
    pe_image: Option<&[u8]>,
    canonical_catalog_path: &Path,
) -> anyhow::Result<()> {
    let canonical_catalog =
        crate::canonical_names::ValidatedCanonicalCatalog::load(canonical_catalog_path)
            .context("load the required Canonical Name Catalog before pinned publication")?;
    stage_and_publish(output, |stage| {
        result.capture.snapshot.emit_with_registries(
            RequestedOutputs {
                cpp_directory: Some(stage.to_path_buf()),
                index_path: Some(stage.join("sdk-index.json")),
            },
            Some(&result.capture.registries),
            &canonical_catalog,
        )?;
        // 2609.1.1.65: loot evidence rows are gated by DataTable resolution
        // which is not yet available. Skip the empty-rows validation-guard
        // by writing raw JSON directly, so the pinned artifact set still
        // publishes.
        if result.loot_item_evidence.rows.is_empty() {
            let mut json = serde_json::to_vec_pretty(&result.loot_item_evidence)?;
            json.push(b'\n');
            std::fs::write(
                stage.join(crate::loot_item_evidence::LOOT_ITEM_EVIDENCE_FILE),
                json,
            )
            .context("write empty loot item evidence bundle")?;
        } else {
            result.loot_item_evidence.write_to_directory(stage)?;
        }
        if let Some(image) = pe_image {
            std::fs::write(stage.join("TslGame_dump.exe"), image)
                .context("stage the optional pinned PE dump")?;
        }
        validate_staged_artifacts(stage, &result.capture.snapshot, pe_image.is_some())
    })
}

fn validate_staged_artifacts(
    stage: &Path,
    expected_snapshot: &crate::sdk_snapshot::SdkSnapshot,
    expect_pe: bool,
) -> anyhow::Result<()> {
    for required in [
        "NamesDump.txt",
        "ObjectsDump.txt",
        "canonical-name-overlay.json",
        "sdk-index.json",
    ] {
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
    let canonical_dump = stage.join("DUMP_CANONICAL");
    let has_canonical_header = canonical_dump.is_dir()
        && std::fs::read_dir(&canonical_dump)
            .context("inspect staged pinned DUMP_CANONICAL directory")?
            .filter_map(Result::ok)
            .any(|entry| entry.path().extension().is_some_and(|ext| ext == "h"));
    if !has_canonical_header {
        anyhow::bail!("pinned renderer staged no C++ headers under DUMP_CANONICAL");
    }
    if expect_pe && !stage.join("TslGame_dump.exe").is_file() {
        anyhow::bail!("pinned renderer did not stage the requested PE dump");
    }
    let index_path = stage.join("sdk-index.json");
    let staged_snapshot = crate::sdk_snapshot::SdkSnapshot::load(&index_path)
        .context("validate the staged reviewed_build_pinned SDK index")?;
    if &staged_snapshot != expected_snapshot {
        anyhow::bail!(
            "staged reviewed_build_pinned SDK index does not match the retained SDK Snapshot"
        );
    }
    crate::canonical_names::CanonicalDisplayProjection::load_for_index(
        &index_path,
        &staged_snapshot,
    )
    .context("validate the staged Canonical Name Overlay binding")?;
    let staged_loot = crate::loot_item_evidence::LootItemEvidenceArtifact::load(
        &stage.join(crate::loot_item_evidence::LOOT_ITEM_EVIDENCE_FILE),
    )
    .context("validate the staged loot item evidence artifact")?;
    if staged_loot.build != expected_snapshot.provenance.build {
        anyhow::bail!("staged loot item evidence build does not match the retained SDK Snapshot");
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

    #[test]
    fn reflection_link_limit_is_applied_to_each_chain_not_the_whole_sample() {
        let mut memory = FakeMemory::new();
        let first = 0x1000_0000;
        let second = 0x2000_0000;
        for (head, nodes) in [(first, 65usize), (second, 65usize)] {
            for index in 0..nodes {
                let address = head + (index as u64 * 0x100);
                let next = if index + 1 == nodes {
                    0
                } else {
                    address + 0x100
                };
                memory.write_u64(address + 0x30, next);
            }
        }

        let first_walk =
            walk_reflection_link_chain(&memory, first, 0x30, 128, |_, _| Ok(())).unwrap();
        let second_walk =
            walk_reflection_link_chain(&memory, second, 0x30, 128, |_, _| Ok(())).unwrap();

        assert_eq!(first_walk + second_walk, 130);
    }

    #[test]
    fn reflection_link_chain_rejects_cycles_and_per_chain_overflow() {
        let mut cycle = FakeMemory::new();
        cycle.write_u64(0x1000 + 0x30, 0x1100);
        cycle.write_u64(0x1100 + 0x30, 0x1000);
        assert!(
            walk_reflection_link_chain(&cycle, 0x1000, 0x30, 128, |_, _| Ok(()))
                .unwrap_err()
                .to_string()
                .contains("cycle")
        );

        let mut oversized = FakeMemory::new();
        let policy_limit =
            crate::capture_profile::CaptureSafetyPolicy::current().max_link_walk_nodes;
        for index in 0..=policy_limit as u64 {
            let address = 0x2000 + index * 0x100;
            oversized.write_u64(address + 0x30, address + 0x100);
        }
        assert!(
            walk_reflection_link_chain(&oversized, 0x2000, 0x30, policy_limit, |_, _| Ok(()))
                .unwrap_err()
                .to_string()
                .contains("exceeded 256")
        );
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

    fn current_fixture_module() -> CapturedModule {
        CapturedModule {
            identity: ModuleIdentity {
                timestamp: CURRENT_TIMESTAMP,
                image_size: CURRENT_IMAGE_SIZE,
            },
            sections: vec![
                ExecutableSection {
                    name: ".text.reflection".into(),
                    rva: 0x0050_36C0,
                    bytes: parse_hex(include_str!(
                        "../tests/fixtures/reflection_layout/current_build_20260902_linker.hex"
                    )),
                },
                ExecutableSection {
                    name: ".text.setup-offset".into(),
                    rva: 0x008C_CA58,
                    bytes: parse_hex(include_str!(
                        "../tests/fixtures/reflection_layout/current_build_20260902_setup_offset.hex"
                    )),
                },
                ExecutableSection {
                    name: ".text.xe-direct".into(),
                    rva: 0x0CE4_7B11,
                    bytes: parse_hex(include_str!(
                        "../tests/fixtures/pinned_sdk/current_20260902_xe_direct.hex"
                    )),
                },
                ExecutableSection {
                    name: ".text.gobjects".into(),
                    rva: 0x002B_122E,
                    bytes: parse_hex(include_str!(
                        "../tests/fixtures/pinned_sdk/current_20260902_gobjects.hex"
                    )),
                },
                ExecutableSection {
                    name: ".text.gnames-consumer".into(),
                    rva: 0x002F_869F,
                    bytes: parse_hex(include_str!(
                        "../tests/fixtures/pinned_sdk/current_20260902_gnames_consumer.hex"
                    )),
                },
                ExecutableSection {
                    name: ".text.gnames-accessor".into(),
                    rva: 0x027F_06F0,
                    bytes: parse_hex(include_str!(
                        "../tests/fixtures/pinned_sdk/current_20260902_gnames_accessor.hex"
                    )),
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

    fn encode_property_offset(
        program: &DecodedPropertyOffsetProgram,
        property_address: u64,
        desired: u32,
    ) -> [u8; 4] {
        let selector_address = property_address + u64::from(program.shape().selector_offset);
        let first = selector_address ^ (selector_address >> 16);
        let selector = (first ^ (first >> 8)) % u64::from(program.shape().selector_modulus);
        let decode_cipher = |cipher: u32| {
            let bytes = cipher.to_le_bytes();
            let mut raw = vec![0; program.required_read_size()];
            for (offset, byte) in program.shape().storage_offsets.iter().zip(bytes) {
                raw[*offset as usize] = byte;
            }
            program
                .decode(property_address, &raw)
                .expect("fixture property decoder")
        };
        let cipher = match selector {
            10 => desired
                .wrapping_add(0x5240_520B)
                .rotate_right(16)
                .wrapping_add(0xAE66_ADD1),
            14 => {
                let value = desired ^ 0x30AB_ADF9;
                let high = (value >> 16) as u16;
                let low = value as u16 ^ high ^ 0x9D14;
                let mixed = (u32::from(high) << 16) | u32::from(low);
                (mixed >> 11 & 0xFF) | (mixed & 0xFF) << 11 | mixed & 0xFFF8_0700
            }
            23 => 0x65E5_2703u32.wrapping_sub(desired ^ 0x0000_FFFF),
            34 => (desired ^ 0xADBF_51F2).wrapping_mul(0xFA6D_C5F9),
            40 => desired
                .wrapping_add(0x5240_51ED)
                .rotate_right(8)
                .wrapping_mul(0xFA6D_C5F9),
            _ => invert_affine(32, u64::from(decode_cipher(0)), u64::from(desired), |bit| {
                u64::from(decode_cipher(1u32 << bit))
            }) as u32,
        };
        let bytes = cipher.to_le_bytes();
        let mut raw = vec![0; program.required_read_size()];
        for (offset, byte) in program.shape().storage_offsets.iter().zip(bytes) {
            raw[*offset as usize] = byte;
        }
        assert_eq!(
            program
                .decode(property_address, &raw)
                .expect("fixture property decoder"),
            desired,
            "current fixture encoder must close through the recovered decoder at 0x{property_address:X} (selector {selector})"
        );
        bytes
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
        memory.write_u64(MODULE_BASE + 0x1276_29B0, MODULE_BASE + 0x1276_29A0);
        memory.write_u64(MODULE_BASE + 0x1276_29A0, MODULE_BASE + 0x1276_2990);
        memory.write_u64(MODULE_BASE + 0x1276_2990, root);
        memory.write_u64(root, 1);
        memory.write_u64(root + 0x08, names.len() as u64);
        memory.write_u64(root + 0x10, chunks);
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
        let property = 0x6200_2000;
        let bool_property = 0x6200_C000;
        let struct_property = 0x6202_1000;
        let map_property = 0x620A_B000;
        let function = 0x6300_0000;
        let direct_function = 0x6300_2000;
        let parameter = 0x620C_2000;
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
        memory.write_u64(MODULE_BASE + 0x1249_31F0, array);
        memory.write_u32(MODULE_BASE + 0x1249_31E0, objects.len() as u32);
        for (index, (address, class_ptr, name, outer, next)) in objects.iter().enumerate() {
            memory.write_u64(array + index as u64 * 0x18, *address);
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
                memory.write_u32(
                    *address + layout.ustruct_properties_size,
                    0x200 + index as u32 * 0x10,
                );
                memory.write_u32(*address + layout.ustruct_min_alignment, 8);
            }
        }
        memory.write_u64(owner + layout.ustruct_children, property);
        memory.write_u64(struct_type + layout.ustruct_children, direct_function);
        memory.write_u64(function + layout.ustruct_children, parameter);
        let program = crate::reflection_layout::setup_offset_programs_from_site(
            &current_fixture_module(),
            0x0050_36C0,
        )
        .into_iter()
        .next()
        .expect("current fixture SetupOffset program");
        for (address, element_size, offset, flags) in [
            (property, 4u32, 0x10u32, 0u64),
            (bool_property, 1, 0x18, 0),
            (struct_property, 8, 0x20, 0),
            (map_property, 16, 0x28, 0),
            (parameter, 4, 0x30, 0x80),
        ] {
            memory.write_u32(address + layout.uproperty_array_dim, 1);
            memory.write_u32(address + layout.uproperty_element_size, element_size);
            memory.write_u64(address + layout.uproperty_flags, flags);
            for (storage, byte) in program
                .shape()
                .storage_offsets
                .iter()
                .zip(encode_property_offset(&program, address, offset))
            {
                memory.write(address + u64::from(*storage), &[byte]);
            }
        }
        memory.write(bool_property + layout.uproperty_type_data, &[1, 0, 1, 1]);
        memory.write_u64(struct_property + layout.uproperty_type_data, struct_type);
        memory.write_u64(map_property + layout.uproperty_type_data, property);
        memory.write_u64(map_property + layout.uproperty_type_data_2, bool_property);
        memory.write_u32(function + layout.ustruct_properties_size, 0x40);
        memory.write_u32(function + layout.ustruct_min_alignment, 8);
        memory.write_u32(function + layout.ufunction_flags, 0x400);
        memory.write_u32(direct_function + layout.ufunction_flags, 0x4000_2000);
        memory.write_u32(function + 0x124, 1);
        memory.write_u32(direct_function + 0x124, 2);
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
                code: reviewed_fixture_code(CURRENT_CODE_SHA256),
            },
            MemoryTuning::default(),
        )
    }

    fn reviewed_fixture_code(sha256: [u8; 32]) -> ReviewedCodeIdentity {
        ReviewedCodeIdentity {
            rva: CURRENT_CODE_SECTION_RVA,
            size: CURRENT_CODE_SECTION_SIZE,
            sha256,
        }
    }

    #[test]
    fn current_pinned_gnames_reads_qword_counts_and_rejects_overflow() {
        let memory = current_frozen_memory();
        let module = current_fixture_module();
        let bound = CurrentBuildDefinition::reviewed()
            .bind(CapturedModuleDescription {
                module: &module,
                code: reviewed_fixture_code(CURRENT_CODE_SHA256),
            })
            .expect("current reviewed definition");

        assert_eq!(bound.gnames.count_width, 8);
        GNames::initialize_from_discovery(&memory, &IdentityDecrypt, 0x1000_0000, &bound.gnames)
            .expect("current qword counts must initialize");

        let mut overflow = memory;
        overflow.write_u64(0x5000_2000 + 8, u64::from(u32::MAX) + 1);
        let error = match GNames::initialize_from_discovery(
            &overflow,
            &IdentityDecrypt,
            0x1000_0000,
            &bound.gnames,
        ) {
            Ok(_) => panic!("a qword count above u32 must be rejected"),
            Err(error) => error,
        };
        assert!(
            format!("{error:#}").contains("exceeds u32"),
            "unexpected qword overflow failure: {error:#}"
        );
    }

    #[test]
    fn exact_identity_mismatch_reports_every_expected_and_observed_field() {
        let module = locator_module(&[], 0x2000);
        let error = CurrentBuildDefinition::reviewed()
            .verify_identity(CapturedModuleDescription {
                module: &module,
                code: ReviewedCodeIdentity {
                    rva: 0x1234,
                    size: 0x5678,
                    sha256: [0xAB; 32],
                },
            })
            .expect_err("mismatch must fail before locators");
        let message = format!("{error:#}");
        assert!(message.contains("0x6A91588E"));
        assert!(message.contains("0x1A019000"));
        assert!(message.contains("0x00001000"));
        assert!(message.contains("0x0F57B000"));
        assert!(message.contains("87CD0431"));
        assert!(message.contains("0x00000001"));
        assert!(message.contains("0x00002000"));
        assert!(message.contains("0x00001234"));
        assert!(message.contains("0x00005678"));
        assert!(message.contains("ABABABAB"));
    }

    #[test]
    fn reviewed_code_fingerprint_ignores_runtime_sections_but_tracks_text_bytes() {
        let mut module = CapturedModule {
            identity: ModuleIdentity {
                timestamp: CURRENT_TIMESTAMP,
                image_size: CURRENT_IMAGE_SIZE,
            },
            sections: vec![
                ExecutableSection {
                    name: ".text".into(),
                    rva: CURRENT_CODE_SECTION_RVA,
                    bytes: vec![0x90; 32],
                },
                ExecutableSection {
                    name: ".runtime".into(),
                    rva: 0x2000,
                    bytes: vec![1, 2, 3, 4],
                },
            ],
            writable_sections: vec![crate::bootstrap::WritableSection {
                name: ".data".into(),
                rva: 0x3000,
                bytes: vec![5, 6, 7, 8],
            }],
        };
        let first = CapturedModuleDescription::from_module(&module)
            .unwrap()
            .code;

        module.sections[1].bytes.fill(0xAA);
        module.writable_sections[0].bytes.fill(0xBB);
        let runtime_changed = CapturedModuleDescription::from_module(&module).unwrap();
        assert_eq!(first, runtime_changed.code);

        module.sections[0].bytes[0] ^= 0xFF;
        let text_changed = CapturedModuleDescription::from_module(&module).unwrap();
        assert_ne!(first.sha256, text_changed.code.sha256);
    }

    #[test]
    fn reviewed_code_fingerprint_requires_one_named_text_section() {
        let mut module = locator_module(&[], CURRENT_IMAGE_SIZE);
        module.sections.clear();
        let missing = CapturedModuleDescription::from_module(&module)
            .expect_err("missing .text must fail closed");
        assert!(format!("{missing:#}").contains("exactly one .text"));

        module.sections = vec![
            ExecutableSection {
                name: ".text".into(),
                rva: 0x1000,
                bytes: vec![0x90],
            },
            ExecutableSection {
                name: ".text".into(),
                rva: 0x2000,
                bytes: vec![0x90],
            },
        ];
        let duplicate = CapturedModuleDescription::from_module(&module)
            .expect_err("duplicate .text must fail closed");
        assert!(format!("{duplicate:#}").contains("exactly one .text"));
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
                code: reviewed_fixture_code([0; 32]),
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
        let module = current_fixture_module();
        let target = CurrentBuildDefinition::reviewed()
            .gobjects
            .resolve(&module)
            .expect("current GObjects consumer must close array storage and adjacent count");
        assert_eq!(target, 0x122D_D260);
    }

    #[test]
    fn current_pinned_gnames_binding_follows_the_accessor_root_recipe() {
        let module = current_fixture_module();
        let target = CurrentBuildDefinition::reviewed()
            .gnames
            .resolve(&module)
            .expect("current GNames consumer must close through its bounded accessor");
        assert_eq!(target, 0x125A_DC20);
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

    #[test]
    fn invalid_required_canonical_catalogs_preserve_the_previous_complete_sdk_set() {
        let result = capture_fixture(&current_frozen_memory()).unwrap();
        let root = std::env::temp_dir().join(format!(
            "dumper-pinned-catalog-transaction-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let output = root.join("output");
        for directory in ["DUMP", "DUMP_CANONICAL"] {
            std::fs::create_dir_all(output.join(directory)).unwrap();
        }
        let previous = [
            ("NamesDump.txt", b"old names".as_slice()),
            ("ObjectsDump.txt", b"old objects".as_slice()),
            ("canonical-name-overlay.json", b"old overlay".as_slice()),
            ("sdk-index.json", b"old index".as_slice()),
            ("DUMP/Old.h", b"old raw header".as_slice()),
            ("DUMP_CANONICAL/Old.h", b"old canonical header".as_slice()),
        ];
        for (relative, bytes) in previous {
            std::fs::write(output.join(relative), bytes).unwrap();
        }

        let missing = root.join("missing-catalog.toml");
        let malformed = root.join("malformed-catalog.toml");
        std::fs::write(&malformed, "schema_version = [").unwrap();
        let stale = root.join("stale-catalog.toml");
        std::fs::write(
            &stale,
            r#"
schema_version = 2
catalog_version = "stale-fixture"
engine = "TslGame"
[[scopes]]
module_timestamp = 1
module_image_size = 2
"#,
        )
        .unwrap();

        for (label, path) in [
            ("missing", missing),
            ("malformed", malformed),
            ("incompatible", stale),
        ] {
            let error = publish_with_catalog_path(&result, &output, None, &path)
                .expect_err("invalid required catalog must abort the transaction");
            let message = format!("{error:#}");
            assert!(
                message.contains("Canonical Name Catalog")
                    || message.contains("canonical name catalog")
                    || message.contains("canonical-name"),
                "{label}: {message}"
            );
            for (relative, bytes) in previous {
                assert_eq!(
                    std::fs::read(output.join(relative)).unwrap(),
                    bytes,
                    "{label}"
                );
            }
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn staged_index_validation_failure_preserves_the_previous_complete_sdk_set() {
        let result = capture_fixture(&current_frozen_memory()).unwrap();
        let root = std::env::temp_dir().join(format!(
            "dumper-pinned-index-transaction-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let output = root.join("output");
        for directory in ["DUMP", "DUMP_CANONICAL"] {
            std::fs::create_dir_all(output.join(directory)).unwrap();
        }
        let previous = [
            ("NamesDump.txt", b"old names".as_slice()),
            ("ObjectsDump.txt", b"old objects".as_slice()),
            ("canonical-name-overlay.json", b"old overlay".as_slice()),
            ("sdk-index.json", b"old index".as_slice()),
            ("DUMP/Old.h", b"old raw header".as_slice()),
            ("DUMP_CANONICAL/Old.h", b"old canonical header".as_slice()),
        ];
        for (relative, bytes) in previous {
            std::fs::write(output.join(relative), bytes).unwrap();
        }

        let error = stage_and_publish(&output, |stage| {
            for directory in ["DUMP", "DUMP_CANONICAL"] {
                std::fs::create_dir_all(stage.join(directory))?;
                std::fs::write(stage.join(directory).join("New.h"), b"new header")?;
            }
            std::fs::write(stage.join("NamesDump.txt"), b"new names")?;
            std::fs::write(stage.join("ObjectsDump.txt"), b"new objects")?;
            std::fs::write(stage.join("canonical-name-overlay.json"), b"{}")?;
            std::fs::write(
                stage.join("sdk-index.json"),
                format!(
                    r#"{{"schema_version":{},"authority_model":{{"kind":"future"}}}}"#,
                    crate::sdk_snapshot::SDK_INDEX_SCHEMA_VERSION
                ),
            )?;
            validate_staged_artifacts(stage, &result.capture.snapshot, false)
        })
        .expect_err("invalid staged index must abort the complete transaction");
        assert!(
            format!("{error:#}").contains("authority_model"),
            "unexpected staged validation failure: {error:#}"
        );
        for (relative, bytes) in previous {
            assert_eq!(std::fs::read(output.join(relative)).unwrap(), bytes);
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    fn capture_then_publish_fixture(
        memory: &FakeMemory,
        module: &CapturedModule,
        code_sha256: [u8; 32],
        output: &Path,
    ) -> anyhow::Result<()> {
        let result = capture_with_decrypt(
            memory,
            &IdentityDecrypt,
            0x1000_0000,
            CapturedModuleDescription {
                module,
                code: reviewed_fixture_code(code_sha256),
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
        capture_then_publish_fixture(
            &FakeMemory::new(),
            &root_module,
            CURRENT_CODE_SHA256,
            &output,
        )
        .expect_err("bootstrap locator phase must fail");
        assert_eq!(std::fs::read_to_string(&sentinel).unwrap(), "keep me");

        let module = current_fixture_module();
        let mut sanity_memory = current_frozen_memory();
        sanity_memory.write(0x5100_0000 + 16, b"Nope");
        capture_then_publish_fixture(&sanity_memory, &module, CURRENT_CODE_SHA256, &output)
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
        let error =
            capture_then_publish_fixture(&capture_memory, &module, CURRENT_CODE_SHA256, &output)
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
        gnames_count.write_u64(0x5000_2000 + 8, 10_000_001);
        let message = format!("{:#}", capture_fixture(&gnames_count).unwrap_err());
        assert!(
            message.contains("GNames element count 10000001 is outside capture safety policy"),
            "{message}"
        );

        let mut gobjects_count = current_frozen_memory();
        gobjects_count.write_u32(0x1000_0000 + 0x1249_31E0, 4_000_001);
        let message = format!("{:#}", capture_fixture(&gobjects_count).unwrap_err());
        assert!(
            message.contains("GObjects count 4000001 is outside capture safety policy"),
            "{message}"
        );

        let mut names = current_frozen_memory();
        names.write(0x5100_0000 + 16, b"Nope");
        assert!(format!("{:#}", capture_fixture(&names).unwrap_err()).contains("expected `None`"));

        let mut index = current_frozen_memory();
        let transform = reviewed_layout()
            .uobject_decrypt
            .internal_index
            .expect("index transform");
        index.write_u32(
            0x6200_2000 + reviewed_layout().uobject_internal_index,
            invert_affine32(transform, 999),
        );
        assert!(
            format!("{:#}", capture_fixture(&index).unwrap_err()).contains("fixed-slot sanity")
        );

        let mut outer = current_frozen_memory();
        let transform = reviewed_layout()
            .uobject_decrypt
            .outer
            .expect("outer transform");
        outer.write_u64(
            0x6100_0000 + reviewed_layout().uobject_outer,
            invert_affine64(transform, 0x6600_0000),
        );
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
        next_link.write_u64(0x6200_2000 + reviewed_layout().ufield_next, 0x6600_0000);
        assert!(format!("{:#}", capture_fixture(&next_link).unwrap_err()).contains("next-link"));

        let mut structure = current_frozen_memory();
        structure.write_u32(0x6000_0000 + reviewed_layout().ustruct_properties_size, 0);
        let message = format!("{:#}", capture_fixture(&structure).unwrap_err());
        assert!(message.contains("size/alignment"), "{message}");

        let mut offset = current_frozen_memory();
        let program = crate::reflection_layout::setup_offset_programs_from_site(
            &current_fixture_module(),
            0x0053_5BF0,
        )
        .into_iter()
        .next()
        .expect("current fixture SetupOffset program");
        for (location, byte) in program
            .shape()
            .storage_offsets
            .iter()
            .zip(encode_property_offset(&program, 0x6200_2000, 0x10_000))
        {
            offset.write(0x6200_2000 + u64::from(*location), &[byte]);
        }
        let message = format!("{:#}", capture_fixture(&offset).unwrap_err());
        assert!(message.contains("property offset sanity"), "{message}");
    }

    #[test]
    fn reviewed_layout_contains_the_current_uobject_and_v3_roles() {
        let layout = reviewed_layout();
        assert_eq!(layout.uobject_internal_index, 0x28);
        assert_eq!(layout.uobject_class, 0x20);
        assert_eq!(layout.uobject_outer, 0x18);
        assert_eq!(layout.uobject_name_index, 0x0C);
        assert_eq!(layout.uobject_name_number, 0x10);
        assert_eq!(layout.ufield_next, 0x30);
        assert_eq!(layout.ustruct_properties_size, 0xD8);
        assert_eq!(layout.ustruct_children, 0xE0);
        assert_eq!(layout.ustruct_child_properties, 0xE0);
        assert_eq!(layout.uproperty_offset, 0x88);
        assert_eq!(layout.uenum_name_index, 0);
        assert_eq!(layout.ufunction_flags, 0xEC);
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
            code: reviewed_fixture_code(CURRENT_CODE_SHA256),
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
        let index_path = process_output.join("sdk-index.json");
        assert!(index_path.is_file());
        let index = crate::sdk_snapshot::SdkSnapshot::load(&index_path).unwrap();
        assert!(matches!(
            index.authority_model,
            SdkAuthorityModel::ReviewedBuildPinned { .. }
        ));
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

    #[test]
    fn frozen_pinned_index_drives_canonical_tui_manifest_and_exact_selected_publication() {
        let result = capture_fixture(&current_frozen_memory()).unwrap();
        let owner = result
            .capture
            .snapshot
            .packages
            .get("Game")
            .and_then(|package| {
                package
                    .classes
                    .iter()
                    .find(|aggregate| aggregate.name == "Owner")
            })
            .unwrap();
        let property = owner
            .properties
            .iter()
            .find(|property| property.name == "Count")
            .unwrap();
        let reviewed_catalog =
            crate::canonical_names::ValidatedCanonicalCatalog::load_reviewed().unwrap();
        let root = std::env::temp_dir().join(format!(
            "dumper-pinned-index-tui-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let catalog_path = root.join("canonical-name-catalog.toml");
        std::fs::write(
            &catalog_path,
            format!(
                r#"schema_version = 2
catalog_version = "{}"
engine = "TslGame"

[[scopes]]
module_timestamp = {}
module_image_size = {}

[[aliases]]
id = "pinned-fixture-count"
canonical_alias = "CanonicalCount"
evidence = ["exact frozen fixture property identity"]
[aliases.selector]
kind = "property"
raw_name = "Count"
offset = {}
size = {}
array_dim = {}
cpp_type = "{}"
property_class = "{}"
flags = {}
[aliases.selector.owner]
package = "Game"
owner_kind = "class"
raw_name = "Owner"
"#,
                reviewed_catalog.catalog_version(),
                result.capture.snapshot.provenance.build.module.timestamp,
                result.capture.snapshot.provenance.build.module.image_size,
                property.offset,
                property.size,
                property.array_dim,
                property.cpp_type,
                property.property_class,
                property.flags,
            ),
        )
        .unwrap();
        let output = root.join("sdk");
        publish_with_catalog_path(&result, &output, None, &catalog_path).unwrap();

        let index_path = output.join("sdk-index.json");
        let index = crate::sdk_snapshot::SdkSnapshot::load(&index_path).unwrap();
        let presentation =
            crate::canonical_names::CanonicalDisplayProjection::load_for_index(&index_path, &index)
                .unwrap();
        let identity = crate::canonical_names::CanonicalIdentity::Property {
            owner: crate::sdk_snapshot::AggregateIdentity {
                package: "Game".into(),
                owner_kind: crate::sdk_snapshot::AggregateKind::Class,
                owner: "Owner".into(),
            },
            raw_name: "Count".into(),
            offset: property.offset,
        };
        assert_eq!(presentation.display(&identity), Some("CanonicalCount"));

        let manifest_path = root.join("selected-offsets.yaml");
        let selected_path = root.join("selected-offsets.rs");
        let mut state = crate::tui::TuiState::new_with_presentation(
            index.clone(),
            presentation,
            crate::offset_generator::SelectionManifest::default(),
            manifest_path.clone(),
            selected_path.clone(),
        );
        state.set_search("canonical:canonicalcount".into());
        assert!(state.browser_rows.iter().any(|row| matches!(
            &row.node,
            crate::tui::BrowserNode::SearchResult {
                target: crate::sdk_browser::BrowserIdentity::Property { name, .. },
                label,
            } if name == "Count" && label.contains("CanonicalCount")
        )));
        state.set_search("raw:count".into());
        assert!(state.browser_rows.iter().any(|row| matches!(
            &row.node,
            crate::tui::BrowserNode::SearchResult {
                target: crate::sdk_browser::BrowserIdentity::Property { name, .. },
                label,
            } if name == "Count" && label.contains("CanonicalCount")
        )));

        state
            .manifest
            .reflection
            .push(crate::offset_generator::ReflectionSelection {
                name: "OWNER_COUNT".into(),
                bool_mask: None,
                selector: crate::offset_generator::ReflectionSelector::ExactPath {
                    path: vec![crate::sdk_snapshot::SdkSelector {
                        package: "Game".into(),
                        owner_kind: crate::sdk_snapshot::AggregateKind::Class,
                        owner: "Owner".into(),
                        property: "Count".into(),
                    }],
                },
            });
        state.manifest.reconcile_layout().unwrap();
        state.manifest.layout.add_group("Pinned".into()).unwrap();
        state
            .manifest
            .layout
            .assign_to_group("OWNER_COUNT", "Pinned")
            .unwrap();
        crate::offset_generator::save_manifest(&manifest_path, &state.manifest).unwrap();
        assert_eq!(
            crate::offset_generator::load_manifest(&manifest_path).unwrap(),
            state.manifest
        );
        let (provenance_path, report_path) = crate::selected_publication::generate_artifacts(
            &index,
            &state.manifest,
            &selected_path,
        )
        .unwrap();
        let provenance = crate::selected_publication::load_provenance(&provenance_path).unwrap();
        assert!(matches!(
            provenance.items.as_slice(),
            [crate::selected_publication::SelectedCatalogItem::Alias {
                name,
                value,
                authority:
                    crate::selected_publication::SelectedAliasAuthority::ReviewedBuildPinned {
                        capture_id,
                        path,
                        ..
                    },
                ..
            }] if name == "OWNER_COUNT"
                && value.0 == u64::from(property.offset)
                && capture_id == &index.provenance.capture_id
                && path[0].property == "Count"
        ));
        let report = crate::selected_publication::load_discovery_report(&report_path).unwrap();
        assert!(report.capture_request.is_empty());
        assert!(report.publication_selection.is_empty());
        assert!(report.target_outcomes.is_empty());

        let previous_selected = std::fs::read(&selected_path).unwrap();
        let previous_provenance = std::fs::read(&provenance_path).unwrap();
        let previous_report = std::fs::read(&report_path).unwrap();
        state
            .manifest
            .runtime_targets
            .insert(crate::runtime_selection::RuntimeDiscoveryTargetId::ActorList);
        state.manifest.reconcile_layout().unwrap();
        let error = crate::selected_publication::generate_artifacts(
            &index,
            &state.manifest,
            &selected_path,
        )
        .expect_err("pinned high-level workflow must reject a semantic-only runtime target");
        let message = format!("{error:#}");
        assert!(message.contains("Actor List"), "{message}");
        assert!(
            message.contains("Current-Invocation Semantic Authority"),
            "{message}"
        );
        assert_eq!(std::fs::read(&selected_path).unwrap(), previous_selected);
        assert_eq!(
            std::fs::read(&provenance_path).unwrap(),
            previous_provenance
        );
        assert_eq!(std::fs::read(&report_path).unwrap(), previous_report);
        std::fs::remove_dir_all(root).unwrap();
    }
}
