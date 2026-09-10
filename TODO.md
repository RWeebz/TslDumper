# TODO — TslGame Dumper

_Last updated: 2026-09-10_

## Build refresh 0x6AA24AEC — `run` green, `offset-generator --generate` blocked

`cargo r -- run` completes on TslGame 0x6AA24AEC: 1,192,987 names, 235,018
objects, reflection omissions 307. GObjects, the whole UObject decoder set, the
UStruct/UProperty layout and the 50-case Offset_Internal cipher are all
recovered and pinned — see
`docs/research/tslgame-build-refresh-6AA24AEC-20260910.md`.

Remaining, in dependency order:

1. **Pattern catalog refresh.** Semantic mode is the prerequisite for
   `offset-generator --generate` (the selections manifest requires
   Current-Invocation Semantic Authority: External Consumer Coverage plus six
   runtime-discovery targets, which a pinned index cannot supply).
   - DONE: retired `tslgame-xedecrypt-direct-cold-consumers-v5` — its
     short-jump shape is now inlined at 12,559 byte-identical sites, above the
     schema's 8192 `max_matches` ceiling and unbounded by any shape
     discriminator. The `E9 rel32` sibling (v4) still holds at 13 sites and
     resolves the same storage RVA, so xe_decrypt coverage is intact.
   - NEXT: `GNames semantic enumeration yielded 0 complete root/chunk/count
     recipes`. The pinned recipe is known-good and is the spec to teach the
     semantic enumerator: root at RVA 0x12D695A0 behind one Xe step
     (selector 0x483EC5B4), chunks at root+0x00, element_count at root+0x08,
     chunk_count at root+0x10, chunk_size 0x3F34, chunk and entry pointers
     PLAIN. Note the field order is permuted relative to 2609.1.1.65.
   - Then work the remaining lost families from the Tier-0 triage table in the
     research note (13 held / 1 over-broad / 32 lost at triage time).

2. **`offset-selections.yaml` raw names.** 58 selectors still miss, all
   downstream of obfuscated `*hex` symbols whose hashes changed with the build
   (37 name a `*hex` property directly; the other 21 name a plain property on a
   `*hex` class that now resolves elsewhere). These need re-identification
   against the new SDK once semantic mode publishes.

CAUTION (still applies): the identity-gated fast paths in
`bootstrap_discovery.rs` and `reflection_layout.rs` key off `CURRENT_TIMESTAMP`
/ `CURRENT_IMAGE_SIZE`, so they now fire for 0x6AA24AEC and return
`reviewed_layout()`. That is correct today, but their comments still say
"2609.1.1.65".
## Build refresh 2609.1.1.65 — status 2026-09-10

