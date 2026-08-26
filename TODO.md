# TODO — TslGame Dumper (build 2608.1.2.7)

_Last updated: 2026-08-26_

## Deferred: native offset live probes (blocked on live Cheat Engine probing)

Both items below need a **live TslGame + Cheat Engine** code-anchor probe that
we currently can't complete. They are code-anchored + reflection-validated
Runtime Semantic Discovery detectors — never hardcoded (per `docs/CONTEXT.md`
fail-closed policy). Detailed tickets already exist under
`.scratch/native-offset-detectors/issues/`.

### 1. ACTIVE_SCOPE_SIDE  (tickets 03 → 04)
- **Owner:** `TslGame.TslWeapon_Gun`. Type: 1-byte `EScopeType { Main=0, Right=1, Total=2, None=3 }`.
- **Why not static:** the external consumer's `0xF98` (build 2608.1.1.67) is
  inadmissible on 2608.1.2.7 — it lands on a reflected member; the gun class was
  reshuffled, not rigidly translated. No offset can be carried forward.
- **Known anchors (2608.1.2.7):** reflected `ScopingAttachPoint @ 0xB00`;
  `EScopeType`-keyed maps `_48d730d9a3 @ 0xE50` and `_3d393f8215 @ 0xEC0`. The
  active scope-side byte is the map key.
- **Probe (03):** disassemble `.text` for reads of `[gun+0xE50]` / `[gun+0xEC0]`
  (AOB `48 8D ?? 50 0E 00 00` / `48 8D ?? C0 0E 00 00`) and recover the adjacent
  `cmp/mov byte [gun+X]` selector on the same base register; confirm the value
  domain live (toggling a canted sight flips 0<->1). Record the true offset +
  the anchor instruction. Also recover the true 2608.1.1.67 offset for a
  known-good regression pair.
- **Detector (04):** add `discover_active_scope_side` mirroring
  `discover_projectile_explode_state` (reflection-anchor via `ScopingAttachPoint`,
  recover the selector byte, exactly-one else typed `Unsupported`). Then the same
  publish wiring EXPLODE_STATE now uses: `RuntimePathRole` + dedicated
  `RuntimeDiscoveryTargetId` + `RuntimeTargetRecipe` + `build_target_outcome` +
  `selected_publication` alias + coverage flip to `canonical`.

### 2. ComponentVelocity → LAST_UPDATE_VELOCITY  (tickets 05 → 06)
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
and `.scratch/native-offset-detectors/issues/0{3,4,5,6}-*.md`.

## Done (2026-08-26)
- **EXPLODE_STATE = 0x638** — code-anchored `ProjectileExplodeState` detector
  published end-to-end into `output/2608.1.2.7/selected-offsets.rs` (commit
  `d5006ca`; detector `69dbf99`). This is the reference pattern for 04/06.
- **ComponentLocation (0x250)** — already covered by
  `ACTOR_ROOT_COMPONENT_POSITION`; no new detector (ticket 02).
