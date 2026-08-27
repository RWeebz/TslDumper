# TslGame 2608.1.2.7 native offset: ITEM_DEFINITION signature recipe

**Status:** Signature recipe established. `ITEM_DEFINITION` on `TslGame.Item` is
a native (unreflected) pointer at `+0xB0` on 2608.1.2.7 — the SDK dump shows a
pure `char pad_B0[0x48]` padding block at that displacement, so a
reflection-anchored selector is impossible under `docs/CONTEXT.md:899-905`. The
delivered AoB below is a code-anchored locator suitable for a
`pattern_catalog.yaml` entry; ticket 08 is the implement/emit step. No number
in this note is production authority.

## Scope

| Field | Value |
| --- | --- |
| Current build | `2608.1.2.7`, PE timestamp `0x6A8C1594` (`docs/research/tslgame-build-refresh-2608-1-2-7-20260826.md:10`) |
| Offset under study | `ITEM_DEFINITION` (proposed `RuntimeOffsetId::ItemDefinition`) |
| Owner class | `TslGame.Item` (`UItem`) |
| Pointer width | `0x8` (native `void*`) |
| External consumer | `external-loot-esp/src/game/address.rs:109` (`ITEM_DEFINITION = 0xB0`, annotated `hidden; not in 2608.1.2.7 selected-offsets — verify via probe`) |
| Method | Live static analysis (Ghidra MCP + driver-only `scripts/sig_gen.py`) against the live TslGame.exe. AoB uniqueness verified across the full 245 MB `.text`. |
| Live tooling | Ghidra MCP `search_byte_patterns` + `disassemble_bytes`, `Dumper/scripts/sig_gen.py --verify-full` against pid 21808 module base `0x00007FF7679C0000`. |

## Summary

| Offset | Owner class | Width | 2608.1.2.7 | Confidence |
| --- | --- | --- | --- | --- |
| `ITEM_DEFINITION` | `TslGame.Item` | 8 bytes (pointer) | **`0x0B0`** | Confirmed live via 8 UItem getter clusters that all load `[rcx + 0xB0]` under the same null-guard shape; identical to `external-loot-esp`'s live definition-hunt observation |

Target-class shape: the definition pointed to by `[UItem + 0xB0]` is a
`UDataAsset` derivative whose `ItemID` `FName` lives at `+0x240` (external
consumer's `ITEM_DEFINITION_ID` at `src/game/address.rs:110`; that member is
read as a 12-byte `FNAME_SIZE` blob in
`src/game/loot_acquisition.rs:1877`).

---

## ITEM_DEFINITION

### Owner class: `TslGame.Item` (established)

`UItem` reflection at `output/2608.1.2.7/DUMP_CANONICAL/TslGame_classes.h:12714`
records a reflected property span of `0x0120` with inherited span `0x0030`, and
the SDK dump shows a hole at the definition displacement:

```
struct UItem : UObject {
    ...
    UCastableItemImplement* CastableImplement; // 0x00A8(0x0008)
    char pad_B0[0x48];                         // 0x00B0(0x0048)  <-- ItemDefinition lives here
    UAkAudioEvent* _4d55f17a28;                // 0x00F8(0x0008)
    ...
};
```

The `char pad_B0[0x48]` block is 72 bytes long — enough to hold the definition
pointer plus a small tail of native cache/scratch. The pointer itself lives at
the base of the block. No UProperty exists in the reflection dump to name it, so
a code-anchored recipe is the only admissible source under
`docs/CONTEXT.md:899-905`.

### Live evidence: eight sibling UItem getters all load `[rcx + 0xB0]` under the same null-guard shape

The instruction cluster that pins the offset is the "definition-override" getter
shape UE emits when a member has both an `Item`-level default and a
`Definition`-level override: load the definition, null-check it, gate on a byte
flag at `[def + 0x1F]`, then either return a `movss` from `[def + tail_a]` (the
override) or fall through to a `movss` from `[rcx + tail_b]` (the item's own
default). Verified with Ghidra `disassemble_bytes` at RVA `0x0113BBE0`:

