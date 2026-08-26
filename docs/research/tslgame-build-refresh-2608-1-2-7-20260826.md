# TslGame build refresh 2608.1.2.7 (2026-08-26)

Resume checkpoint for the whole-version refresh from pinned `2608.1.1.67`
(`0x6A79AC3D`) to the live build `2608.1.2.7` (`0x6A8C1594`). Follow
`.agents/skills/refresh-tslgame-version/SKILL.md`. Keep Build-Pinned and
Current-Invocation Semantic authorities separate. Read-only research only.

## Scope and final state

- Target build: `v2608.1.2.7`, PE timestamp `0x6A8C1594`.
- Capture date: 2026-08-26 (Asia/Jakarta).
- Requested authority models: both (Reviewed Build-Pinned SDK + Current-Invocation Semantic).
- Final state: **in progress** (read-only establishment + AOB rescan done; captures and static import pending elevation/authorization).
- Read-only live-inspection statement: Cheat Engine used only for process/module
  enumeration, PE reads, bounded AOB scans, disassembly, address/protection info,
  and bounded memory probes. No write, allocation, injection, Auto Assembler,
  debugger, pause, Lua, or code-execution capability used.

| Milestone | Output/state path | Result | Blocker |
| --- | --- | --- | --- |
| Semantic SDK, dumps, and generated offsets | `target/version-refresh-2608.1.2.7/semantic-pass11` and production `output/2608.1.2.7` | **accepted** (exit 0; core_complete + runtime_enrichment_complete) | — |
| Detached selected-offset generation | `output/2608.1.2.7/selected-offsets*` | **accepted** (exit 0; 184 constants; external-consumer coverage v6 resolved) | — |
| Reviewed build-pinned SDK | `target/version-refresh-2608.1.2.7/pinned-passNN` | pending | needs identity re-pin |
| Whole-version refresh | this note | in progress | — |

### Production offset generation (`output/2608.1.2.7`)

Ran the full production flow `run --output output/2608.1.2.7 --semantic-discovery
--generate` (dump) then `offset-generator --index output/2608.1.2.7/sdk-index.json
--selections offset-selections.yaml --output output/2608.1.2.7/selected-offsets.rs
--generate`. Both exit 0. Artifacts: SDK tree + `offsets.rs`/provenance/report +
`selected-offsets.rs` (184 consts), `selected-offsets-runtime-sdk.h`, provenance,
and discovery report.

Completed the previously-incomplete worktree feature so generation could consume
the manifest: bumped `EXTERNAL_CONSUMER_COVERAGE_VERSION` 5 -> 6 and added the 7
reviewed coverage entries (DROPPED_ITEM_ITEM, ITEM_PACKAGE_ITEMS,
DROPPED_ITEM_GROUP_MANAGER, DROPPED_ITEM_GROUP_COMPONENT_ITEM,
ACTOR_BLUEPRINT_CREATED_COMPONENTS, ACTOR_INSTANCE_COMPONENTS,
SCENE_COMPONENT_ATTACH_CHILDREN) to the code contract in
`src/offset_generator.rs`, and updated the `src/selected_publication.rs` fixture
+ the three count-based tests. Full suite now: **570 passed, 0 failed, 4 ignored**;
`cargo fmt --check` and `cargo clippy --all-targets -D warnings` clean.

### Accepted semantic Core Offset Catalog (2608.1.2.7)

```
XENUINE_DECRYPT = 0x108ED528
UWORLD          = 0x12284408   (GWorld storage RVA)
CHUNK_SIZE      = 0x3F00       (16128 FNameEntry ptr slots/chunk; was 0x4040)
GNAMES: storage 0x125158A0, inner 0x12515880 (resume op 4),
  ops [Xe(0x483EC42B), Deref, Xe(0x483EC442), Deref, Xe(0x483EC49D)],
  chunks_member +0x0, element_count +0x10, chunk_count +0x8, count_width 8
GOBJECTS: array 0x12244E60, count 0x12244E68 (After +0x8), array Xe key 0x1,
  item stride 0x18, object ptr +0x0 Raw
UObject: size 0x30, InternalIndex +0x28, Class +0x20 (BitMix64 progB),
  FName index +0x18 / number +0x1C (BitMix32), Outer +0x10 (BitMix64 progA)
Reflection linker RVA 0x49A7B0; Next +0x30, children/link +0xE0;
  UFunction FunctionFlags +0xE8, native dispatch vtable +0x208/+0x210
RUNTIME_ENRICHMENT = Some(): GameInstance +0x8F8, LocalPlayers +0xF0
  (data +0x0/count +0x8/cap +0xC), PlayerController +0x38, ActorLevel +0x9A8,
  ActorContainer +0x2A0, ActorArray +0x0
```

