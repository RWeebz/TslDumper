# TslGame 2608.1.2.7 native offset: ACTIVE_SCOPE_SIDE signature hunt

**Status:** Static AoB anchoring INSUFFICIENT ON ITS OWN. The two candidate
map struct LEAs at `[gun+0xE50]` (`_48d730d9a3`) and `[gun+0xEC0]`
(`_3d393f8215`) match 83 and 88 times respectively across the live
245 MB `.text`, and only 4 close pairs exist — every one of the four is a
constructor / destructor / OnRep cleanup block that does NOT read the
scope-side byte. The compound patterns tested (byte-load + LEA within
0–8 bytes; byte-store + LEA within 0–8 bytes; setter shape with three
consecutive parameter stores) all returned zero hits under the assumption
that a hot-path getter or setter for the byte would live in the same
basic block as one of the map LEAs. It does not. This note records the
anchor evidence collected and defers the offset determination to a live
temporal probe on a running `TslWeapon_Gun` instance, per ticket 03's
first checklist item ("toggling a canted sight in-game should flip the
byte 0↔1"). No number in this note is production authority; no source or
config value is written.

## Scope

| Field | Value |
| --- | --- |
| Current build | `2608.1.2.7`, PE timestamp `0x6A8C1594` (`docs/research/tslgame-build-refresh-2608-1-2-7-20260826.md:10`) |
| Offset under study | `ACTIVE_SCOPE_SIDE` (proposed `RuntimeOffsetId::ActiveScopeSide`) |
| Owner class | `TslGame.TslWeapon_Gun` (`ATslWeapon_Gun`) |
| Field width | 1 byte (`EScopeType { Main=0, Right=1, Total=2, None=3 }`) |
| External consumer | `../../../external-loot-esp/src/game/address.rs` records `0xF98` — inadmissible on 2608.1.2.7 (falls on a reflected member; the gun class was reshuffled). |
| Method | Live static AoB scan via Cheat Engine MCP; compound-pattern search against the two `TMap<EScopeType, T>` struct LEAs plus the `ScopingAttachPoint` reflection anchor. All compound patterns tested returned zero hits — no single basic block loads the byte AND either map. |
| Live tooling | Cheat Engine MCP `aob_scan_module` + `disassemble` against pid 21808 module base `0x00007FF7679C0000`. |

## Summary

| Offset | Owner class | Width | 2608.1.2.7 | Confidence |
| --- | --- | --- | --- | --- |
| `ACTIVE_SCOPE_SIDE` | `TslGame.TslWeapon_Gun` | 1 byte | **UNRESOLVED** | Static AoB search failed to converge; live temporal probe required |

The recipe workflow that landed `ITEM_DEFINITION`
(`docs/research/tslgame-2608-1-2-7-item-definition-signature-recipe-20260827.md`)
was built on a code-anchor pattern where the pointer-load, null-guard, and
flag-check all shared a single 18-byte prelude repeated at eight sibling
sites. `ACTIVE_SCOPE_SIDE` does NOT share that shape on 2608.1.2.7: the
two map struct LEAs are consumed in disjoint functions, and no adjacent
byte-selector pattern anchored on either map load survived scanning.

---

## ACTIVE_SCOPE_SIDE

### Owner class shape (established from the SDK dump)

`ATslWeapon_Gun` reflection at
`output/2608.1.2.7/DUMP_CANONICAL/TslGame_classes.h:10415` records a
reflected property span of `0x1100` with inherited span `0x0AF0`. The
class layout in the pad region between `ScopingAttachPoint` (0xB00) and
the first `EScopeType`-keyed map (0xE50) is:

```
struct ATslWeapon_Gun : ATslWeapon {
    char pad_AF0[0x10];                                              // 0x0AF0
    FName ScopingAttachPoint;                                        // 0x0B00 (reflected)
    U_325bc1b1c0* _bcd7d4e5aa;                                       // 0x0B08
    char pad_B10[0x18];                                              // 0x0B10
    U_07a5f4cd52* WeaponGunData;                                     // 0x0B28
    char pad_B30[0xC];                                               // 0x0B30
    bool _6717b945c4 : 1;                                            // 0x0B3C mask 0x01
    char pad_B3D[0xB];                                               // 0x0B3D  ← candidate
    int32_t _5a21ebe95b;                                             // 0x0B48
    char pad_B4C[0x1C];                                              // 0x0B4C  ← candidate
    int32_t GripTypeIndexOverride;                                   // 0x0B68
    // …
    char pad_C30[0x1E0];                                             // 0x0C30..0x0E10  ← large candidate block
    FName _dcdae760dd;                                               // 0x0E10 (reflected)
    char pad_E18[0x8];                                               // 0x0E18
    F_e1bea33373 _e1bea33373;                                        // 0x0E20
    char pad_E48[0x8];                                               // 0x0E48
    TMap<EScopeType, F_425e117ccc> _48d730d9a3;                      // 0x0E50 (reflected)
    char pad_EA0[0x10];                                              // 0x0EA0
    UStaticMeshComponent* _f45aeeb927;                               // 0x0EB0 (reflected)
    char pad_EB8[0x8];                                               // 0x0EB8
    TMap<EScopeType, F_cc0ac4931f> _3d393f8215;                      // 0x0EC0 (reflected)
    // …
};
```

The scope-side byte lives in one of the pad blocks between `0x0B00` and
`0x0E50`. The `pad_C30[0x1E0]` block (0xC30..0xE10, 480 bytes) is the
largest and most likely candidate, but ambiguous without a runtime probe.

Reflected UFunction `_4ddebc346b(EScopeType Param0, int32_t Param1, int32_t Param2)`
(dumped at line 10488) is the only reflected function on the class that
takes `EScopeType` as a script parameter. Its compiled body would receive
`dl = Param0`, `r8d = Param1`, `r9d = Param2` under MSVC x64 ABI; the
byte-store `mov [rcx + disp32], dl` in that body would identify the
displacement. No such pattern was found matching the class's disp32 range
(see "Compound patterns tested" below).

### Anchor evidence — the two `EScopeType`-keyed maps

- **`_48d730d9a3 @ 0xE50`** (`TMap<EScopeType, F_425e117ccc>`).
  `48 8D ?? 50 0E 00 00` (raw `lea r64, [reg + 0xE50]`) matched **83
  sites** across `.text`. Most were unrelated LEAs to other structs with
  a 0xE50 padding field.
- **`_3d393f8215 @ 0xEC0`** (`TMap<EScopeType, F_cc0ac4931f>`).
  `48 8D ?? C0 0E 00 00` matched **88 sites**. Again mostly unrelated.

### Cross-cutting: proximity analysis of the two map LEAs

Cross-matching every 0xE50 hit against every 0xEC0 hit for distance
`|Δ| < 0x400` yielded exactly **4 pairs**:

| E50 site | EC0 site | Δ | Nature |
| --- | --- | --- | --- |
| `0x7FF76828727C` | `0x7FF76828725A` | `0x22` | Destructor chain: `EmptyMap(&this->0xEC0); TSet_op(&this->0xE50); ...` — walks through 0xE50, 0xEC0, 0xC80, 0xC10, 0xBE0, 0xB10 without reading any byte selector |
| `0x7FF774A27969` | `0x7FF774A27941` | `0x28` | Same shape as above (tail-jump cleanup dispatcher) |
| `0x7FF774A0014F` | `0x7FF774A0011F` | `0x30` | Long cleanup chain walking `[rbx + 0xEC0], [rbx + 0xEB0], [rbx + 0xE70], [rbx + 0xE60], [rbx + 0xE50], [rbx + 0xE40], ...` — no scope-side byte |
| `0x7FF7680302DA` | `0x7FF768030329` | `0x4F` | Constructor: zeros both maps' `TSparseArray` slots and adjacent fields at 0xE50, 0xEA0, 0xEB0, 0xEC0 |

None of the four sites reads the byte selector. The scope-side byte is
consumed in code paths that do NOT co-locate with the map struct LEAs.

### Compound patterns tested (all returned zero hits)

Ordered adjacency between the byte load/store and the map LEA:

| Pattern | Purpose | Hits |
| --- | --- | --- |
| `0F B6 ?? ?? ?? 00 00 48 8D ?? 50 0E 00 00` | `movzx e??, byte [reg+disp32]; lea r??, [reg+0xE50]` (getter shape) | 0 |
| `0F B6 ?? ?? ?? 00 00 48 8D ?? C0 0E 00 00` | Same, for 0xEC0 | 0 |
| `48 8D ?? 50 0E 00 00 0F B6 ?? ?? ?? 00 00` | Reversed: LEA then byte-load | 0 |
| `48 8D ?? C0 0E 00 00 0F B6 ?? ?? ?? 00 00` | Same, 0xEC0 first | 0 |
| `0F B6 91 ?? ?? 00 00 48 8D 89 50 0E 00 00` | Exact `edx`/`rcx` register variant of the getter shape | 0 |
| `48 8D ?? 50 0E 00 00 48 8D ?? C0 0E 00 00` | Two back-to-back map LEAs (branchless side-selector shape) | 0 |
| `88 91 ?? ?? 00 00 48 8D ?? 50 0E 00 00` | `mov [rcx+disp32], dl; lea r??, [rcx+0xE50]` (setter + map maintenance) | 0 |
| `88 91 ?? ?? 00 00 48 8D ?? C0 0E 00 00` | Same, for 0xEC0 | 0 |
| `88 44 24 ?? 48 8D 54 24 ?? 48 8D ?? 50 0E 00 00` | Byte-store-to-stack + `lea rdx, [rsp+X]; lea rcx, [gun+0xE50]` (reference-key pattern) | 0 |
| `44 89 89 ?? ?? 00 00 44 89 81 ?? ?? 00 00 88 51 ??` | Setter shape: r9d + r8d + dl stores (out of order) | 0 |
| `88 91 ?? ?? 00 00 44 89 81 ?? ?? 00 00 44 89 89 ?? ?? 00 00` | Direct 3-arg setter shape (byte + int32 + int32) | 0 |

The one nearby positive result was
`88 91 ?? ?? 00 00 44 89 81 ?? ?? 00 00` (byte + int32) matching
**1 site** at `0x7FF76876A894`, but the byte-store there targets
`[rcx + 0x1A8]` — outside the `TslWeapon_Gun` reflected span, so this
setter belongs to a different class. Confirmed by disassembling the
enclosing function: it writes 3 params to `[rcx + 0x1A8]` (byte),
`[rcx + 0x1AC]` (r8d), `[rcx + 0x1B0]` (r9d), plus two spill-slot params
at 0x1B4/0x1B8 — the wrong class for this offset.

### Neighbouring reflected-anchor scans

- `48 8B ?? 00 0B 00 00` (`mov r64, [reg + 0xB00]`, i.e. reads of
  `ScopingAttachPoint`): **33 hits**. Cross-referenced against the
  0xE50/0xEC0 hits for proximity `< 0x400` bytes — **zero close pairs**.
  ScopingAttachPoint reads and the map LEAs live in disjoint functions.
- `48 8B ?? 10 0E 00 00` (`mov r64, [reg + 0xE10]`, reads of the FName
  `_dcdae760dd` immediately before the first map): **9 hits**. One is a
  destructor chain on a `TslWeapon_Gun`-like class that walks through
  `[rdi + 0xE10]`, `[rdi + 0xE00]`, `[rdi + 0xC50]`, `[rdi + 0xBB8]`,
  `[rdi + 0xB90]`, `[rdi + 0xB50]`, `[rdi + 0xB48]`, `[rdi + 0xB10]` and
  writes vtable pointers at `[rdi + 0xB10]` and `[rdi + 0xB48]`. Useful
  as a TslWeapon_Gun-adjacency landmark, but does not touch a byte
  selector.

### Why the static hunt did not converge

The recipe workflow that landed `ITEM_DEFINITION` relied on the C++
compiler having emitted the same 18-byte prelude at every one of eight
sibling accessor sites — a load, a null-check, a flag-compare, all under
identical byte layout. On `ATslWeapon_Gun` the code that reads the
scope-side byte and the code that manipulates the two `EScopeType`-keyed
maps are compiled into *separate* functions:

- The maps at 0xE50 / 0xEC0 are TSparseArray-backed containers whose
  handlers (`TMap::Empty`, `TMap::Add`, `TSet::Reset`) live in a shared
  MSVC-emitted template forest. They are called with a `TMap*`
  `this` — the `[gun + 0xE50]` LEA is the last thing before the call,
  and no byte selector appears in the immediate window.
- The scope-side byte's read/write is inlined into the callers, which
  are aiming/replication/animation-selection functions that receive the
  gun via `rcx` and consume the byte far away from any map LEA.

Under those conditions no compact AoB can distinguish the true
`ACTIVE_SCOPE_SIDE` displacement from the other pad-region bytes. This
matches the ticket's premise that a static, code-anchored recipe cannot
substitute for a live temporal probe.

### Recommended next step (ticket 03 checklist item 1)

Attach to a running `TslWeapon_Gun` instance and enumerate the gun class
instances via the reflected GObjects (either by iterating GObjects
directly or by walking down GWorld → local player → controlled pawn →
`CurrentWeapon`). Once a gun pointer is in hand:

1. Snapshot bytes `[gun + 0xB00]` through `[gun + 0xE50]` (0x350 bytes)
   into a scratch buffer.
2. Cycle the canted sight in-game (switch between main and side scope
   via the R key, the default binding). Snapshot again.
3. Diff the two snapshots at each byte offset. Any offset whose value
   toggles between `0` (Main) and `1` (Right) and never leaves the
   `{0, 1, 2, 3}` domain is the `ACTIVE_SCOPE_SIDE` candidate.
4. Cross-check with a second, non-canted scope-mount weapon (whose byte
   should stay at `0`) to guard against false positives.
5. Record the recovered displacement, the two-epoch samples that prove
   the toggle, and — for regression — repeat on 2608.1.1.67 to establish
   the known-good pair.

### Pattern-catalog snippet (not yet ready to land)

No entry is proposed for `pattern-catalog.yaml` yet. The candidate AoB
would be a getter shape anchored on one of the two map struct LEAs plus
the recovered byte displacement, of the form:

```yaml
  # Placeholder — awaits live temporal probe to pin the byte displacement.
  # - id: tslgame-active-scope-side-getter-v1
  #   target: active_scope_side
  #   aob: "0F B6 ?? <byte_disp32> 48 8D 8B 50 0E 00 00 E8"
  #   decoder: active_scope_side_v1
  #   max_matches: <N>
```

Once the byte displacement is known from a live probe, the AoB and its
uniqueness can be validated using the same
`scripts/sig_gen.py --verify-full` path the ITEM_DEFINITION recipe used.

### Anchor evidence for the eventual detector

- `SemanticAnchor::ExactClassName { full_name: "/Script/TslGame.TslWeapon_Gun".into() }`.
- `SemanticAnchor::RuntimeValueInvariant`: "byte at `[gun + ACTIVE_SCOPE_SIDE]`
  toggles between the domain `{Main=0, Right=1, Total=2, None=3}` and
  synchronises with in-game canted-sight switching (Main↔Right flip on
  weapon-side toggle)".
- `ValidationEvidence::CandidateExecutableStructure`: (not yet available
  — pending live probe).

---

## References

- SDK layout: `output/2608.1.2.7/DUMP_CANONICAL/TslGame_classes.h:10415`
  (`ATslWeapon_Gun` — layout, ScopingAttachPoint, both maps).
- SDK layout: `output/2608.1.2.7/DUMP_CANONICAL/TslGame_struct.h`
  (`EScopeType` enum, ~line 3258).
- External consumer: `../../../external-loot-esp/src/game/address.rs`
  (`ACTIVE_SCOPE_SIDE = 0xF98` — inadmissible on 2608.1.2.7).
- Ticket: `.scratch/native-offset-detectors/issues/03-probe-active-scope-side-offset-and-anchor.md`
  (this deliverable) and `04-implement-active-scope-side-detector.md`
  (next step, blocked on live probe).
- Reference recipe layout: `docs/research/tslgame-2608-1-2-7-item-definition-signature-recipe-20260827.md`.
- Prior context: `docs/research/tslgame-2608-1-2-7-native-scope-side-and-explode-state-20260826.md`.
- Reference detector: `src/runtime_offsets.rs` `discover_projectile_explode_state`
  and `discover_item_definition`.
- Fail-closed policy: `docs/CONTEXT.md:899-905`.
- Auto-memory: [[item-definition-signature-recipe]], [[capstone-skipdata-required]].