```
0113BBE0  48 8B 81 B0 00 00 00     mov rax, [rcx + 0xB0]      ; load ItemDefinition ptr
0113BBE7  48 85 C0                 test rax, rax              ; null-check
0113BBEA  74 0C                    jz  0x0113BBF8             ; fallback path
0113BBEC  80 78 1F 01              cmp byte [rax + 0x1F], 1   ; definition flag check
0113BBF0  75 06                    jnz 0x0113BBF8             ; flag not set → fallback
0113BBF2  F3 0F 10 40 2C           movss xmm0, [rax + 0x2C]   ; return from Definition
0113BBF7  C3                       ret
0113BBF8  F3 0F 10 81 8C 00 00 00  movss xmm0, [rcx + 0x8C]   ; fallback: return from Item itself
0113BC00  C3                       ret
```

Eight sibling members use the same 18-byte prelude and only vary in the
movss shape of their tails. They cluster in a small ~2 KB code window and
share identical bytes 0–17. The eight arrange as four getter/setter pairs,
one pair per overridable float field:

| RVA | Kind | Definition tail | Item tail |
| --- | --- | --- | --- |
| `0x0113BBE0` | getter (`movss xmm0, [ptr + tail]`) | `[rax + 0x2C]` | `[rcx + 0x8C]` |
| `0x0113BC10` | setter (`movss [ptr + tail], xmm1`) | `[rax + 0x2C]` | `[rcx + 0x8C]` |
| `0x0113BD10` | getter | `[rax + 0x30]` | `[rcx + 0x78]` |
| `0x0113BD40` | setter | `[rax + 0x30]` | `[rcx + 0x78]` |
| `0x0113BD90` | getter | `[rax + 0x34]` | `[rcx + 0x7C]` |
| `0x0113BDC0` | setter | `[rax + 0x34]` | `[rcx + 0x7C]` |
| `0x0113C3B0` | getter | `[rax + 0x38]` | `[rcx + 0x70]` |
| `0x0113C3E0` | setter | `[rax + 0x38]` | `[rcx + 0x70]` |

Every one of the eight sites carries the exact same 4-byte
`B0 00 00 00` at bytes 3–6 of the prelude, so the definition offset is single-
valued across the cluster (`docs/CONTEXT.md:899-905` "exactly one candidate"
predicate).

### Chosen instruction cluster + AoB

Prelude (18 bytes), with the 4-byte definition displacement wildcarded so the
`item_definition_v1` decoder derives it:

```
48 8B 81 ?? ?? ?? ?? 48 85 C0 74 0C 80 78 1F 01 75 06
```

Decoded byte-by-byte:

| Offset | Bytes | Instruction | Role |
| --- | --- | --- | --- |
| `0x00`–`0x02` | `48 8B 81` | `mov rax, qword ptr [rcx + disp32]` opcode + ModR/M | Anchor |
| `0x03`–`0x06` | `?? ?? ?? ??` | 4-byte little-endian disp32 | **Extracted offset** (`0xB0` on 2608.1.2.7) |
| `0x07`–`0x09` | `48 85 C0` | `test rax, rax` | Null-guard proof that `[rcx+disp]` is a pointer field |
| `0x0A`–`0x0B` | `74 0C` | `jz +0x0C` | Short forward branch to the fallback path |
| `0x0C`–`0x0F` | `80 78 1F 01` | `cmp byte [rax + 0x1F], 0x01` | Definition-side flag read; proves the loaded pointer is a struct base, not a scalar |
| `0x10`–`0x11` | `75 06` | `jnz +0x06` | Falls through only when definition present *and* flag set |

### Uniqueness verification

Verified against the LIVE binary via `python scripts/sig_gen.py --rva 0x113BBE0
--sig-lengths 18 20 24 --verify-full`:

- `len=18` (prelude only): 8 matches across the full 245 MB `.text`. All eight
  are the sibling UItem getters listed above.
- `len=20` (prelude + `F3 0F`): still 8 matches (all eight share the movss
  opcode prefix).
- `len=24` (prelude + `F3 0F 10 40 2C C3`): **1 unique match** globally
  (`0x0113BBE0` only), because the tail displacement `0x2C` picks out getter #1.