Walk accounting: 1,185,247 names reported / 1,184,796 accepted / 444 empty /
7 unreadable; 233,884 objects reported / accepted; 875 packages; 245 reflection
omissions; 7 eager runtime targets.

## Build identity

Currently pinned (to be replaced): timestamp `0x6A79AC3D`, `SizeOfImage`
`0x1A3CB000`, `.text` RVA `0x1000` size `0x0F798000`, definition
`tslgame-build-pinned-6a79ac3d` (game `2608.1.1.67`).

New live build under refresh:

| Field | Value | Provenance |
| --- | --- | --- |
| Game-version text | `2608.1.2.7` | CE `get_file_version` of the on-disk exe (major 2608, minor 1, release 2, build 7) |
| PE timestamp | `0x6A8C1594` | dumper reconstruction + live mapped COFF `TimeDateStamp` (bytes `94 15 8C 6A`) |
| `SizeOfImage` | `0x19F86000` | dumper `pe-dump` reconstruction (process transport) and CE module size |
| `.text` RVA / VirtualSize | `0x1000` / `0x0F563000` | reconstructed section header |
| `.text` SHA-256 | `7E5E5AC569714891CD466B0A1D074F3F4E79AF4C31DCE883722461541CA80A78` | dumper reconstructed-image `.text` identity (from pinned-baseline mismatch report) |
| Reconstructed dump | `target/version-refresh-2608.1.2.7/TslGame_dump-process.exe`, SHA-256 `ef5d4ddcbdfe49e6609a203dc63c1353403524a4a4cf001445ef649e452d86af` | process-transport `pe-dump`, unelevated |
| Static program identity | pending | no `/current-6A8C1594` program imported into Ghidra yet |
| Live module identity | path `D:\SteamLibrary\steamapps\common\PUBG\TslGame\Binaries\Win64\TslGame.exe` | CE `enum_modules` |

New-build pinned identity constants recovered for `src/pinned_sdk.rs`:

```
CURRENT_TIMESTAMP        = 0x6A8C1594   (was 0x6A79AC3D)
CURRENT_IMAGE_SIZE       = 0x19F86000   (was 0x1A3CB000)
CURRENT_CODE_SECTION_RVA = 0x00001000   (unchanged)
CURRENT_CODE_SECTION_SIZE= 0x0F563000   (was 0x0F798000)
CURRENT_CODE_SHA256      = 7E 5E 5A C5 69 71 48 91 CD 46 6B 0A 1D 07 4F 3F
                           4E 79 AF 4C 31 DC E8 83 72 24 61 54 1C A8 0A 78
CURRENT_DEFINITION_ID    = "tslgame-build-pinned-6a8c1594"
```

Ephemeral (session only, never authority): live PID 38364, module base
`0x7FF6F5EF0000`, module size `0x19F86000` as reported by CE. A second
`TslGame.exe` (PID 41580) exists; PID 38364 was selected deliberately as the
main game (170 modules incl. graphics/onnxruntime, real Steam install path),
not by a foreground heuristic.

Note: the live mapped optional header reads scrambled `SizeOfCode`,
`AddressOfEntryPoint`, and `ImageBase` fields (expected for the BattlEye-mapped
image). COFF `TimeDateStamp`, `NumberOfSections` (17), `SizeOfOptionalHeader`
(0xF0), and the section table read intact. Reconstructed identity
(`SizeOfImage`, `.text` SHA-256) must come from the `pe-dump` reconstruction,
not the raw mapped header.

## MCP session and capability resolution

| Adapter | Instance/process | Program/module | Capability | Status |
| --- | --- | --- | --- | --- |
| Cheat Engine MCP | PID 38364 TslGame.exe (v12.0.0 bridge) | TslGame.exe @ `0x7FF6F5EF0000` | process/module enum, PE reads, bounded AOB, disassembly, protection, bounded probes | resolved, read-only |
| Ghidra MCP | project `TslGame` pid 35736 @ 127.0.0.1:8089 | no `/current-6A8C1594` program yet | decompiler (to resolve) | blocked: needs new-build dump import |
| Driver transport | — | — | complete registry walk / bulk capture | not yet exercised |
| Repository | `target/debug/dumper.exe` | — | decoder/validator/replay | launcher `-PlanOnly` renders OK |

