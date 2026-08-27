# TslGame 2608.1.2.7 native offset: LAST_UPDATE_VELOCITY signature recipe

**Status:** Signature confirmed. `LAST_UPDATE_VELOCITY` (published name for
`RuntimeOffsetId::ComponentVelocity`) on the runtime `USceneComponent`
derivative is an unreflected `FVector` at `+0x3E0` on 2608.1.2.7 — the
existing `pattern-catalog.yaml` entry
`tslgame-scene-component-last-update-velocity-v1` still matches uniquely
against the live 245 MB `.text`. The external consumer's `0x374` is
inadmissible on this build; no catalog change is required, and no source or
config value is written.

## Scope

| Field | Value |
| --- | --- |
| Current build | `2608.1.2.7`, PE timestamp `0x6A8C1594` (`docs/research/tslgame-build-refresh-2608-1-2-7-20260826.md:10`) |
| Offset under study | `LAST_UPDATE_VELOCITY` (`RuntimeOffsetId::ComponentVelocity`) |
| Owner class | `USceneComponent` derivative (a scene-component base carrying an inline `FVector` velocity cache; not exact-class-anchored in this recipe) |
| Field width | `0xC` bytes (three `float`s: X/Y/Z) |
| Candidate offsets | `0x3E0` (existing catalog `_v1`) vs `0x374` (external-consumer speculation) |
| External consumer | `../../../external-loot-esp/src/game/address.rs` records `LAST_UPDATE_VELOCITY = 0x374`; on 2608.1.2.7 that value is inadmissible — the code-anchor scan finds zero matches for the `0x374` pattern. |
| Method | Live static AoB scan via Cheat Engine MCP against the running `TslGame.exe`. Two disp32 candidates were tested; only one survives. |
| Live tooling | Cheat Engine MCP `aob_scan_module` + `disassemble` + `read_memory` against pid 21808 module base `0x00007FF7679C0000`. |

## Summary

| Offset | Owner class | Width | 2608.1.2.7 | Confidence |
| --- | --- | --- | --- | --- |
| `LAST_UPDATE_VELOCITY` | `USceneComponent`-derived | 12 bytes (FVector) | **`0x3E0`** | Confirmed live via 1 unique match of the 20-byte float-cluster AoB; the surrounding function is a `Position += Velocity` cluster on `[rdi + 0x3E0..0x3E8]` |

The candidate `0x374` is REJECTED for 2608.1.2.7: rewriting the same AoB
with `74 03 00 00` / `78 03 00 00` disp32s in place of `E0 03 00 00` /
`E4 03 00 00` returned **zero** matches against the full `.text`.

---

## LAST_UPDATE_VELOCITY

### Owner class shape

The owner is a `USceneComponent`-derived class carrying the reflected
`ComponentVelocity` (`FVector`) plus the surrounding transform cache. The
recipe deliberately does not identify a specific derivative class name —
the AoB below matches on any base register (`rdi` in the observed
disassembly) and the surrounding cluster proves the field is an FVector
that participates in a `Position += Velocity` add. Ticket 06's detector
will pair this locator with a temporal-invariant validation on live
`USceneComponent` instances.

### Chosen instruction cluster + AoB

The identical AoB currently shipping in `pattern-catalog.yaml:132`
(`tslgame-scene-component-last-update-velocity-v1`) still matches
`.text` on 2608.1.2.7:

```
F3 0F 58 87 E0 03 00 00 F3 0F 10 8F E4 03 00 00 F3 0F 58 4B
```

Disassembled at the single global match `0x7FF767D5A76C` (RVA `0x39A76C`
against module base `0x00007FF7679C0000`):

```
7FF767D5A76C  F3 0F 58 87 E0 03 00 00  addss xmm0, [rdi + 0x3E0]     ; velocity.X
7FF767D5A774  F3 0F 10 8F E4 03 00 00  movss xmm1, [rdi + 0x3E4]     ; velocity.Y
7FF767D5A77C  F3 0F 58 4B 34            addss xmm1, [rbx + 0x34]      ; +position.Y
...
7FF767D5A78D  F3 0F 10 87 E8 03 00 00  movss xmm0, [rdi + 0x3E8]     ; velocity.Z
```

Byte-by-byte:

| Offset | Bytes | Instruction | Role |
| --- | --- | --- | --- |
| `0x00`–`0x02` | `F3 0F 58` | `addss xmm0, m32` opcode | Anchor |
| `0x03` | `87` | ModR/M `mod=10 reg=000 r/m=111` (`xmm0, [rdi+disp32]`) | Fixes destination + base register |
| `0x04`–`0x07` | `E0 03 00 00` | little-endian disp32 = `0x3E0` | **Extracted X-component displacement** |
| `0x08`–`0x0A` | `F3 0F 10` | `movss xmm1, m32` opcode | Adjacency proof |
| `0x0B` | `8F` | ModR/M for `xmm1, [rdi+disp32]` | Same base register |
| `0x0C`–`0x0F` | `E4 03 00 00` | disp32 = `0x3E4` | **Y-component displacement (X+4)** |
| `0x10`–`0x13` | `F3 0F 58 4B` | `addss xmm1, [rbx+imm8]` prefix + ModR/M | Immediately mixed with another vector — proves this is componentwise add, not scan |

