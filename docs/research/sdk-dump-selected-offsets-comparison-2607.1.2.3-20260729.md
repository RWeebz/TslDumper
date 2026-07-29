# SDK dump versus pasted and selected offsets for 2607.1.2.3

Date: 2026-07-29

> **Baseline note:** this report records the selected catalog before the
> subsequent 2026-07-29 manifest expansion. The 66 rows classified `S` below
> have since been added as numeric-free exact SDK selectors and emitted from the
> same capture. The current selected result is therefore 123 semantic matches,
> one disagreement, and 82 intentionally absent rows (six contradicted and 76
> unresolved). Selected-Rust line numbers below describe the earlier rendering
> and may have moved; the SDK citations and the original 206-row audit remain
> unchanged.

## Question and evidence boundary

This note compares all 206 constants in the supplied pasted list with the generated
[`selected-offsets.rs`](../../output/2607.1.2.3/selected-offsets.rs#L1), then checks
the local SDK dump under `output/2607.1.2.3/` for owner-qualified reflection
evidence. The requested filename was `selected_offsets.rs`; the artifact actually
present in this capture is `selected-offsets.rs`.

No internet source, external offset list, repository implementation source,
Cheat Engine, Ghidra, or prior research note is used as offset authority here.
The only numeric/semantic authorities are:

- the pasted 206-row input;
- generated selected publication
  [`selected-offsets.rs`](../../output/2607.1.2.3/selected-offsets.rs#L255);
- generated SDK headers under
  [`DUMP_CANONICAL`](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L1)
  (with the local `sdk-index.json` used only to search the same captured declarations).

A same-number hit is not support unless its owner and field path fit the requested
symbol. This matters for generic names such as `ItemID`, `Inventory`, `Health`,
`Slot`, and `Location`.

## Result

The selected publication comparison is exact and exhaustive:

- **57 semantic matches**: 37 reflected/reflection-composed selected constants and
  20 selected runtime/global/layout facts.
- **1 selected disagreement**: `CurrentLevel` is `0x750` in both selected output
  and the SDK, not pasted `0x7D8`.
- **148 symbols are not published as equivalent selected constants**.

Classifying all 206 rows against the SDK as well gives:

| Class | Count | Meaning |
|---|---:|---|
| `E` exact selected match | 37 | Same semantic field/path and same number in selected output. |
| `R` selected runtime/global/layout match | 20 | Same semantic number is selected, but it is not an ordinary reflected property. |
| `M` mismatch/contradiction | 7 | One selected disagreement plus six absent-selected rows contradicted by owner-qualified SDK evidence. |
| `S` absent selected, SDK-supported | 66 | Not published by selected output, but the SDK supports the field/path (some human aliases remain explicitly qualified). |
| `U` ambiguous/unresolved | 76 | Absent selected and the SDK does not prove the pasted alias/path. |
| **Total** | **206** | Every pasted symbol appears once below. |

The most consequential conclusions are:

1. `CurrentLevel = 0x7D8` is stale for this dump. `UWorld::CurrentLevel` is
   `0x750` in the SDK
   ([Engine_classes.h:9491](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L9491))
   and selected output
   ([selected-offsets.rs:357](../../output/2607.1.2.3/selected-offsets.rs#L357)).
2. Pasted `Actors = 0x50` numerically matches selected `ACTOR_CONTAINER`, not
   selected `ACTORS_ARRAY`. The selected runtime path is
   `World -> Level + 0x50 -> native container + 0x0`
   ([selected-offsets.rs:360](../../output/2607.1.2.3/selected-offsets.rs#L360),
   [selected-offsets.rs:361](../../output/2607.1.2.3/selected-offsets.rs#L361)).
   Calling `0x50` “Actors” collapses two different path edges.
3. Pasted `GroggyHealth = 0x16A4` is mislabeled: the reflected
   `TslCharacter + 0x16A4` property is `BlueBlockerGaugeTotalMax`
   ([TslGame_classes.h:3008](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L3008)).
   Conversely, pasted `BlueBlockerGaugeTotalMax = 0x10` is not the direct
   character member.
4. Pasted `bIsInVehicle_CP = 0x63C` is contradicted by the SDK:
   `TslAnimInstance + 0x63C` is `bIsLocalPlayer`
   ([TslGame_classes.h:13262](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L13262)).
5. Pasted `CapsuleComponent = 0x300` is stale for `ACharacter`; the SDK emits
   `CapsuleComponent` at `0x728`
   ([Engine_classes.h:394](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L394)).
6. Pasted `Inventory = 0x1F0` is not `AInventoryFacade::Inventory`; that reflected
   pointer is `0x418`
   ([TslGame_classes.h:898](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L898)).
7. `GNames = 0x12146EC0` is not the selected recipe's outer root storage
   (`0x12146EE0`); it exactly matches `GNAMES_INNER_STORAGE`
   ([selected-offsets.rs:268](../../output/2607.1.2.3/selected-offsets.rs#L268),
   [selected-offsets.rs:295](../../output/2607.1.2.3/selected-offsets.rs#L295)).

## Exhaustive 206-row comparison

“Selected” says `absent` when no equivalent published constant/function parameter
exists. `S` does not mean the pasted human name was present verbatim: a row marked
“typed alias” is supported by owner, type, adjacency, or a paired reflected
callback, and that qualification is part of the result.

| # | Pasted symbol | Pasted | Selected comparison | SDK/owner result | Class |
|---:|---|---:|---|---|:---:|
| 1 | `XenuineDecrypt` | `0x10530E28` | exact `XENUINE_DECRYPT` ([L256](../../output/2607.1.2.3/selected-offsets.rs#L256)) | Module storage/global, not reflection. | `R` |
| 2 | `UWorld` | `0x11EBE2A8` | exact `UWORLD` ([L260](../../output/2607.1.2.3/selected-offsets.rs#L260)) | Module storage/global, not a member offset. | `R` |
| 3 | `GNames` | `0x12146EC0` | exact `GNAMES_INNER_STORAGE` ([L295](../../output/2607.1.2.3/selected-offsets.rs#L295)); outer root is `0x12146EE0` | Registry recipe/global. | `R` |
| 4 | `GNamesPtr` | `0x8` | exact recipe `chunks_member_offset` ([L272](../../output/2607.1.2.3/selected-offsets.rs#L272)) | Registry layout member, not a UObject property. | `R` |
| 5 | `ChunkSize` | `0x3F8C` | exact `CHUNK_SIZE` ([L299](../../output/2607.1.2.3/selected-offsets.rs#L299)) | Registry cardinality, not reflection. | `R` |
| 6 | `GObjects` | `0x11E7ED68` | exact array storage ([L308](../../output/2607.1.2.3/selected-offsets.rs#L308)) | Registry/global recipe. | `R` |
| 7 | `CurrentLevel` | `0x7D8` | selected `0x750` ([L357](../../output/2607.1.2.3/selected-offsets.rs#L357)) | `Engine.World::CurrentLevel = 0x750` ([Engine_classes.h:9491](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L9491)). | `M` |
| 8 | `Actors` | `0x50` | matches `ACTOR_CONTAINER`, not `ACTORS_ARRAY` ([L360](../../output/2607.1.2.3/selected-offsets.rs#L360)) | Runtime native-container edge; actual array edge is `+0x0`. | `R` |
| 9 | `ActorsForGC` | `0x4A8` | absent | No owner-qualified reflected declaration at this value. | `U` |
| 10 | `GameInstance` | `0x3E8` | exact runtime `GAME_INSTANCE` ([L356](../../output/2607.1.2.3/selected-offsets.rs#L356)) | Runtime/native World edge; SDK `UWorld` has padding over this location ([Engine_classes.h:9487](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L9487)). | `R` |
| 11 | `GameState` | `0x250` | absent | No owner-qualified SDK member recovered at this path/value. | `U` |
| 12 | `LocalPlayer` | `0x58` | exact selected `LOCAL_PLAYERS` ([L359](../../output/2607.1.2.3/selected-offsets.rs#L359)) | Runtime TArray edge; pasted singular name hides the array. | `R` |
| 13 | `PlayerController` | `0x38` | exact runtime `PLAYER_CONTROLLER` ([L468](../../output/2607.1.2.3/selected-offsets.rs#L468)) | Runtime edge from one LocalPlayer element. | `R` |
| 14 | `AcknowledgedPawn` | `0x4C0` | exact ([L470](../../output/2607.1.2.3/selected-offsets.rs#L470)) | `Engine.PlayerController::AcknowledgedPawn` ([Engine_classes.h:1452](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L1452)). | `E` |
| 15 | `PlayerCameraManager` | `0x4E8` | exact ([L501](../../output/2607.1.2.3/selected-offsets.rs#L501)) | Exact SDK property ([Engine_classes.h:1456](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L1456)). | `E` |
| 16 | `ObjID` | `0x28` | exact `OBJECT_ID` ([L337](../../output/2607.1.2.3/selected-offsets.rs#L337)) | Captured UObject name-index input/layout, not an SDK property declaration. | `R` |
| 17 | `DecryptNameIndexRor` | `0x1` | semantic match: selected uses rotate-right ([L342](../../output/2607.1.2.3/selected-offsets.rs#L342)) | Decoder operation selector, not reflection. | `R` |
| 18 | `DecryptNameIndexXorKey1` | `0x9E2E6EF0` | encoded exactly in function ([L341](../../output/2607.1.2.3/selected-offsets.rs#L341)) | Decoder constant. | `R` |
| 19 | `DecryptNameIndexXorKey2` | `0x64865594` | encoded exactly in function ([L344](../../output/2607.1.2.3/selected-offsets.rs#L344)) | Decoder constant. | `R` |
| 20 | `DecryptNameIndexXorKey3` | `0xFFFF0000` | encoded exactly in function ([L343](../../output/2607.1.2.3/selected-offsets.rs#L343)) | Decoder mask. | `R` |
| 21 | `DecryptNameIndexRval` | `0x8` | `rotate_right(8)` ([L342](../../output/2607.1.2.3/selected-offsets.rs#L342)) | Decoder shift. | `R` |
| 22 | `DecryptNameIndexSval` | `0x8` | `wrapping_shl(8)` ([L343](../../output/2607.1.2.3/selected-offsets.rs#L343)) | Decoder shift. | `R` |
| 23 | `DecryptNameIndexDval` | `0x0` | `wrapping_shr(0)` ([L343](../../output/2607.1.2.3/selected-offsets.rs#L343)) | Decoder shift. | `R` |
| 24 | `ViewTarget` | `0x450` | absent | `Engine.PlayerCameraManager::ViewTarget` ([Engine_classes.h:1381](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L1381)). | `S` |
| 25 | `CameraCacheLocation` | `0x1BF0` | exact composed path ([L503](../../output/2607.1.2.3/selected-offsets.rs#L503)) | Nested reflection sum `0x1640 + 0x10 + 0x5A0`; not one direct member. | `E` |
| 26 | `CameraCacheRotation` | `0x1650` | exact composed path ([L504](../../output/2607.1.2.3/selected-offsets.rs#L504)) | Nested reflection sum `0x1640 + 0x10 + 0x0`. | `E` |
| 27 | `CameraCacheFOV` | `0x1C00` | exact composed path ([L502](../../output/2607.1.2.3/selected-offsets.rs#L502)) | Nested reflection sum `0x1640 + 0x10 + 0x5B0`. | `E` |
| 28 | `LastTeamNum` | `0x2718` | exact alias `TEAM_ID` ([L475](../../output/2607.1.2.3/selected-offsets.rs#L475)) | Reflected opaque `TslCharacter` field; selected canonical alias. | `E` |
| 29 | `TeamNumber` | `0xA20` | exact ([L474](../../output/2607.1.2.3/selected-offsets.rs#L474)) | Exact SDK property ([TslGame_classes.h:7914](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L7914)). | `E` |
| 30 | `MyHUD` | `0x4E0` | absent | Typed alias: `APlayerController + 0x4E0` is an `AHUD*` ([Engine_classes.h:1455](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L1455)). | `S` |
| 31 | `BlockInputWidgetList` | `0x5C8` | absent | Typed alias: `ATslBaseHUD + 0x5C8` is `TArray<UBlockInputUserWidget*>` ([TslGame_classes.h:2344](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L2344)). | `S` |
| 32 | `bShowMouseCursor` | `0x670` | absent | Exact SDK bitfield, mask `0x01` ([Engine_classes.h:1486](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L1486)). | `S` |
| 33 | `ComponentLocation` | `0x360` | exact runtime composition `ACTOR_ROOT_COMPONENT_POSITION` ([L571](../../output/2607.1.2.3/selected-offsets.rs#L571)) | Runtime/native transform subfield, not a reflected property. | `R` |
| 34 | `ComponentToWorld` | `0x350` | exact runtime `COMPONENT_TO_WORLD` ([L570](../../output/2607.1.2.3/selected-offsets.rs#L570)) | Runtime inline transform edge. | `R` |
| 35 | `CharacterState` | `0x2B0C` | absent | Defensible typed alias: unique `TslCharacter` byte at `0x2B0C` ([TslGame_classes.h:3286](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L3286)) and owner has `OnRep_CharacterState` ([TslGame_classes.h:3661](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L3661)); raw name remains opaque. | `S` |
| 36 | `CharacterName` | `0x1EB0` | exact ([L476](../../output/2607.1.2.3/selected-offsets.rs#L476)) | Exact SDK property ([TslGame_classes.h:3145](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L3145)). | `E` |
| 37 | `CharacterMovement` | `0x6D8` | exact ([L575](../../output/2607.1.2.3/selected-offsets.rs#L575)) | Exact SDK encrypted pointer ([Engine_classes.h:389](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L389)). | `E` |
| 38 | `WorldToMap` | `0x9DC` | absent | No owner-qualified matching SDK field; a numeric hit in another owner is not evidence. | `U` |
| 39 | `LayoutData` | `0x40` | absent | `UMG.CanvasPanelSlot::LayoutData` ([UMG_classes.h:144](../../output/2607.1.2.3/DUMP_CANONICAL/UMG_classes.h#L144)). | `S` |
| 40 | `Offsets` | `0x0` | absent | Nested `UMG.AnchorData::Offsets` ([UMG_struct.h:135](../../output/2607.1.2.3/DUMP_CANONICAL/UMG_struct.h#L135)). | `S` |
| 41 | `Alignment` | `0x20` | absent | Nested `UMG.AnchorData::Alignment` ([UMG_struct.h:137](../../output/2607.1.2.3/DUMP_CANONICAL/UMG_struct.h#L137)). | `S` |
| 42 | `Visibility` | `0xA9` | absent | `UMG.Widget::Visibility` ([UMG_classes.h:1226](../../output/2607.1.2.3/DUMP_CANONICAL/UMG_classes.h#L1226)). | `S` |
| 43 | `SelectMinimapSizeIndex` | `0x5C8` | absent | No exact/owner-qualified declaration recovered. | `U` |
| 44 | `Slot` | `0x38` | absent | `UMG.Widget::Slot` ([UMG_classes.h:1216](../../output/2607.1.2.3/DUMP_CANONICAL/UMG_classes.h#L1216)). | `S` |
| 45 | `WidgetStateMap` | `0x550` | absent | No exact/owner-qualified declaration recovered. | `U` |
| 46 | `FeatureRepObject` | `0xCF0` | absent | Typed alias: `TslGameStateBase + 0xCF0` is `TArray<UTslModeFeatureRepObject*>` ([TslGame_classes.h:5341](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L5341)). | `S` |
| 47 | `SafetyZonePosition` | `0xB0` | absent | Exact SDK member on `TslGame.*167a19cac0` ([TslGame_classes.h:20234](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L20234)). | `S` |
| 48 | `SafetyZoneRadius` | `0xBC` | absent | Exact SDK member ([TslGame_classes.h:20235](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L20235)). | `S` |
| 49 | `BlueZoneRadius` | `0xCC` | absent | Case-only alias `BluezoneRadius` ([TslGame_classes.h:20237](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L20237)). | `S` |
| 50 | `BlueZonePosition` | `0xC0` | absent | Typed/adjacent alias: vector between named Safety position/radius and Bluezone radius ([TslGame_classes.h:20236](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L20236)); reflected function parameter also names `BlueZonePosition` ([TslGame_classes.h:7621](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L7621)). | `S` |
| 51 | `NumAliveTeams` | `0x4B0` | absent | Exact SDK property ([TslGame_classes.h:5195](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L5195)). | `S` |
| 52 | `HeaFlag` | `0x230` | absent | No reflected owner-qualified member/decoder evidence. | `U` |
| 53 | `Health1` | `0x978` | absent | No reflected member by this semantic name/path. | `U` |
| 54 | `Health2` | `0x990` | absent | No reflected member by this semantic name/path. | `U` |
| 55 | `Health3` | `0x9AC` | absent | No reflected member by this semantic name/path. | `U` |
| 56 | `Health4` | `0x998` | absent | No reflected member by this semantic name/path. | `U` |
| 57 | `Health5` | `0x9AD` | absent | No reflected member by this semantic name/path. | `U` |
| 58 | `Health6` | `0x9A8` | absent | No reflected member by this semantic name/path. | `U` |
| 59 | `Health_keys0` | `0xCEC7A590` | absent | Decoder key; not in SDK reflection. | `U` |
| 60 | `Health_keys1` | `0x9B63B26A` | absent | Decoder key; not in SDK reflection. | `U` |
| 61 | `Health_keys2` | `0xCA150EA5` | absent | Decoder key; not in SDK reflection. | `U` |
| 62 | `Health_keys3` | `0x6A38488D` | absent | Decoder key; not in SDK reflection. | `U` |
| 63 | `Health_keys4` | `0xA911D0A` | absent | Decoder key; not in SDK reflection. | `U` |
| 64 | `Health_keys5` | `0x23DDA248` | absent | Decoder key; not in SDK reflection. | `U` |
| 65 | `Health_keys6` | `0x9458DC8` | absent | Decoder key; not in SDK reflection. | `U` |
| 66 | `Health_keys7` | `0xA521B921` | absent | Decoder key; not in SDK reflection. | `U` |
| 67 | `Health_keys8` | `0xBA27A58` | absent | Decoder key; not in SDK reflection. | `U` |
| 68 | `Health_keys9` | `0xB0EF6A87` | absent | Decoder key; not in SDK reflection. | `U` |
| 69 | `Health_keys10` | `0xE2757FB9` | absent | Decoder key; not in SDK reflection. | `U` |
| 70 | `Health_keys11` | `0x878ADB16` | absent | Decoder key; not in SDK reflection. | `U` |
| 71 | `Health_keys12` | `0xBD0AAFD5` | absent | Decoder key; not in SDK reflection. | `U` |
| 72 | `Health_keys13` | `0x6A938D07` | absent | Decoder key; not in SDK reflection. | `U` |
| 73 | `Health_keys14` | `0x8D099E38` | absent | Decoder key; not in SDK reflection. | `U` |
| 74 | `Health_keys15` | `0xEDD82AB0` | absent | Decoder key; not in SDK reflection. | `U` |
| 75 | `GroggyHealth` | `0x16A4` | absent | Contradicted: this is `TslCharacter::BlueBlockerGaugeTotalMax` ([TslGame_classes.h:3008](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L3008)). | `M` |
| 76 | `BlueBlockerGaugeTotalMax` | `0x10` | absent | Contradicted: direct reflected field is `0x16A4`, not `0x10` ([TslGame_classes.h:3008](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L3008)). | `M` |
| 77 | `PlayerArray` | `0x428` | exact `GAMESTATE_PLAYER_ARRAY` ([L407](../../output/2607.1.2.3/selected-offsets.rs#L407)) | `Engine.GameStateBase::PlayerArray` ([Engine_classes.h:814](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L814)). | `E` |
| 78 | `AccountId` | `0x770` | exact ([L473](../../output/2607.1.2.3/selected-offsets.rs#L473)) | Exact SDK property ([TslGame_classes.h:7893](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L7893)). | `E` |
| 79 | `PlayerName` | `0x458` | exact ([L472](../../output/2607.1.2.3/selected-offsets.rs#L472)) | Exact SDK property ([Engine_classes.h:1670](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L1670)). | `E` |
| 80 | `PlayerStatusType` | `0x47C` | absent | `APlayerState + 0x47C` is a packed byte containing several bool properties/masks, not a reflected `PlayerStatusType` member ([Engine_classes.h:1673](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L1673)). | `U` |
| 81 | `SquadMemberIndex` | `0xA30` | absent | Exact SDK property ([TslGame_classes.h:7916](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L7916)). | `S` |
| 82 | `PlayerState` | `0x438` | exact ([L471](../../output/2607.1.2.3/selected-offsets.rs#L471)) | Exact SDK encrypted pointer ([Engine_classes.h:1288](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L1288)). | `E` |
| 83 | `PlayerStatistics` | `0xA24` | absent | SDK has an opaque `0xC` struct at this owner/offset ([TslGame_classes.h:7915](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L7915)), but does not recover the pasted alias. | `U` |
| 84 | `DamageDealtOnEnemy` | `0x714` | absent | Exact SDK property ([TslGame_classes.h:7883](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L7883)). | `S` |
| 85 | `SpectatedCount` | `0x1DDC` | exact selected alias ([L478](../../output/2607.1.2.3/selected-offsets.rs#L478)) | Reflected opaque `TslCharacter` field, selected canonical alias. | `E` |
| 86 | `ping` | `0x410` | absent | Case-only exact SDK `APlayerState::Ping` ([Engine_classes.h:1662](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L1662)). | `S` |
| 87 | `MatchId` | `0x4E0` | absent | Exact SDK property ([TslGame_classes.h:5212](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L5212)). | `S` |
| 88 | `CapsuleComponent` | `0x300` | absent | Contradicted for `ACharacter`: exact property is `0x728` ([Engine_classes.h:394](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L394)). | `M` |
| 89 | `CustomTimeDilation` | `0x3AC` | absent | Exact `Engine.Actor::CustomTimeDilation` ([Engine_classes.h:89](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L89)). | `S` |
| 90 | `PartnerLevel` | `0x806` | absent | Exact SDK property ([TslGame_classes.h:7896](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L7896)). | `S` |
| 91 | `SurvivalTier` | `0xCE0` | absent | Unresolved nested path. Named `FWuPubgIdData::SurvivalTier` is `+0x28` ([TslGame_struct.h:13299](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_struct.h#L13299)), but player state uses a distinct opaque `0x90` struct at `0xCC0`. | `U` |
| 92 | `SurvivalLevel` | `0xCE4` | absent | Same unresolved type mismatch; named struct member is `+0x2C` ([TslGame_struct.h:13300](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_struct.h#L13300)). | `U` |
| 93 | `PubgIdData` | `0xCD8` | absent | Contradicted as the field base: `TslPlayerStateBase::PubgIdData` begins at `0xCC0` ([TslGame_classes.h:7954](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L7954)). | `M` |
| 94 | `CharacterClanInfo` | `0x9B0` | absent | Owner-qualified alias of `TslPlayerStateBase::ClanInfo` ([TslGame_classes.h:7904](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L7904)). | `S` |
| 95 | `EquippedWeapons` | `0x208` | exact composed alias ([L579](../../output/2607.1.2.3/selected-offsets.rs#L579)) | Reflected nested path through an opaque owner/property. | `E` |
| 96 | `WeaponProcessor` | `0xA78` | exact ([L578](../../output/2607.1.2.3/selected-offsets.rs#L578)) | Exact SDK property ([TslGame_classes.h:3729](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L3729)). | `E` |
| 97 | `CurrentWeaponIndex` | `0x319` | exact nested sum `0x318 + 0x1` ([L580](../../output/2607.1.2.3/selected-offsets.rs#L580)) | Nested member; not a direct property at processor base. | `E` |
| 98 | `WeaponTrajectoryData` | `0x1238` | exact ([L581](../../output/2607.1.2.3/selected-offsets.rs#L581)) | Exact SDK property ([TslGame_classes.h:10899](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L10899)). | `E` |
| 99 | `TrajectoryGravityZ` | `0x284` | absent | No owner-qualified reflected field recovered; do not confuse with selected `GRAVITY_SCALE = 0x3BC`. | `U` |
| 100 | `FiringAttachPoint` | `0x8E0` | exact selected alias ([L587](../../output/2607.1.2.3/selected-offsets.rs#L587)) | Reflected opaque field on `TslWeapon`, canonicalized by selected output. | `E` |
| 101 | `ScopingAttachPoint` | `0x1040` | exact ([L588](../../output/2607.1.2.3/selected-offsets.rs#L588)) | Exact SDK property ([TslGame_classes.h:10443](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L10443)). | `E` |
| 102 | `TrajectoryConfig` | `0x108` | exact selected alias ([L582](../../output/2607.1.2.3/selected-offsets.rs#L582)) | Reflected nested opaque field. | `E` |
| 103 | `BallisticCurve` | `0x28` | exact selected alias ([L583](../../output/2607.1.2.3/selected-offsets.rs#L583)) | Reflected nested opaque field. | `E` |
| 104 | `FloatCurves` | `0x38` | exact selected alias ([L584](../../output/2607.1.2.3/selected-offsets.rs#L584)) | Reflected nested opaque field. | `E` |
| 105 | `Mesh3P` | `0x820` | exact alias `MESH_3P_WEAPON` ([L586](../../output/2607.1.2.3/selected-offsets.rs#L586)) | Reflected opaque `TslWeapon` field. | `E` |
| 106 | `Keys` | `0x60` | exact ([L585](../../output/2607.1.2.3/selected-offsets.rs#L585)) | `Engine.RichCurve::Keys` ([Engine_struct.h:6223](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_struct.h#L6223)). | `E` |
| 107 | `AttachedStaticComponentMap` | `0x1508` | absent | No owner-qualified SDK declaration recovered. | `U` |
| 108 | `WeaponConfig_WeaponClass` | `0x5AA` | exact nested sum `0x540 + 0x6A` ([L589](../../output/2607.1.2.3/selected-offsets.rs#L589)) | Nested reflected path, not a direct `TslWeapon + 0x5AA` member. | `E` |
| 109 | `ElapsedCookingTime` | `0xB60` | absent | No exact owner-qualified declaration recovered. | `U` |
| 110 | `PlayerInput` | `0x560` | absent | Exact `Engine.PlayerController::PlayerInput` ([Engine_classes.h:1472](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L1472)). | `S` |
| 111 | `InputAxisProperties` | `0x138` | absent | `UPlayerInput + 0x138` is emitted as padding, not this reflected property ([Engine_classes.h:7562](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L7562)). | `U` |
| 112 | `LastUpdateVelocity` | `0x3E0` | absent | No owner-qualified reflected property recovered. | `U` |
| 113 | `Mesh` | `0x5B0` | exact ([L573](../../output/2607.1.2.3/selected-offsets.rs#L573)) | Exact `Engine.Character::Mesh` ([Engine_classes.h:380](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L380)). | `E` |
| 114 | `RootComponent` | `0x50` | exact ([L569](../../output/2607.1.2.3/selected-offsets.rs#L569)) | Exact encrypted `Engine.Actor::RootComponent` ([Engine_classes.h:11](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L11)). | `E` |
| 115 | `StaticMesh` | `0xAF8` | absent | Exact `Engine.StaticMeshComponent::StaticMesh` ([Engine_classes.h:9114](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L9114)). | `S` |
| 116 | `Eyes` | `0x76C` | absent | No owner-qualified reflected property by this name/path. | `U` |
| 117 | `bAlwaysCreatePhysicsState` | `0x498` | exact ([L598](../../output/2607.1.2.3/selected-offsets.rs#L598)) | Exact SDK bitfield, mask `0x08` ([Engine_classes.h:7666](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L7666)). | `E` |
| 118 | `VehicleMovement` | `0x480` | absent | Exact `PhysXVehicles.WheeledVehicle::VehicleMovement` ([PhysXVehicles_classes.h:5](../../output/2607.1.2.3/DUMP_CANONICAL/PhysXVehicles_classes.h#L5)). | `S` |
| 119 | `VehicleRiderComponent` | `0x2100` | exact ([L592](../../output/2607.1.2.3/selected-offsets.rs#L592)) | Exact SDK property ([TslGame_classes.h:3177](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L3177)). | `E` |
| 120 | `ReplicatedMovement` | `0x88` | exact nested base `0x88 + 0x0` ([L595](../../output/2607.1.2.3/selected-offsets.rs#L595)) | Direct `Engine.Actor::ReplicatedMovement` base ([Engine_classes.h:23](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L23)). | `E` |
| 121 | `LastVehiclePawn` | `0x270` | exact selected alias ([L593](../../output/2607.1.2.3/selected-offsets.rs#L593)) | Reflected opaque `VehicleRiderComponent` pointer. | `E` |
| 122 | `SeatIndex` | `0x230` | exact ([L594](../../output/2607.1.2.3/selected-offsets.rs#L594)) | Exact SDK property ([TslGame_classes.h:19131](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L19131)). | `E` |
| 123 | `Wheels` | `0x328` | absent | Exact `WheeledVehicleMovementComponent::Wheels` ([PhysXVehicles_classes.h:119](../../output/2607.1.2.3/DUMP_CANONICAL/PhysXVehicles_classes.h#L119)). | `S` |
| 124 | `WheelLocation` | `0x100` | absent | Owner-qualified alias of `VehicleWheel::Location` ([PhysXVehicles_classes.h:77](../../output/2607.1.2.3/DUMP_CANONICAL/PhysXVehicles_classes.h#L77)). | `S` |
| 125 | `DampingRate` | `0x54` | absent | `VehicleWheel + 0x54` is an opaque float ([PhysXVehicles_classes.h:43](../../output/2607.1.2.3/DUMP_CANONICAL/PhysXVehicles_classes.h#L43)); SDK does not recover this alias. | `U` |
| 126 | `ShapeRadius` | `0x48` | absent | `VehicleWheel + 0x48` is an opaque float ([PhysXVehicles_classes.h:40](../../output/2607.1.2.3/DUMP_CANONICAL/PhysXVehicles_classes.h#L40)); alias unresolved. | `U` |
| 127 | `DroppedItemGroup` | `0x2F0` | absent | No owner-qualified field/path recovered. | `U` |
| 128 | `ItemPackageItems` | `0x590` | absent | Owner-qualified alias of `ItemPackage::Items` ([TslGame_classes.h:982](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L982)). | `S` |
| 129 | `DroppedItemGroupUItem` | `0x880` | absent | No owner-qualified field/path recovered. | `U` |
| 130 | `AttachedItems` | `0x878` | absent | Exact `TslWeapon::AttachedItems` ([TslGame_classes.h:10225](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L10225)). | `S` |
| 131 | `WeaponAttachmentData` | `0x128` | absent | Exact name occurs at other owners/offsets, not this requested path; unresolved. | `U` |
| 132 | `ItemTable` | `0xB0` | absent | No owner-qualified matching field/path. | `U` |
| 133 | `ItemID` | `0x240` | absent | A numeric/name hit exists only in generic table row `TslGame.*7c946aadc5` ([TslGame_struct.h:19455](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_struct.h#L19455)); without the pasted owner path it is not evidence for this chain. | `U` |
| 134 | `DroppedItem` | `0x470` | absent | `ADroppedItem + 0x470` is `Item`, not `DroppedItem` ([TslGame_classes.h:539](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L539)); pasted alias/path unresolved. | `U` |
| 135 | `AnimScriptInstance` | `0xE40` | exact ([L574](../../output/2607.1.2.3/selected-offsets.rs#L574)) | Exact SDK property ([Engine_classes.h:8380](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L8380)). | `E` |
| 136 | `PreEvalPawnState` | `0x638` | absent | Exact `TslAnimInstance::PreEvalPawnState` ([TslGame_classes.h:13259](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L13259)). | `S` |
| 137 | `bIsInVehicle_CP` | `0x63C` | absent | Contradicted: exact SDK member is `bIsLocalPlayer` ([TslGame_classes.h:13262](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L13262)). | `M` |
| 138 | `bIsParachuting_CP` | `0x92E` | absent | Exact SDK bool byte ([TslGame_classes.h:13425](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L13425)). | `S` |
| 139 | `bIsFreefalling_CP` | `0x92D` | absent | Exact SDK bool byte ([TslGame_classes.h:13424](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L13424)). | `S` |
| 140 | `bEmergencyPickup_Flying_CP` | `0x92F` | absent | Exact SDK bool byte ([TslGame_classes.h:13426](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L13426)). | `S` |
| 141 | `bIsReviving_CP` | `0x932` | absent | Exact SDK bool byte ([TslGame_classes.h:13429](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L13429)). | `S` |
| 142 | `bIsSwimming_CP` | `0x935` | absent | Exact SDK bool byte ([TslGame_classes.h:13432](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L13432)). | `S` |
| 143 | `VTable` | `0xA68` | absent | No reflected property or SDK type evidence supports this label. | `U` |
| 144 | `bIsDBNO_CP` | `0x931` | absent | Exact SDK bool byte ([TslGame_classes.h:13428](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L13428)). | `S` |
| 145 | `bIsDBNO0` | `0x3502` | absent | `TslCharacter + 0x3502` is an opaque bool ([TslGame_classes.h:3348](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L3348)); DBNO alias not recovered. | `U` |
| 146 | `bIsDBNO1` | `0x3500` | absent | Opaque bool at this byte ([TslGame_classes.h:3346](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L3346)); alias unresolved. | `U` |
| 147 | `bIsDBNO2` | `0x3501` | absent | Opaque bool at this byte ([TslGame_classes.h:3347](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L3347)); alias unresolved. | `U` |
| 148 | `bIsScoping_CP` | `0x85D` | absent | Exact SDK bool byte ([TslGame_classes.h:13367](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L13367)). | `S` |
| 149 | `bIsPreparingThrow_CP` | `0x540` | absent | Exact SDK bool byte ([TslGame_classes.h:13573](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L13573)). | `S` |
| 150 | `bIsThrowing_CP` | `0x938` | absent | Exact SDK bool byte ([TslGame_classes.h:13435](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L13435)). | `S` |
| 151 | `bIsFlashed_CP` | `0x63F` | absent | Exact SDK bool byte ([TslGame_classes.h:13265](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L13265)). | `S` |
| 152 | `bIsReloading_CP` | `0x73D` | absent | Exact SDK bool byte ([TslGame_classes.h:13332](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L13332)). | `S` |
| 153 | `RecoilADSRotation_CP` | `0x824` | absent | `TslAnimInstance + 0x824` is padding ([TslGame_classes.h:13356](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L13356)); no reflected member. | `U` |
| 154 | `ControlRotation_CP` | `0x654` | absent | Exact SDK property ([TslGame_classes.h:13281](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L13281)). | `S` |
| 155 | `LeanLeftAlpha_CP` | `0x69C` | absent | Exact SDK property ([TslGame_classes.h:13291](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L13291)). | `S` |
| 156 | `LeanRightAlpha_CP` | `0x6A0` | absent | Exact SDK property ([TslGame_classes.h:13292](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L13292)). | `S` |
| 157 | `CurrentAmmoData` | `0x1048` | absent | Owner has an opaque `int32` at `0x1048` ([TslGame_classes.h:10444](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L10444)); alias not recovered. | `U` |
| 158 | `StaticSockets` | `0xC8` | absent | Owner-qualified alias of `UStaticMesh::Sockets` ([Engine_classes.h:9084](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L9084)). | `S` |
| 159 | `StaticSocketName` | `0x30` | absent | Nested socket object `Engine.*6660b2737c::SocketName` ([Engine_classes.h:11113](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L11113)). | `S` |
| 160 | `StaticRelativeScale` | `0x50` | absent | Nested `RelativeScale` ([Engine_classes.h:11116](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L11116)). | `S` |
| 161 | `StaticRelativeLocation` | `0x38` | absent | Nested `RelativeLocation` ([Engine_classes.h:11114](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L11114)). | `S` |
| 162 | `StaticRelativeRotation` | `0x44` | absent | Nested `RelativeRotation` ([Engine_classes.h:11115](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L11115)). | `S` |
| 163 | `InputYawScale` | `0x664` | absent | Exact SDK property ([Engine_classes.h:1483](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L1483)). | `S` |
| 164 | `AimOffsets` | `0x1BE0` | absent | Exact SDK property ([TslGame_classes.h:3059](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L3059)). | `S` |
| 165 | `AntiCheatCharacterSyncManager` | `0x868` | absent | No exact owner-qualified declaration recovered. | `U` |
| 166 | `TimeSeconds` | `0x9A0` | absent | No reflected `UWorld` property at this offset; SDK emits surrounding storage without this member. | `U` |
| 167 | `TimeTillExplosion` | `0x844` | exact ([L601](../../output/2607.1.2.3/selected-offsets.rs#L601)) | Exact SDK property ([TslGame_classes.h:8186](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L8186)). | `E` |
| 168 | `ExplodeState` | `0x648` | absent | `TslProjectile + 0x648` is inside padding; nearest reflected integer is `0x64C` ([TslGame_classes.h:8148](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L8148)). | `U` |
| 169 | `TrainingMapGrid` | `0x5E0` | exact ([L604](../../output/2607.1.2.3/selected-offsets.rs#L604)) | Exact SDK property ([TslGameMode_classes.h:8068](../../output/2607.1.2.3/DUMP_CANONICAL/TslGameMode_classes.h#L8068)). | `E` |
| 170 | `RecentlyRendered` | `0xBE8` | absent | Owner candidate contains several opaque packed bits at the byte; semantic alias is not recovered ([Engine_classes.h:8577](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L8577)). | `U` |
| 171 | `MortarRotation` | `0x538` | absent | No exact owner-qualified declaration recovered. | `U` |
| 172 | `MortarEntity` | `0xC0` | absent | No exact owner-qualified declaration recovered. | `U` |
| 173 | `MapGrid_Map` | `0x4A8` | absent | Owner-qualified alias of `TslNewWorldMapWidget::MapGrid` ([TslGameUI_classes.h:5893](../../output/2607.1.2.3/DUMP_CANONICAL/TslGameUI_classes.h#L5893)). | `S` |
| 174 | `Gender` | `0xB60` | exact ([L477](../../output/2607.1.2.3/selected-offsets.rs#L477)) | Exact SDK property ([TslGame_classes.h:1470](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L1470)). | `E` |
| 175 | `MouseX` | `0x5016` | absent | Key/index constant, not SDK reflection; unresolved from allowed evidence. | `U` |
| 176 | `MouseY` | `0x5017` | absent | Key/index constant, not SDK reflection; unresolved from allowed evidence. | `U` |
| 177 | `LineTraceSingle` | `0xCC48468` | absent | Function/module address, not SDK reflection; unresolved. | `U` |
| 178 | `HOOK` | `0x118BDB58` | absent | Module/hook address, not SDK reflection; a same-name field elsewhere is irrelevant. | `U` |
| 179 | `HOOK_TWO` | `0xCF48047` | absent | Module/hook address, not SDK reflection. | `U` |
| 180 | `InventoryFacade` | `0x14C0` | absent | Exact encrypted pointer on `TslCharacter` ([TslGame_classes.h:2971](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L2971)). | `S` |
| 181 | `Inventory` | `0x1F0` | absent | Contradicted for `AInventoryFacade`: exact pointer is `0x418` ([TslGame_classes.h:898](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L898)). | `M` |
| 182 | `InventoryItems` | `0x618` | absent | Owner-qualified alias of `AInventory::Items` ([TslGame_classes.h:869](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L869)). | `S` |
| 183 | `InventoryItemCount` | `0x620` | absent | This is `InventoryItems + 0x8`, inside the reflected `TArray` field, not a reflected member; SDK alone does not publish the internal count ABI. | `U` |
| 184 | `InventoryItemTagItemCount` | `0x40` | absent | No owner-qualified reflected field/path recovered. | `U` |
| 185 | `Equipment` | `0x430` | absent | Exact `InventoryFacade::Equipment` ([TslGame_classes.h:900](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L900)). | `S` |
| 186 | `ItemsArray` | `0x588` | absent | Owner-qualified alias of `Equipment::Items` ([TslGame_classes.h:689](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L689)). | `S` |
| 187 | `Durability` | `0x1E4` | absent | Exact SDK property on `TslGame.*a811edd5e5` ([TslGame_classes.h:27799](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L27799)). | `S` |
| 188 | `Durabilitymax` | `0x1E0` | absent | Qualified adjacent alias: opaque float immediately preceding named `Durability` ([TslGame_classes.h:27798](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L27798)); exact raw name is not recovered. | `S` |
| 189 | `VehicleCommonComponent` | `0xB40` | absent | Typed `TslWheeledVehicle` pointer at `0xB40` ([TslGame_classes.h:11287](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L11287)). | `S` |
| 190 | `FloatingVehicleCommonComponent` | `0x4F0` | absent | Exact `TslFloatingVehicle::VehicleCommonComponent` ([TslGame_classes.h:4805](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L4805)). | `S` |
| 191 | `VehicleFuel` | `0x2E0` | absent | Owner-qualified alias of common component `Fuel` ([TslGame_classes.h:21193](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L21193)). | `S` |
| 192 | `VehicleFuelMax` | `0x2E4` | absent | Qualified paired alias: opaque float immediately after `Fuel` ([TslGame_classes.h:21194](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L21194)); raw name remains opaque. | `S` |
| 193 | `VehicleHealth` | `0x2D8` | absent | Owner-qualified alias of common component `Health` ([TslGame_classes.h:21191](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L21191)). | `S` |
| 194 | `VehicleHealthMax` | `0x2DC` | absent | Qualified paired alias: opaque float immediately after `Health` ([TslGame_classes.h:21192](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L21192)); raw name remains opaque. | `S` |
| 195 | `PhysxSDK` | `0x1196EF88` | absent | Module/global address, not SDK reflection; unresolved. | `U` |
| 196 | `PhysicsScene` | `0x2F8` | absent | Native `UWorld`/engine storage hypothesis, not a reflected member in this SDK. | `U` |
| 197 | `mPhysXScene` | `0xD0` | absent | Native PhysX subobject hypothesis, not SDK reflection. | `U` |
| 198 | `rigid_dynamics` | `0x3B98` | absent | Native PhysX layout hypothesis, not SDK reflection. | `U` |
| 199 | `Unreal_Engine` | `0x11EBA590` | absent | Module/global address, not SDK reflection. | `U` |
| 200 | `CurrentMinimapViewScale1D` | `0x4A4` | absent | No owner-qualified reflected declaration recovered. | `U` |
| 201 | `LastMinimapPos` | `0x4B8` | absent | No owner-qualified reflected declaration recovered. | `U` |
| 202 | `Minimap` | `0x2D8` | absent | No owner-qualified reflected declaration recovered. | `U` |
| 203 | `GlobalAnimRateScale` | `0xEE8` | absent | Exact `SkeletalMeshComponent::GlobalAnimRateScale` ([Engine_classes.h:8388](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L8388)). | `S` |
| 204 | `LastDamage` | `0x1AC8` | absent | `TslCharacter` has an opaque `0x60` struct at this offset ([TslGame_classes.h:3040](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L3040)), but the alias is not recovered. | `U` |
| 205 | `RecoilValueVector` | `0x1160` | absent | This location lies in inherited/opaque weapon storage; no owner-qualified reflected alias recovered. | `U` |
| 206 | `VerticalRecovery` | `0x1228` | absent | `TslWeapon_Trajectory + 0x1228` is emitted as padding ([TslGame_classes.h:10898](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L10898)); no reflected field. | `U` |

## Bitfield and bool cautions

An offset identifies a storage byte, not necessarily a complete boolean identity.
For example, `bShowMouseCursor` shares byte `0x670` with at least five other
reflected booleans and is specifically mask `0x01`
([Engine_classes.h:1486](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L1486)).
`bAlwaysCreatePhysicsState` is mask `0x08` at byte `0x498`
([Engine_classes.h:7666](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L7666)).
Consumers must use the emitted mask, not interpret the entire byte as that flag.

`PlayerStatusType = 0x47C` is especially misleading: the SDK emits multiple
independent bitfields in that byte (`bIsSpectator`, an opaque bit, `bIsABot`, and
others), with distinct masks
([Engine_classes.h:1673](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L1673)).
The three `bIsDBNO0/1/2` bytes at `0x3500..0x3502` do exist, but all three names
are opaque in this dump, so their DBNO semantics cannot be recovered from SDK
reflection alone
([TslGame_classes.h:3346](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L3346)).

Most `TslAnimInstance` `_CP` values in the table are emitted as one-byte `bool`
properties rather than packed `: 1` bitfields. That does not rescue stale labels:
the exact byte at `0x63C` is still `bIsLocalPlayer`, while `0x824` is padding.

## Nested field-path cautions

Several pasted “offsets” are sums or ABI subfields rather than direct reflected
members:

- Camera cache values are three-edge sums recorded directly by selected output:
  `Location = 0x1640 + 0x10 + 0x5A0`, `Rotation = 0x1640 + 0x10 + 0x0`, and
  `FOV = 0x1640 + 0x10 + 0x5B0`
  ([selected-offsets.rs:502](../../output/2607.1.2.3/selected-offsets.rs#L502)).
- `CurrentWeaponIndex = 0x319` is `0x318 + 0x1`
  ([selected-offsets.rs:580](../../output/2607.1.2.3/selected-offsets.rs#L580)).
- `WeaponConfig_WeaponClass = 0x5AA` is `0x540 + 0x6A`
  ([selected-offsets.rs:589](../../output/2607.1.2.3/selected-offsets.rs#L589)).
- `ReplicatedMovement = 0x88` is the base of a reflected inline
  `FRepMovement`; individual subfields require their own offsets
  ([Engine_classes.h:23](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L23)).
- The static-socket chain is owner-sensitive:
  `UStaticMesh::Sockets + 0xC8`, then each `Engine.*6660b2737c` socket has
  `SocketName +0x30`, `RelativeLocation +0x38`, `RelativeRotation +0x44`, and
  `RelativeScale +0x50`
  ([Engine_classes.h:9084](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L9084),
  [Engine_classes.h:11113](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L11113)).
  These must not be substituted with the different `USkeletalMeshSocket`
  layout, whose location begins at `0x40`
  ([Engine_classes.h:8517](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L8517)).
- `InventoryItemCount = 0x620` is numerically `Inventory::Items (0x618) + 8`.
  Reflection proves only the `TArray<UItem*> Items` field at `0x618`
  ([TslGame_classes.h:869](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L869));
  it does not emit a separate reflected `InventoryItemCount` property.
- The `SurvivalTier`/`SurvivalLevel` rows cannot be safely composed from
  `TslPlayerStateBase::PubgIdData`: that owner uses an opaque `0x90` struct at
  `0xCC0`, while the separately named `FWuPubgIdData` is `0x98` bytes and puts
  the fields at `+0x28/+0x2C`
  ([TslGame_classes.h:7954](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L7954),
  [TslGame_struct.h:13295](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_struct.h#L13295)).

## What the SDK dump can and cannot add to selected output

The SDK dump supplies useful missing reflected fields—HUD, UI layout, game-state,
animation, inventory, vehicle, and static-socket data—but it cannot validate the
health decoder constants, module hooks, PhysX globals/native subobjects, mouse-key
indices, native World fields, or padding-backed hypotheses. Those remain `U`
under the user-requested “SDK dump first, nowhere else” evidence boundary.

The 66 `S` rows are candidates for deliberate selected-publication expansion,
not an instruction to copy every value. Exact named fields are much stronger than
qualified opaque aliases (`Durabilitymax`, `VehicleFuelMax`, `VehicleHealthMax`,
`CharacterState`, `BlueZonePosition`). Any future publication should preserve
the owner, nested path, property type, and bool mask rather than flattening them
into an untyped number.