Existing Ghidra programs are for older builds only (`6A59CC87`, `6A6366E0`,
`6A705790`, `6A79AC3D`); none matches `6A8C1594`. Static promotion is blocked
until a reconstructed `6A8C1594` dump is imported (requires separate project-
mutation authorization).

## AOB rescan on live 2608.1.2.7 (read-only, no elevation)

Production `pattern-catalog.yaml` AOBs scanned against the attached module
(`protection=+X`). Match addresses are ephemeral; only cardinality is recorded.

| Family / catalog entry | Max | Live matches | Status |
| --- | ---: | ---: | --- |
| XeDecrypt `tslgame-xedecrypt-direct-cold-consumers-v4` | 32 | 12 | **survives** (RVAs shifted) |
| GNames `tslgame-gnames-unreal-names-accessor-v2` | 8 | 3 | **survives** |
| GObjects `tslgame-gobjects-index-guard-and-storage-v4` | 512 | 0 | **broke** — re-derive |
| UObject internal-index `...-v4` | 512 | 0 | **broke** — re-derive |
| UObject protected-header `...-v4` | 1 | 0 | **broke** — re-derive |
| Reflection linker v3/v4/v5/v6 | 1-4 | 0 | **broke** — prologue present uniquely at RVA `0x49A7B0`; embedded-immediate tail changed |
| Reflection native-dispatch v3/v4/v5/v6 | 1-4 | 0 | **broke** — role present (2 candidate sites via loose prefix `F7 40 08 00 00 00 20 0F 85 ?? ?? ?? ?? 41 F7`); flags-offset immediate changed |
| GWorld `tslgame-gworld-direct-store-v1` | 64 | 15 | **survives** |

In-progress worktree (uncommitted) new families — preserve, revalidate:

| Family | Max | Live matches | Status |
| --- | ---: | ---: | --- |
| `tslgame-projectile-explode-state-and-fuse-timer-v1` | 1 | 0 | **broke** (offset-specific: `0x628`/`0x85E`/`0x824`) — re-derive |
| `tslgame-scene-component-last-update-velocity-v1` | 1 | 1 | **survives** |

Interpretation: XeDecrypt, GNames, GWorld, and last_update_velocity are
structurally stable across the update (only RVAs move — re-derived by capture).
GObjects, both UObject consumers, both Reflection roles, and projectile_warning
require fresh CE→Ghidra→decoder derivation before catalog promotion.

## Worktree preservation

Uncommitted in-progress changes (to preserve, unrelated to the version bump):
`offset-selections.yaml` (external-consumer coverage v5→v6, `COMPONENT_VELOCITY`
→ `LAST_UPDATE_VELOCITY`, dropped-item/component entries), `pattern-catalog.yaml`
(+projectile_warning, +last_update_velocity), `src/pattern_catalog.rs`,
`src/live_capture.rs`, `src/offset_generator.rs`, `src/selected_publication.rs`.

## Transport and elevation

Process transport reads this process **without elevation** in this session
(`pe-dump` and both baseline captures ran from a standard token). Per the user's
instruction, all captures use `--memory-transport process` (not driver). The
`run_refresh_capture.ps1` launcher unconditionally elevates when not admin
(lines 215-273), which would fire a spurious `sudo --inline` UAC; since process
transport is proven unelevated here, captures were run by invoking the compiled
`target/debug/dumper.exe` directly with the launcher-equivalent argument array
and teeing to `<output>.capture.log`. This deviation is recorded intentionally.

## Baseline captures (reproduce the new-build boundary)

| Route | Output | Result | Accounting |
| --- | --- | --- | --- |
| Pinned (default) | `target/version-refresh-2608.1.2.7/pinned-baseline-01` | **fail-closed on identity mismatch**; no output dir, no partial artifacts | expected `0x6A79AC3D`/`0x1A3CB000`/size `0x0F798000`; observed `0x6A8C1594`/`0x19F86000`/size `0x0F563000` |
| Semantic | `target/version-refresh-2608.1.2.7/semantic-baseline-01` | **fail-closed at GNames**; only `diagnostics/` written | XeDecrypt initialized OK; then "validated GNames catalog alternatives decoded no complete accessor root recipes"; candidate accounting unavailable before typed failure boundary |

