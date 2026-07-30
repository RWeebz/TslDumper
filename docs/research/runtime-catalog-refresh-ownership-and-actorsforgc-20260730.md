# Runtime Catalog Refresh ownership and `ActorsForGC` diagnosis

**Date:** 2026-07-30
**Build:** `v2607.1.2.3`, PE timestamp `0x6A6366E0`,
`SizeOfImage = 0x19E44000`
**Saved failing epoch:**
`runtime-refresh-49428-1785410455954917600-1`

## Scope and authority boundary

This note diagnoses the Runtime Catalog Refresh outcomes for `ActorsForGC`,
the World ownership chain, the two Pawn paths, and `PlayerCameraManager`.
Cheat Engine was used only for read-only memory inspection. Ghidra was used
read-only against `/current-6A6366E0/TslGame_dump.exe`. Neither tool supplied a
production offset or broke candidate ties; accepted values still require the
repository's current-invocation semantic predicates.

The live module and static program have the same PE timestamp and image size.
A 32-byte `.text` window at RVA `0x2C2998` also matched byte-for-byte, closing
the static/live image handoff beyond header identity.

## Reproduced outcomes

The saved refresh epoch deterministically reported:

```text
actors_for_gc=missing
game_instance=ambiguous
local_players=ambiguous
player_controller=ambiguous
acknowledged_pawn=unsupported
controller_pawn=unsupported
player_camera_manager=unsupported
```

The three ownership records contained the same semantic addresses, field
offsets, and pointer recipes. They differed only in the proposed LocalPlayers
array geometry:

```text
Data +0x0, Count +0x8, Capacity +0xC
Data +0x0, Count +0x8, Capacity +0x14
Data +0x0, Count +0xC, Capacity +0x14
```

The three terminal pointer rows had zero examined candidates and were explicitly
blocked by the unresolved Player Controller prerequisite.

## Ownership root cause and fix

Production passed `array_layout_span = 32` to LocalPlayers discovery. The live
header is a 16-byte `TArray` with Data `+0x0`, Count `+0x8 = 1`, and Capacity
`+0xC = 4`. Unrelated GameInstance bytes after the header make the DWORD at
`+0x14` numerically plausible, so the wider grammar created two false layouts.

The regression
`ownership_chain_does_not_treat_fields_after_tarray_header_as_array_geometry`
writes exactly such a trailing DWORD. It failed with the same three-candidate
diagnostic before the fix. The production LocalPlayers probe now uses the
16-byte ABI boundary while the general array-layout enumerator remains
available to explicitly wider callers. The complete ownership test family and
the current-schema live-capture replay remain green.

Read-only live traversal independently corroborated the selected path:

```text
UWorld + 0x3E8 --Xe--> UGameInstance
UGameInstance + 0x58 --Raw TArray {0,8,C}--> LocalPlayers
LocalPlayers[0] --Xe--> ULocalPlayer
ULocalPlayer + 0x38 --Xe--> APlayerController
```

These numbers were observed only after the candidate defect was independently
reproduced and fixed; they were not used to rank discovery.

## Pawn and camera dependency result

The current PlayerController has the same stored value at the exact reflected
`PlayerController::*f354dd8dab` (`AcknowledgedPawn`) and inherited
`Controller::Pawn` fields. That value is noncanonical in Raw form and decodes
through the current Xe recipe to null. `PlayerCameraManager` contains a valid
Raw pointer.

Consequently, after ownership becomes unique:

- `PlayerCameraManager` can run and should become unique;
- both Pawn discoveries become unique from their exact reflected member
  declarations even though their current live terminals are null;
- the Local Pawn target composes both reflection-bound alternatives once its
  World-to-PlayerController ownership prerequisite is unique.

The two pawn member coordinates are intentionally reflection-authoritative.
Their Xe recipe comes from consistent `EncryptedObjectProperty` and
`TEncryptedObjectPtr<APawn>` metadata rather than attempting to infer a recipe
from an encoded null sample. Exact reflected scalar aliases remain available:

```text
ACKNOWLEDGED_PAWN      PropertyOffset 0x4C0
CONTROLLER_PAWN        PropertyOffset 0x450
PLAYER_CAMERA_MANAGER PropertyOffset 0x4E8
```

The selected catalog already emits those reflection-authoritative values. The
Runtime Catalog Refresh now uses the same exact declarations for its two pawn
member records and does not bind those records to the live PlayerController
dependency. The complete Local Pawn traversal retains that ownership dependency
because a consumer still needs a PlayerController from which to apply the
member offsets.

## `ActorsForGC` result

The current reflected `ULevel` has `PropertiesSize = 0x360`; its final reflected
property ends at `0x350`, leaving `0x350..0x360` as generated padding. The old
detector began at aligned `PropertiesSize` and could not inspect a 16-byte
native header whose data slot begins in the final unreflected qword and whose
Count/Capacity straddle the boundary.

The regression now exercises that structural case and the detector admits only
that one independently unreflected adjoining qword before its existing
source-owned `0x40`-byte tail window. It does not open arbitrary earlier Level
memory or use a known offset.

That boundary correction does not turn the current lobby outcome into a value:
the live `ULevel+0x358` header is zero, and every header from `+0x360` through
the original tail bound fails the bounded array grammar or exact Actor/direct
Level-ownership predicates. A diagnostic scan farther into the surrounding
Level memory found array-shaped allocations, but their elements included
module addresses and noncanonical data and therefore failed Actor semantics.
Ghidra likewise found hundreds of unrelated `+0x358` operands, demonstrating
that the displacement alone cannot identify this role.

`ActorsForGC=missing` is therefore the correct result for this observed epoch.
The field may become discoverable only in a runtime state that supplies one
nonempty, stable, directly Level-owned Actor array across both temporal epochs.
It is not selected by `offset-selections.yaml` and has no consumer constant in
`../external/src/game/address.rs`; no stale/default value should be invented.

## Verification

```text
cargo fmt -- --check
cargo test ownership_chain_ -- --nocapture
cargo test actor_gc_array_ -- --nocapture
cargo test reflected_pawn_member
cargo test reflected_pawn_members_do_not_bind_a_live_player_controller_dependency
cargo test eager_runtime_capture_publishes_component_transform_records_and_target -- --nocapture
cargo test current_schema_replay_crosses_sdk_json_then_same_attachment_runtime_gate -- --nocapture
```

All passed after the changes. A rebuilt live TUI refresh is still required to
produce and save a new runtime epoch; an already running executable cannot pick
up the patched detector code.