**offset-generator side (goal half-1):** works today. Launch it in an
interactive terminal (the tool bails when stdin/stdout aren't a TTY):

```
cargo r -- offset-generator --index output/2608.1.2.9/sdk-index.json
```

Reads the 62 MB 2608.1.2.9 index cleanly through all five startup stages
(Reading → Deserializing → Normalizing → Verifying → Validating). This
gives full TUI browse of the last successful build's SDK.

**run side (goal half-2):** blocked. Three walls hit in order:

1. **XeDecrypt probe size** — pinned `executable_extent: 0x28` truncated
   the routine. Bumped to `0x30` (the routine ends `mov rax, rcx; ret`
   at byte 41). **FIXED.**
2. **UProperty::SetupOffset** gate rejected the retired
   `AddressSelectedCodeV1` shape. Switched `reviewed_layout()` to
   `PropertyOffsetEncoding::Plain`, made `property_offset_program`
   optional throughout the pinned pipeline, dropped the SetupOffset gate
   under Plain. UStruct offsets updated to 2609.1.1.65 layout
   (properties_size=0x38, children=0xC8, child_properties=0xE8).
   **FIXED.**
3. **GNames recipe** — the retired `Xe(K, [static_storage])` scheme was
   replaced with a dynamic runtime helper: the accessor at
   `0x7FF704B19EDD` calls helper `0x7FF70771B9A0`, dereferences its
   return, and applies `xe(0x483ECCAD, *rax)`. The `HelperV4` catalog
   decoder finds one recipe `(storage=0x1357_80A0, xe=0x483ECC80)`, but
   `xe(0x483ECC80, [0x7FF717D880A0])` = `0x6BB99523_9042DAB1` — a
   non-canonical pointer. Live probing confirmed no static storage in
   the module holds an Xe-encrypted GNames pool root; the pool root is
   ALWAYS computed dynamically through the helper. **NOT FIXABLE via
   static recipe.**

Semantic mode (`run --semantic-discovery`) DOES walk GNames successfully
and reports `element_count=1193433 chunk_count=72` — because its
multi-decoder probe path (V1-V4) finds a viable recipe through runtime
canonical-address filtering that the pinned single-recipe path lacks.
Semantic then fails at the UObject tuple probe with `6 32-bit and 2
64-bit instruction programs were considered` — the third pointer program
(Outer BitMix64) doesn't emerge from the added
`simple_split_terminal_mov_pointer_programs` extractor at runtime.

### What "getting run to complete" requires (out of single-session scope)

- **Path A — extend pinned GNames locator to accept multi-decoder
  results.** Modify `GNamesAccessorLocator::resolve` to enumerate ALL
  V1/V2/V3/V4 decoder recipes and pick the first that produces a
  canonical root pointer at runtime (mirror what semantic mode already
  does in `semantic_gnames_root_candidates_from_catalog`).

- **Path B — inject a runtime-helper invocation.** Extend the
  shellcode-copy XeDecrypt primitive to invoke the game's GNames
  accessor helper (0x7FF70771B9A0) from within our own process. Blocked
  by the helper's deep thread-local dependencies (`gs:[0x58]` plus 10
  chained sub-calls).

- **Path C — hardcode a live-probed pool root address as an override.**
  Add a runtime debug-scan that probes memory for a pool-root-shaped
  pointer (validates via chunks decode) and feeds it into
  `DiscoveredGNames`. Substantially decoupled from the static recipe
  design.

- **Path D — fix the semantic UObject tuple probe.** Debug why
  `simple_split_terminal_mov_pointer_programs` doesn't produce the Outer
  BitMix64 program despite matching one AoB site. Once semantic closes
  the tuple, semantic mode produces full output for 2609.1.1.65.

Path D is smallest scope; the extractor's runtime-vs-linear-disasm
mismatch is the likely cause (Outer sequence starts at 0x7FF704B048A4,
i.e. `AoB_site + 13`, and the linear decode from section start may not
land on the correct instruction boundary there).

The `.agents/refresh-tslgame-version` skill produced a nearly-complete
pinned SDK for build 2609.1.1.65 (timestamp 0x6A9FA89E, SizeOfImage
0x1B039000). Identity, XeDecrypt multi-alias, GNames V4 accessor, GObjects
primary array, and all UObject BitMix decoders (InternalIndex, Class, Outer,
Name.Number, Name.Index) are recovered and committed under
`src/pinned_sdk.rs::reviewed_layout()`.

Pinned pipeline fails closed at UProperty::SetupOffset because the
UProperty layout compacted alongside UObject:

- Direct AoB probes for the classic tail
  `mov eax, [reg+0x8C]; imul eax, [reg+0x3C]` (element_size_offset,
  array_dim_offset from 2608.1.2.9) return zero matches across rax/rbx/
  rsi/rdi/rsp base registers in the 2609.1.1.65 binary.
- The resilient `tslgame-reflection-ustruct-linker-v9` AoB catalog entry
  misses.
- Three 50-way switch dispatch sites survive in the module
  (0x7FF705E23D02, 0x7FF706179BE4, 0x7FF706F97A43); Ghidra decompilation
  confirms none is UProperty::SetupOffset (they are a string-lexer, a
  buffer-swap helper, and an unrelated switch).