Bootstrap order confirmed: XeDecrypt (works) -> GNames (first blocker) ->
GObjects -> UObject -> Reflection. XeDecrypt semantic init reported storage
`data_rva=0x108ED528`, keyed ABI, shellcode size 43 (ephemeral live addresses
noted).

## Family re-derivation status

| Family | AOB on new build | Decoder on new build | Work required |
| --- | --- | --- | --- |
| XeDecrypt | v4 matches (12) | semantic init succeeds | revalidate + re-pin RVA only |
| GNames | v2 accessor AOB matches (3) | **decoder fails** | new/updated root-recipe grammar |
| GObjects | v4 AOB 0 matches | n/a | new AOB + likely decoder |
| UObject internal-index | v4 AOB 0 matches | n/a | new AOB + likely decoder |
| UObject protected-header | v4 AOB 0 matches | n/a | new AOB + likely decoder |
| Reflection linker | prologue unique @ RVA `0x49A7B0`, tails 0 | n/a | new AOB variant (v7) |
| Reflection native-dispatch | role present (loose prefix 2 sites), tails 0 | n/a | new AOB variant (v7) |
| GWorld | v1 AOB matches (15) | pending live | revalidate live |
| projectile_warning (in-progress) | v1 AOB 0 | n/a | re-derive offsets |
| last_update_velocity (in-progress) | v1 AOB matches (1) | pending live | revalidate live |

### GNames root-recipe shape change (evidence)

Consumer match `0x356EC2` calls accessor RVA `0xD60ED0` (init guard RVA
`0x108EDA00`, consumer key `0x483EC431`, XeDecrypt storage RVA `0x108EDA28`).
The accessor has no RIP-load-into-RDX root storage; instead it does
`lea rcx,[rsp+30]; call 0x2782690`. Helper `0x2782690` is a magic-static
one-time GNames root initializer (repeated guard calls, `gs:[58]` TLS guard,
bounds compares), then a **single** keyed decrypt (key `0x483EC42B`, XeDecrypt
storage RVA `0x108F8E28`) of encrypted source RVA `0x125158A0` into root pointer
storage RVA `0x108F8E00`. This differs from the 2608.1.1.67 inline 3-keyed-call
root recipe (`inner_storage 0x12762990`, keyed decode/deref x3). The
`gnames_unreal_names_accessor_v3` (inline) decoder cannot parse it; the family
needs a refreshed decoder grammar (a new reviewed decoder kind + fixtures), not
a YAML-only change. All addresses ephemeral; RVAs are build-scoped evidence.

Chunk index math in the accessor uses `imul ...,0x3F00` (candidate CHUNK_SIZE
`0x3F00`=16128 vs prior `0x4040`=16448) — to be confirmed by live GNames walk,
not promoted from disassembly alone.

## Family derivation progress (semantic capture iterations)

Captures run via `target/debug/dumper.exe run --memory-transport process
--process TslGame.exe --output <pass> --semantic-discovery --pattern-catalog
pattern-catalog.yaml --generate` (unelevated, process transport).

| Pass | Change | Result |
| --- | --- | --- |
| 02 | GNames helper-decoder alt added | GNames walk OK (1,185,247 names / 74 chunks); next blocker GObjects |
| 03 | GObjects v5 AOB added | GObjects OK; next blocker UObject |
| 04 | UObject internal-index v5 (wrong anchor) | raw sites OK but 0 word/pointer programs decoded |
| 05 | UObject internal-index v5 (corrected, +0x28) | **6 ambiguous UObject tuples**; needs protected-header disambiguation |

### GNames (fixed, live-validated)

Root recipe moved into a magic-static helper. Added catalog alternative
`tslgame-gnames-unreal-names-accessor-helper-v1` (same consumer AOB, decoder
`gnames_unreal_names_accessor_v2`). Live walk: 1,185,247 names, 74 chunks.

### GObjects (fixed)

Consumer prologue stable; key rotated to `0x483EC492` and the inline-decrypt
fast-path re-emitted (shr18/shl8/or/not/add/ror18/xor). New geometry: array
storage RVA `0x12244E60`, count storage RVA `0x12244E68` (count = array+0x8;
old was array-0x10). Item stride `0x18`, item flags `[+0x8]&0x20000000`
unchanged. Added AOB v5; the prober derives geometry/key from live semantics.

### UObject (in progress — layout shifted +8, FName layout changed)

- InternalIndex moved **+0x20 -> +0x28**. Decode (BitMix32-representable):
  `xor 0xF689CCAE; shl 0x0B & 0xFFFF0000; ror 0x05; xor; final_xor 0x08D9BE35`;
  compared to GObjects count. New AOB v5 matches 465 sites.