The three consecutive float reads `[rdi+0x3E0]`, `[rdi+0x3E4]`,
`[rdi+0x3E8]` are the canonical UE4 `FVector` X/Y/Z accesses (12-byte
struct). The interleaved `[rbx+0x34/0x38/0x3C]` reads sum in a second
FVector (position deltas), which is the standard `Position += Velocity *
DeltaTime` shape UE emits in `USceneComponent::MoveComponentImpl` and
kin.

### Uniqueness verification

Verified against the live 245 MB `.text` via Cheat Engine MCP
`aob_scan_module`:

- `pattern-catalog.yaml:132` AoB (20 bytes, `0x3E0` variant): **1 unique
  match globally** at `0x7FF767D5A76C`.
- Same AoB rewritten with `0x374` disp32
  (`F3 0F 58 87 74 03 00 00 F3 0F 10 8F 78 03 00 00 F3 0F 58 4B`):
  **0 matches**.

The uniqueness result rejects the external consumer's `0x374` outright
on 2608.1.2.7 and reaffirms the existing catalog entry's `0x3E0`
displacement.

### Extraction formula

```
disp32 = *(u32*)(match_bytes + 4)       # little-endian, X-component
member_offset = disp32                   # 0x3E0 on 2608.1.2.7
```

The existing `last_update_velocity_v1` decoder (referenced by
`pattern-catalog.yaml`) already handles this shape.

### Pattern-catalog snippet (already present — no change needed)

```yaml
  - id: tslgame-scene-component-last-update-velocity-v1
    target: last_update_velocity
    aob: "F3 0F 58 87 E0 03 00 00 F3 0F 10 8F E4 03 00 00 F3 0F 58 4B"
    decoder: last_update_velocity_v1
    max_matches: 1
```

`max_matches: 1` is honoured on 2608.1.2.7 (exactly one global match).
The entry does not need to be superseded; ticket 06 can wire the detector
onto this existing pattern without pattern-catalog additions.

### Temporal invariant (ticket 06 model)

Because velocity is an ephemeral, per-tick value, the detector must
NOT accept the disp32 above as authoritative on its own — it is a *code
locator*, not a runtime-semantic proof. Ticket 06's detector should
sample the candidate 12-byte FVector across two capture epochs on the
same `USceneComponent` instance and require it agrees with the
position-derived velocity (`Δposition / Δt`) within tolerance, per the
existing constants in `src/runtime_offsets.rs`:

- `MIN_COMPONENT_VELOCITY_ELAPSED_NANOS`
- `MAX_COMPONENT_VELOCITY_ELAPSED_NANOS`
- `COMPONENT_VELOCITY_ABSOLUTE_TOLERANCE`
- `COMPONENT_VELOCITY_RELATIVE_TOLERANCE`
- `COMPONENT_STATIONARY_SPEED_TOLERANCE`
- `COMPONENT_MOVING_SPEED_THRESHOLD`

A nearby reflected `USceneComponent` member (e.g. `ComponentToWorld` or
`RelativeLocation`, both of which the observed instruction cluster
touches at offsets `0x360`–`0x390`) is the exact-class anchor.

### Cross-check with the enclosing function

Widening the window at the match site (RVA `0x39A76C`) shows the surrounding
transform-cache reads that pin the owner as a `USceneComponent`-derived
instance:

```
7FF767D5A738  0F 10 AF 70 03 00 00        movups xmm5, [rdi + 0x370]  ; 16-byte FVector4 slot
7FF767D5A747  0F 10 B7 60 03 00 00        movups xmm6, [rdi + 0x360]  ; 16-byte slot
7FF767D5A751  0F 10 BF 80 03 00 00        movups xmm7, [rdi + 0x380]  ; 16-byte slot
7FF767D5A758  44 0F 10 87 90 03 00 00     movups xmm8, [rdi + 0x390]  ; 16-byte slot
...
7FF767D5A76C  F3 0F 58 87 E0 03 00 00     addss xmm0, [rdi + 0x3E0]   ; velocity.X ← this
```

The `[rdi + 0x360..0x390]` cluster is a 64-byte transform pack (UE4's
`FTransform` is 48 bytes but the SIMD-aligned layout in `USceneComponent`
often pads and reorders these). Its adjacency to the velocity read at
`0x3E0` is consistent with the `USceneComponent`-derived class layout the
existing detector already documents.

---

## References

- Existing catalog entry: `pattern-catalog.yaml:132`
  `tslgame-scene-component-last-update-velocity-v1`.
- Detector constants: `src/runtime_offsets.rs` `MIN_COMPONENT_VELOCITY_ELAPSED_NANOS`,
  `COMPONENT_VELOCITY_ABSOLUTE_TOLERANCE`, etc.
- Ticket: `.scratch/native-offset-detectors/issues/05-probe-component-velocity-temporal-offset.md`
  (this deliverable) and `06-implement-component-velocity-detector.md` (next step).
- Reference recipe layout: `docs/research/tslgame-2608-1-2-7-item-definition-signature-recipe-20260827.md`.
- Fail-closed policy: `docs/CONTEXT.md:899-905`.
- Reference detector shape: `src/runtime_offsets.rs` `discover_projectile_explode_state`
  and `discover_item_definition`.
- Auto-memory: [[item-definition-signature-recipe]], [[capstone-skipdata-required]].