- `property_offset_shape.storage_offsets [0x62, 0x38, 0x88, 0x70]` and the
  reviewed_layout UProperty offsets (0x3C, 0x8C, 0x48, 0x88, 0x91-0x93,
  0x90, 0x98) are also stale for the same reason.

### Recovery plan

**Session finding (2026-09-10)**: SetupOffset was refactored end-to-end,
not just relocated. Exhaustive Cheat Engine + Lua signature search rules
out the classic shape:

- All four base-register variants of the tail
  `mov eax, [reg+element_size]; imul eax, [reg+array_dim]; add eax, r32`
  produce 51 candidates across the binary, but none is inside a function
  with `cmp eXX, 0x31; ja` (or 0x32/0x21/0x3F) dispatch — i.e. no 50-way
  (or 51/34/64-way) switch encloses any of them.
- The three surviving 50-way switch sites in the binary
  (`0x7FF705E23D02` string lexer, `0x7FF706179BE4` buffer-swap helper,
  `0x7FF706F97A43` unrelated switch — confirmed via Ghidra decompilation)
  do not contain the mov+imul+add tail within ±4000 bytes.

So the AddressSelectedCodeV1 offset-encoding scheme itself has been
replaced. This most likely mirrors the UObject BitMix compaction — the
UProperty offset field is probably now BitMix-encoded like Class/Outer/
Name in the new UObject layout.

**Session-live evidence (2026-09-10, `docs/research/tslgame-2609-1-1-65-uproperty-live-evidence-20260910.md`):**

Ran fresh shellcode-copy Xe + GObjects walk. Confirmed the array holds
plain pointers (`raw(0x18, 0)` was right), that all UObject BitMix
decoders in `reviewed_layout()` work as-is, and that UStruct/UClass
layout was rearranged (not encrypted):

| Field | 2608 offset | 2609 offset |
|-------|------------:|------------:|
| ustruct_properties_size  | 0xD8 | **0x38** |
| ustruct_children         | 0xE0 | **0xC8** (count32 at +0xD0) |
| ustruct_child_properties | 0xE0 | **0xE8** (count32 at +0xF0) |

Sampled FField candidates show small integer values at +0x40, +0x44,
+0x48 (values like `(3,4,7)`, `(6,24,63)`, `(7,24,127)`) but broader
sampling revealed these are **FBoolProperty bit-field metadata**
(BitPosition, ByteMask, FieldMask — masks are `(1<<n)-1` = 1/3/7/63/127),
NOT plain u32 property offsets. The actual `Offset_Internal` for
data-field UProperties lives elsewhere on FField (candidate: +0x50, +0x58
which were 0 in bit-field samples), or in a parallel `TArray<int32>` on
the UClass. Broader FField layout is in
`docs/research/tslgame-2609-1-1-65-uproperty-live-evidence-20260910.md`.
Ghidra dataflow from `ContainerPtrToValuePtr` will confirm the field.

**Recovery plan** (single-session scope):

1. Reverse-engineer the ChildProperties buffer entry layout. It's not a
   plain 32-byte pointer stride — probably a linked-list-with-metadata or
   hash-table. Use UStruct's own ChildProperties as a known-answer probe
   (its members are Super / PropertiesSize / Children / ChildProperties /
   MinAlignment with predictable offsets).

2. Verify the `+0x40/+0x44/+0x48` triple hypothesis by walking a rich
   class's properties in declaration order and checking that offsets are
   strictly increasing and match expected sizes.

3. Add `PropertyOffsetEncoding::PlainRawV1` variant to
   `src/reflection_layout.rs`. Trivial decoder: read u32 at
   `uproperty + offset_offset` — no selector, no VM, no cipher.

4. Update `pinned_sdk.rs::bind` to switch on encoding and skip
   `setup_offset_programs_from_site` for `PlainRawV1`.