- Pooled windows yield two BitMix64 pointer programs whose keys/mask match the
  reflection linker constants (`0x17F81F753765BC4F`, mask `0x7FFF00000000`;
  `0xE23AF896616F9328`, final `0xCEC59BA0ACDC1716`). Candidate Class/Outer at
  +0x10/+0x20; ambiguity unresolved without a protected-header locator.
- FName appears re-packed (decode uses `and 0x0FFF0000`, `shl 0x1C`,
  `or 0x3000`), so name index/number are not simple +8 shifts of old
  `+0x10/+0x14`. Protected-header AOB + possibly FName-layout handling needed.
- Decode programs and the InternalIndex-vs-count validation live in a large
  runtime-unpacked executable region (RVA ~`0x18Exxxxx`) that the dumper's
  process-transport capture DOES include.

### Reflection (AOB located; offsets changed)

Linker prologue unique at RVA `0x49A7B0`; new constant tail:
`48 B8 <k64> 48 BF <k64> 49 B9 00 00 00 00 FF 7F 00 00 49 BA <k64> 49 BD <k64>`
(v6 expected `49 BF ...FF FF FF 01`). Member offsets changed: `Next +0x30`
(was +0x28), children/link `+0xE0` (was +0xD0), plus `+0xD8`/`+0x80`/vtable
`+0x250`. Native-dispatch role present (2 sites via loose prefix). A v7 AOB
plus likely `reflection_layout` decoder updates for the new offsets are needed.

### Not yet reached

GWorld (AOB survives; live-validate), projectile_warning (re-derive),
last_update_velocity (AOB survives; live-validate), then build-pinned re-pin,
selectors/canonical, fixtures, tests, gates.

## ProjectileExplodeState native detector (EXPLODE_STATE)

`EXPLODE_STATE` (external consumer `external-loot-esp`) is an unreflected native
byte on `ATslProjectile`: `+0x628` on 2608.1.1.67, verified live at **`+0x638`**
on 2608.1.2.7 (uniform +0x10 body shift; the reflected sibling
`TimeTillExplosion` moved `0x824 -> 0x834`). It was never emitted before — its
live state is unobservable during a bounded capture (needs an actively-exploding
projectile), and the `projectile_warning` worktree entry was scaffolding only.

Implemented a proper Runtime Semantic Discovery detector,
`runtime_offsets::discover_projectile_explode_state`, that is **code-anchored and
reflection-validated**: it scans `.text` for `movss xmm, [proj + TimeTillExplosion]`
reads whose displacement equals the exact SDK-reflected
`TslProjectile::TimeTillExplosion` offset (proving the base is an exact
`ATslProjectile`), then recovers the preceding `cmp byte [proj + X]` impact guard
on the same base — `X` is ExplodeState. It requires exactly one distinct guard
displacement across all anchored clusters, else a typed `Unsupported` omission.

Wiring: `capture_profile::should_run(ProjectileExplodeState) -> true`;
`LiveRuntimeCapture` runs it and pushes the record;
`offset_generator` emits `EXPLODE_STATE` from a `MemberOffset` record (mirrors
`LAST_UPDATE_VELOCITY`/`ComponentVelocity`). Validated by three fixture tests
(code-anchored `0x638`; fail-closed with no reflected sibling; fail-closed with
no code cluster). `cargo test --bins` 573 passed / 0 failed / 4 ignored; clippy
and fmt clean.

Not yet done: an end-to-end live capture to emit `EXPLODE_STATE` into
`output/2608.1.2.7` (the game/CE were closed at implementation time; a fresh
`run --semantic-discovery --generate` + `offset-generator` will emit it once the
game is running again). The now-redundant `projectile_warning` Pattern Catalog
scaffolding can be removed separately (it still satisfies catalog coverage).

## Snapshots

- Before-edit surface snapshot: `target/version-refresh-2608.1.2.7-before.json`.

## Verification (semantic milestone)

