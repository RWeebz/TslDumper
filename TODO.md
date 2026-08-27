# TODO — TslGame Dumper (build 2608.1.2.7)

_Last updated: 2026-08-28_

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