5. Rewire `reviewed_layout()`:
   - `ustruct_properties_size: 0x38`
   - `ustruct_children: 0xC8` + separate `_count32_offset: 0xD0`
   - `ustruct_child_properties: 0xE8` + separate `_count32_offset: 0xF0`
   - `uproperty_offset: 0x40` (or whichever field 2 confirms)
   - `uproperty_array_dim: 0x44`
   - `uproperty_element_size: 0x48`

6. `reflection_setup_site_rva` gate is not needed under `PlainRawV1`;
   drop the field or repurpose as an AoB verifying a live property has
   plausible offset/dim/size values.

Once the recovery closes, the pinned pipeline runs end-to-end and produces
`output/2609.1.1.95/`. All prior locators (XeDecrypt, GNames, GObjects,
identity gate) are already green.

Reference: `docs/research/tslgame-build-refresh-2609-1-1-65-20260910.md`,
`memory/shellcode-copy-xe-lua.md`.

## Deferred: native offset live probes (blocked on live Cheat Engine probing)

The item below needs a **live TslGame + Cheat Engine** code-anchor probe
that we currently can't complete. It is a code-anchored + reflection-validated
Runtime Semantic Discovery detector — never hardcoded (per `docs/CONTEXT.md`
fail-closed policy). A detailed ticket already exists under
`.scratch/native-offset-detectors/issues/`.

### 1. ComponentVelocity → LAST_UPDATE_VELOCITY  (tickets 05 → 06)
- **Owner:** a `USceneComponent`-derived class. Resolve `0x374` (consumer's
  current value) vs the older `0x3E0` against the live 2608.1.2.7 image.
- **Probe (05):** temporal — read the candidate field across two epochs and/or
  moving vs stationary components; it must track a position-derived velocity
  within tolerance. Confirm vector width + units. Reuse the existing
  component-velocity constants/tolerances in `src/runtime_offsets.rs`. Record a
  nearby reflected `USceneComponent` member as the detector anchor.
- **Detector (06):** implement the temporal `RuntimeOffsetId::ComponentVelocity`
  detector, accept only when the field tracks velocity for exactly one candidate
  offset, then the same publish wiring as above so `LAST_UPDATE_VELOCITY` emits.

**Reference:** `docs/research/tslgame-2608-1-2-7-native-scope-side-and-explode-state-20260826.md`
and `.scratch/native-offset-detectors/issues/0{5,6}-*.md`.

## Done (2026-08-28)
- **ACTIVE_SCOPE_SIDE — DROPPED.** In-game observation on 2608.1.2.7 shows
  only `EScopeType::Main` is reachable this patch (canted-sight side-scope
  toggling is not exercisable in the current build), so the byte carries no
  discriminating value for downstream consumers and no detector is needed.
  Static AoB anchoring hunt is documented at
  `docs/research/tslgame-2608-1-2-7-active-scope-side-signature-recipe-20260828.md`
  for future patches where side scopes return; tickets 03/04 will be revisited
  then.

## Done (2026-08-27)
- **ITEM_DEFINITION = 0xB0** — code-anchored `ItemDefinition` detector
  (`discover_item_definition` mirrors `discover_projectile_explode_state`)
  published end-to-end into `output/2608.1.2.7/selected-offsets.rs:714` as
  `NativeOffset(0xB0)`. Recipe (ticket 07):
  `docs/research/tslgame-2608-1-2-7-item-definition-signature-recipe-20260827.md`;
  detector (ticket 08): enums + parse arms + path/edge validation +
  publication wiring + external coverage bump 84 → 85 + four fixture tests;
  `cargo fmt`/`clippy`/`test --bins` green.
  Reference: `.scratch/native-offset-detectors/issues/0{7,8}-*.md`.

## Done (2026-08-26)
- **EXPLODE_STATE = 0x638** — code-anchored `ProjectileExplodeState` detector
  published end-to-end into `output/2608.1.2.7/selected-offsets.rs` (commit
  `d5006ca`; detector `69dbf99`). This is the reference pattern for 04/06.
- **ComponentLocation (0x250)** — already covered by
  `ACTOR_ROOT_COMPONENT_POSITION`; no new detector (ticket 02).