| Gate | Result |
| --- | --- |
| `cargo fmt --all -- --check` | passed |
| `cargo clippy --all-targets -- -D warnings` | passed (fixed 1 mine + 2 pre-existing clippy-1.97 lints) |
| Focused catalog replay tests | passed (reflection/uobject/gnames updated for the new v5/v7/helper entries; old-build accepted entries still (1,1)) |
| `cargo test --bins` | 568 passed, 2 failed, 4 ignored |
| Semantic capture (process transport) | passed; exit 0; core + runtime enrichment complete |
| Pinned baseline | fail-closed on identity mismatch (expected) |
| Temporary-probe scan | clean (no TEMP_REFRESH/debug markers) |
| Before/after surface snapshot diff | `target/version-refresh-2608.1.2.7-surface-diff.json`; all changes accounted |
| `graphify update .` | passed (5,682 nodes, 14,652 edges, 369 communities) |

The 2 test failures are **pre-existing incomplete worktree work**, not the
refresh: the in-progress dropped-item/velocity feature bumped
`offset-selections.yaml` `external_consumer_coverage` to version 6 while
`src/offset_generator.rs` still expects version 5 (`unsupported External
Consumer Coverage version 6 (expected 5)`). Neither file was touched by this
refresh; both tests were already failing on the pre-existing worktree state.

## Refresh changes (this session)

- `pattern-catalog.yaml`: +6 entries for the new build — GNames helper
  alternative, GObjects v5, UObject internal-index v5 + FName-header v5,
  Reflection linker v7 + native-dispatch v7. Old entries retained as history.
- `canonical-name-catalog.toml`: added the `0x6A8C1594` scope (5 -> 6 scopes).
- `src/bootstrap_discovery.rs`: added `class_chain_reaches_self_fixpoint` +
  `select_metaclass_convergent_tuple` — a tuple-count-gated, principled
  Class/Outer tie-breaker (metaclass self-fixpoint) that runs only when more
  than one complete tuple survives. Verified live: it selects Class=+0x20.
- `src/pattern_catalog.rs`: updated the 3 catalog replay-test expectations.
- `src/main.rs`, `src/tui.rs`: pre-existing clippy-1.97 lint fixes.

## Remaining for whole-version completion (build-pinned authority)

The semantic authority for 2608.1.2.7 is fully established. The reviewed
Build-Pinned authority (`src/pinned_sdk.rs`) still targets `0x6A79AC3D` and is a
separate, larger follow-up. Exact recovered values for the re-pin:

- Identity: see "Build identity" constants above (timestamp `0x6A8C1594`, size
  `0x19F86000`, `.text` size `0x0F563000`, SHA-256 `7E5E5AC5...1CA80A78`,
  definition id `tslgame-build-pinned-6a8c1594`, game version `build-pinned-6A8C1594`).
- GObjects: `GOBJECTS_AOB` -> v5 pattern; `RootLocator` companion delta and
  `count_delta` `-0x10` -> `+0x8`; array key `0x483EC492` (prober derives).
- GNames: the pinned `GNamesAccessorLocator` uses the inline decoder; the new
  build needs the helper decoder (make `decode_gnames_helper_root_recipe_candidates`
  non-test) with storage `0x125158A0`, inner `0x12515880`, steps
  `[(0x483EC42B,true),(0x483EC442,true),(0x483EC49D,false)]`, chunks_member
  `+0x0`, element_count `+0x10`, chunk_count `+0x8`, `chunk_size 0x3F00`.
- `reviewed_layout()`: UObject size `0x30`, internal_index `+0x28`, class
  `+0x20`, name_number `+0x1C`, name_index `+0x18`, outer `+0x10` (transforms:
  internal BitMix32 xor `0xF689CCAE`/ror5/shl11/mask `0xFFFF0000`/final
  `0x08D9BE35`; class BitMix64 progB; outer BitMix64 progA; name programs from
  the FName-header window). Reflection: `ufield_next +0x30`,
  `ustruct_children/child_properties +0xE0`, `ufunction_flags +0xE8`;
  `reflection_setup_site_rva` and the remaining UStruct/UProperty/UEnum offsets
  + `property_offset_shape` require one reflection-layout debug capture to read
  the accepted values (not persisted in `sdk-index.json`).
- Pinned replay fixtures under `tests/fixtures/pinned_sdk/` must be regenerated
  from `0x6A8C1594` bytes; then run the default pinned route and compare its
  SDK/build surfaces with the accepted semantic capture.

Also pending (separate from pinned authority): re-prove `offset-selections.yaml`
opaque selectors and `canonical-name-catalog.toml` alias fingerprints against
the new SDK (aliases currently fall back to raw); re-derive the in-progress
`projectile_warning` family (offset-specific AOB broke; `last_update_velocity`
survives); and complete the pre-existing external-consumer v6 feature so the
two failing tests pass.