Confirmed the 18-byte prelude *with the disp32 wildcarded* matches the same 8
sites — no false positives elsewhere in the module. The surrounding
`48 85 C0 74 0C 80 78 1F 01 75 06` structure (11 discriminating bytes) is
exclusive to this UItem getter family.

### Extraction formula

```
disp32 = *(u32*)(match_bytes + 3)      # little-endian
member_offset = disp32                 # 0xB0 on 2608.1.2.7
```

The `item_definition_v1` decoder should:

1. Iterate every match of the pattern in `.text`.
2. Extract `disp32` at bytes 3..7 from each match.
3. Insert into a `BTreeSet<u32>`; require the set have exactly one element.
4. Reject when the set is empty (no matches) or has more than one distinct
   displacement (ambiguous — bail out closed).
5. Return `MemberOffset(disp32)`.

### Pattern-catalog snippet (for ticket 08)

```yaml
  - id: tslgame-item-definition-pointer-v1
    target: item_definition
    aob: "48 8B 81 ?? ?? ?? ?? 48 85 C0 74 0C 80 78 1F 01 75 06"
    decoder: item_definition_v1
    max_matches: 8
```

`max_matches: 8` matches the sibling getter cluster count; a future build that
inlines/removes one of the eight still emits as long as ≥1 match survives and
they agree on the definition displacement. Ticket 08 will land the enum
variants (`PatternTargetKind::ItemDefinition`,
`PatternDecoderKind::ItemDefinitionV1`), the parse arms, and the
`discover_item_definition(module, snapshot)` detector modelled on
`discover_projectile_explode_state`
(`src/runtime_offsets.rs:2992`).

### Anchor evidence for the detector

- `SemanticAnchor::ExactClassName { full_name: "/Script/TslGame.Item".into() }`.
- `SemanticAnchor::RuntimeValueInvariant`: "four sibling UItem
  overridable-float getter/setter pairs at RVAs `0x0113BBE0`, `0x0113BC10`,
  `0x0113BD10`, `0x0113BD40`, `0x0113BD90`, `0x0113BDC0`, `0x0113C3B0`,
  `0x0113C3E0` all load `[rcx + 0xB0]` under the identical
  `test/jz/cmp byte [rax+0x1F],1/jnz` null-guard shape and branch into a
  `movss` return or store, proving the base register is an exact `UItem` and
  the +0xB0 field is a pointer".
- `ValidationEvidence::CandidateExecutableStructure`: "exactly one distinct
  disp32 (`0x000000B0`) survives across the eight matches".

### Cross-check

`external-loot-esp`'s `src/bin/item_probe` definition-hunt independently pinned
`ITEM_DEFINITION = 0xB0` on 2608.1.2.7 by scanning every UItem's field window
for a pointer whose target's `+0x240` `FName` resolves to `Item_*_C` in GNames
(see `[[item-probe-2608-1-2-7-findings]]`). The static AoB above and the live
window-scan agree byte-for-byte on the offset value.

---

## References

- SDK layout: `output/2608.1.2.7/DUMP_CANONICAL/TslGame_classes.h:12714`
  (`UItem`).
- SDK layout: `output/2608.1.2.7/DUMP_CANONICAL/TslGame_classes.h:428`
  (`ADeployedItem.ItemID`, cross-checks `FName` shape at the definition side).
- External consumer: `../../../external-loot-esp/src/game/address.rs:109`
  (`ITEM_DEFINITION`), `:110` (`ITEM_DEFINITION_ID`).
- External consumer reader: `../../../external-loot-esp/src/game/loot_acquisition.rs:1818`
  (`address::ITEM_DEFINITION` read) and `:1877` (`ITEM_DEFINITION_ID` follow).
- Reference detector: `src/runtime_offsets.rs:2992`
  (`discover_projectile_explode_state`).
- Pattern catalog reference entries: `pattern-catalog.yaml`
  `tslgame-projectile-explode-state-and-fuse-timer-v1` (L127-131) and
  `tslgame-scene-component-last-update-velocity-v1` (L132-136).
- Ticket: `.scratch/native-offset-detectors/issues/07-probe-item-definition-offset-and-anchor.md`
  (this deliverable) and `08-implement-item-definition-detector.md` (next step).
- Fail-closed policy: `docs/CONTEXT.md:899-905` and `:70-78`.
