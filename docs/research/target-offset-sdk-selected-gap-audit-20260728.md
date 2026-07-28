# target_offset.txt coverage against the SDK and selected offsets

Date: 2026-07-28

## Captured-artifact outcome

The 206 declarations in [target_offset.txt](../../target_offset.txt#L1) resolve as follows against the current v2607.1.1.103 repository artifacts:

- **52 present on both authority/index and selected sides.** This includes exact constants plus proved aliases, deterministic compositions, and the DecryptNameIndex function representation.
- **49 SDK-authority-only.** A current declaration or semantic SDK path exists, but no item is emitted in [output/selected-offsets.rs](../../output/selected-offsets.rs#L1).
- **86 have no proved match in either.** No exact/canonical/semantic identity was found at the target value and no selected item exists.
- **14 are SDK name collisions or value mismatches.** The spelling occurs in the SDK, but not at the target value/identity; these are not current authoritative matches.
- **1 is a captured missing outcome:** ActorsForGC.
- **2 were SDK-capture integration gaps in the audited artifacts:** ComponentLocation and ComponentToWorld. Their semantic detector existed, but the captured SDK index and selected artifact did not contain its records.
- **1 is a deferred runtime-discovery gap:** TrajectoryGravityZ. The name exists in the captured name pool, and an unrelated AnimInstance-owned `GravityScale` happens to occupy 0x3BC, but no trajectory-owned reflected property or implemented semantic detector currently establishes that offset.
- **1 is intentionally excluded:** GNamesPtr uses a different semantic from this repository's typed GNAMES root recipe and is not required.

At the generated C++ header layer, 35 targets are present on both sides, 49 are C++-SDK-only, 17 are selected-only because bootstrap/runtime facts are deliberately not reflected into raw C++ headers, and the remaining 105 are neither confirmed current C++ declarations nor selected items. At the richer SDK-index authority layer, every selected semantic item has an authority record, so there are no selected-only authority gaps.

The requested filename was singular; the actual artifact is [output/selected-offsets.rs](../../output/selected-offsets.rs#L1) (plural). It contains 57 pub const declarations and two decoder functions.

## Implementation follow-up

The implementation following this audit closes the two component integration
gaps in code. Eager `LiveRuntimeCapture` now requests and invokes the existing
component-transform detector, and the selected catalog can publish
`COMPONENT_TO_WORLD`, composed `ACTOR_ROOT_COMPONENT_POSITION`, and their
dependency-closed recipe. The manifest separately selects the exact reflected
`GRAVITY_SCALE` and places it beside the non-emitted
`TRAJECTORY_GRAVITY_Z` placeholder in a `Suspicious` layout group; this does not
transfer authority between the two identities.

The selected Discovery Report now includes a machine-readable
`live_runtime_capture_catalog` with eager targets, required-discovery statuses,
target statuses, and publication-selection flags. Checked-in files under
`output/` still describe the audited pre-change capture and are not rewritten
from historical values. A fresh live semantic capture is required to publish
the new schemas and current component offsets.

## Method

Primary sources only were used:

- [docs/CONTEXT.md](../CONTEXT.md#L651) defines Property Offset identity as package + directly declaring owner kind/name + property name, treats duplicates as ambiguity, and permits controlled semantic aliases only with exact resolution.
- [docs/CONTEXT.md](../CONTEXT.md#L741) defines the Selected Offset Catalog as the product of one verified SDK index, manifest, and accepted runtime discoveries; it may contain property aliases, complete runtime recipes, runtime aliases, and decoder functions.
- [output/sdk-index.json](../../output/sdk-index.json#L1) is schema 16 and identifies its authority model as current_invocation_semantic. Its declaration graph, bootstrap discoveries, and runtime discoveries were the SDK-side authority input.
- [output/DUMP](../../output/DUMP) and [output/DUMP_CANONICAL](../../output/DUMP_CANONICAL) are the raw and canonical generated C++ SDK trees. All 70 normalized same-name/same-value declaration candidates across 69 target rows (Mesh has two) were cross-checked as rendered fields; canonical AcknowledgedPawn is rendered at [Engine_classes.h](../../output/DUMP_CANONICAL/Engine_classes.h#L1454).
- [output/selected-offsets-provenance.json](../../output/selected-offsets-provenance.json#L152) owns compatibility mappings such as GNAMES, LOCAL_PLAYER, ACTORS_ARRAY, and MESH_3P, as well as unresolved external coverage.
- [output/selected-offsets.rs](../../output/selected-offsets.rs#L49) and [output/selected-offsets-runtime-sdk.h](../../output/selected-offsets-runtime-sdk.h#L5) are the concrete generated selected artifacts.

Name comparison ignored only case and separator style. A value had to agree. Numeric equality alone was never treated as identity: the domain policy explicitly says equal or nearby offsets do not make roles interchangeable ([docs/CONTEXT.md](../CONTEXT.md#L498)). Semantic equivalence was accepted only when the selected provenance named the exact raw SDK path, deterministic composition, bootstrap record, or runtime discovery.

Matrix codes: E exact declaration/item; C canonical alias; S semantic alias/declaration/composition; B bootstrap authority/program; R runtime authority; I implemented discovery omitted from active capture; D deferred discovery/name evidence only; N intentionally not applicable; M same spelling but wrong value/identity; U missing or unresolved authority; ? ambiguous; — absent. “Both” refers to the SDK authority/index side plus selected-offsets.rs; the C++ SDK column separately shows whether the fact is rendered as a reflected declaration.

## Complete 206-entry matrix

| # | Target | Value | SDK authority/index | C++ SDK | selected-offsets.rs | Disposition |
|---:|---|---:|---|---|---|---|
| 1 | [XenuineDecrypt](../../target_offset.txt#L1) | 0x1047DA28 | B [XENUINE_DECRYPT](../../output/sdk-index.json#L2070852) | — | E [XENUINE_DECRYPT](../../output/selected-offsets.rs#L50) | Both |
| 2 | [UWorld](../../target_offset.txt#L2) | 0x11DFA228 | R [runtime_discoveries.g_world](../../output/sdk-index.json#L2071439) | — | E [UWORLD](../../output/selected-offsets.rs#L51) | Both |
| 3 | [GNames](../../target_offset.txt#L3) | 0x12082EB0 | B [GNAMES_INNER_STORAGE](../../output/sdk-index.json#L2070913) | — | S [GNAMES_INNER_STORAGE](../../output/selected-offsets.rs#L53) | Both |
| 4 | [GNamesPtr](../../target_offset.txt#L4) | 0x0 | N different semantic; intentionally excluded | — | N [typed GNAMES root operations](../../output/selected-offsets.rs#L46) are not this target | Not required |
| 5 | [ChunkSize](../../target_offset.txt#L5) | 0x41C8 | B [CHUNK_SIZE](../../output/sdk-index.json#L2070913) | — | E [CHUNK_SIZE](../../output/selected-offsets.rs#L54) | Both |
| 6 | [GObjects](../../target_offset.txt#L6) | 0x11DBACE0 | B [GOBJECTS_ARRAY_STORAGE](../../output/sdk-index.json#L2071062) | — | S [GOBJECTS_ARRAY_STORAGE](../../output/selected-offsets.rs#L56) | Both |
| 7 | [CurrentLevel](../../target_offset.txt#L7) | 0x228 | E Engine::World::CurrentLevel | E | E [CURRENT_LEVEL](../../output/selected-offsets.rs#L78) | Both |
| 8 | [Actors](../../target_offset.txt#L8) | 0x160 | R [actors_array edge 1](../../output/sdk-index.json#L2071532) | — | S [ACTOR_CONTAINER](../../output/selected-offsets.rs#L80) | Both |
| 9 | [ActorsForGC](../../target_offset.txt#L9) | 0x358 | U [actors_for_gc missing](../../output/sdk-index.json#L2071707) | — | U | Captured missing |
| 10 | [GameInstance](../../target_offset.txt#L10) | 0xA70 | R [game_instance edge 0](../../output/sdk-index.json#L2071788) | — | E [GAME_INSTANCE](../../output/selected-offsets.rs#L77) | Both |
| 11 | [GameState](../../target_offset.txt#L11) | 0x3E0 | M Engine::GameModeBase@0x480, Engine::LevelCollection@0x8, TslGame::TslAnimInstance@0xAE8 | M | — | Mismatch |
| 12 | [LocalPlayer](../../target_offset.txt#L12) | 0x50 | R [local_players edge 0](../../output/sdk-index.json#L2071897) | — | S [LOCAL_PLAYERS](../../output/selected-offsets.rs#L79) | Both |
| 13 | [PlayerController](../../target_offset.txt#L13) | 0x38 | R [player_controller edge 0](../../output/sdk-index.json#L2072018) | — | E [PLAYER_CONTROLLER](../../output/selected-offsets.rs#L90) | Both |
| 14 | [AcknowledgedPawn](../../target_offset.txt#L14) | 0x4C8 | C Engine::PlayerController::*f354dd8dab -> AcknowledgedPawn | C | E [ACKNOWLEDGED_PAWN](../../output/selected-offsets.rs#L92) | Both |
| 15 | [PlayerCameraManager](../../target_offset.txt#L15) | 0x4F0 | E Engine::PlayerController::PlayerCameraManager | E | E [PLAYER_CAMERA_MANAGER](../../output/selected-offsets.rs#L106) | Both |
| 17 | [ObjID](../../target_offset.txt#L17) | 0x24 | S OBJECT_ID | — | S [OBJECT_ID](../../output/selected-offsets.rs#L60) | Both |
| 18 | [DecryptNameIndexRor](../../target_offset.txt#L18) | 0x1 | B [u_object_layout](../../output/sdk-index.json#L2071162) | — | S function [DecryptNameIndex](../../output/selected-offsets.rs#L63) | Both |
| 19 | [DecryptNameIndexXorKey1](../../target_offset.txt#L19) | 0xF1A6D750 | B [u_object_layout](../../output/sdk-index.json#L2071162) | — | S function [DecryptNameIndex](../../output/selected-offsets.rs#L63) | Both |
| 20 | [DecryptNameIndexXorKey2](../../target_offset.txt#L20) | 0x48925E3D | B [u_object_layout](../../output/sdk-index.json#L2071162) | — | S function [DecryptNameIndex](../../output/selected-offsets.rs#L63) | Both |
| 21 | [DecryptNameIndexXorKey3](../../target_offset.txt#L21) | 0xFFFF0000 | B [u_object_layout](../../output/sdk-index.json#L2071162) | — | S function [DecryptNameIndex](../../output/selected-offsets.rs#L63) | Both |
| 22 | [DecryptNameIndexRval](../../target_offset.txt#L22) | 0xC | B [u_object_layout](../../output/sdk-index.json#L2071162) | — | S function [DecryptNameIndex](../../output/selected-offsets.rs#L63) | Both |
| 23 | [DecryptNameIndexSval](../../target_offset.txt#L23) | 0x4 | B [u_object_layout](../../output/sdk-index.json#L2071162) | — | S function [DecryptNameIndex](../../output/selected-offsets.rs#L63) | Both |
| 24 | [DecryptNameIndexDval](../../target_offset.txt#L24) | 0x0 | B [u_object_layout](../../output/sdk-index.json#L2071162) | — | S function [DecryptNameIndex](../../output/selected-offsets.rs#L63) | Both |
| 26 | [ViewTarget](../../target_offset.txt#L26) | 0x1070 | E Engine::PlayerCameraManager::ViewTarget | E | — | SDK only |
| 27 | [CameraCacheLocation](../../target_offset.txt#L27) | 0x1780 | S composition: Engine::PlayerCameraManager::*6335449dc4 + Engine::*9d56dd3f63::*46fa0679ed + Engine::*3fa18c2864::Location | S composition | E [CAMERA_CACHE_LOCATION](../../output/selected-offsets.rs#L108) | Both |
| 28 | [CameraCacheRotation](../../target_offset.txt#L28) | 0x179C | S composition: Engine::PlayerCameraManager::*6335449dc4 + Engine::*9d56dd3f63::*46fa0679ed + Engine::*3fa18c2864::Rotation | S composition | E [CAMERA_CACHE_ROTATION](../../output/selected-offsets.rs#L109) | Both |
| 29 | [CameraCacheFOV](../../target_offset.txt#L29) | 0x1790 | S composition: Engine::PlayerCameraManager::*6335449dc4 + Engine::*9d56dd3f63::*46fa0679ed + Engine::*3fa18c2864::FOV | S composition | E [CAMERA_CACHE_FOV](../../output/selected-offsets.rs#L107) | Both |
| 31 | [LastTeamNum](../../target_offset.txt#L31) | 0x1448 | S TslGame::TslCharacter::*9c22d38e92 | S | S [TEAM_ID](../../output/selected-offsets.rs#L97) | Both |
| 32 | [TeamNumber](../../target_offset.txt#L32) | 0x9A8 | E TslGame::TslPlayerStateBase::TeamNumber | E | E [TEAM_NUMBER](../../output/selected-offsets.rs#L96) | Both |
| 34 | [MyHUD](../../target_offset.txt#L34) | 0x4E8 | — | — | — | Missing both |
| 35 | [BlockInputWidgetList](../../target_offset.txt#L35) | 0x5D0 | — | — | — | Missing both |
| 36 | [bShowMouseCursor](../../target_offset.txt#L36) | 0x678 | E Engine::PlayerController::bShowMouseCursor | E | — | SDK only |
| 37 | [ComponentLocation](../../target_offset.txt#L37) | 0x360 | I detector emits `RootComponentTranslation`, but active capture omits it ([detector](../../src/runtime_offsets.rs#L2490), [active path](../../src/live_capture.rs#L752)) | — named field absent; physical composition is SceneComponent 0x350 + FTransform::Translation 0x10 ([SceneComponent](../../output/DUMP/Engine_classes.h#L8230), [FTransform](../../output/DUMP/CoreUObject_struct.h#L614)) | U | Integration gap |
| 38 | [ComponentToWorld](../../target_offset.txt#L38) | 0x350 | I detector emits `ComponentToWorld`, but active capture omits it ([detector](../../src/runtime_offsets.rs#L2475), [active path](../../src/live_capture.rs#L752)) | — named field absent; physical SceneComponent layout is inside reflected padding, and `K2_GetComponentToWorld` is a getter ([layout](../../output/DUMP/Engine_classes.h#L8230), [getter](../../output/DUMP/Engine_classes.h#L8281)) | U | Integration gap |
| 39 | [CharacterState](../../target_offset.txt#L39) | 0x1698 | — | — | — | Missing both |
| 40 | [CharacterName](../../target_offset.txt#L40) | 0x1238 | E TslGame::TslCharacter::CharacterName | E | E [CHARACTER_NAME](../../output/selected-offsets.rs#L98) | Both |
| 41 | [CharacterMovement](../../target_offset.txt#L41) | 0x4A0 | E Engine::Character::CharacterMovement | E | E [CHARACTER_MOVEMENT](../../output/selected-offsets.rs#L118) | Both |
| 42 | [WorldToMap](../../target_offset.txt#L42) | 0x864 | — | — | — | Missing both |
| 43 | [LayoutData](../../target_offset.txt#L43) | 0x40 | E UMG::CanvasPanelSlot::LayoutData | E | — | SDK only |
| 44 | [Offsets](../../target_offset.txt#L44) | 0x0 | E UMG::AnchorData::Offsets | E | — | SDK only |
| 45 | [Alignment](../../target_offset.txt#L45) | 0x20 | E UMG::AnchorData::Alignment | E | — | SDK only |
| 46 | [Visibility](../../target_offset.txt#L46) | 0xA9 | E UMG::Widget::Visibility | E | — | SDK only |
| 47 | [SelectMinimapSizeIndex](../../target_offset.txt#L47) | 0x5C8 | — | — | — | Missing both |
| 48 | [Slot](../../target_offset.txt#L48) | 0x38 | E UMG::Widget::Slot | E | — | SDK only |
| 49 | [WidgetStateMap](../../target_offset.txt#L49) | 0x558 | — | — | — | Missing both |
| 51 | [FeatureRepObject](../../target_offset.txt#L51) | 0xCF0 | — | — | — | Missing both |
| 52 | [SafetyZonePosition](../../target_offset.txt#L52) | 0xB0 | E TslGame::*167a19cac0::SafetyZonePosition | E | — | SDK only |
| 53 | [SafetyZoneRadius](../../target_offset.txt#L53) | 0xBC | E TslGame::*167a19cac0::SafetyZoneRadius | E | — | SDK only |
| 54 | [BlueZoneRadius](../../target_offset.txt#L54) | 0xCC | E TslGame::*167a19cac0::BluezoneRadius | E | — | SDK only |
| 55 | [BlueZonePosition](../../target_offset.txt#L55) | 0xC0 | — | — | — | Missing both |
| 56 | [NumAliveTeams](../../target_offset.txt#L56) | 0x4B8 | E TslGame::TslGameStateBase::NumAliveTeams | E | — | SDK only |
| 58 | [HeaFlag](../../target_offset.txt#L58) | 0x208 | — | — | — | Missing both |
| 59 | [Health1](../../target_offset.txt#L59) | 0xA38 | — | — | — | Missing both |
| 60 | [Health2](../../target_offset.txt#L60) | 0xA3C | — | — | — | Missing both |
| 61 | [Health3](../../target_offset.txt#L61) | 0xA64 | — | — | — | Missing both |
| 62 | [Health4](../../target_offset.txt#L62) | 0xA50 | — | — | — | Missing both |
| 63 | [Health5](../../target_offset.txt#L63) | 0xA65 | — | — | — | Missing both |
| 64 | [Health6](../../target_offset.txt#L64) | 0xA60 | — | — | — | Missing both |
| 65 | [Health_keys0](../../target_offset.txt#L65) | 0xCEC7A590 | — | — | — | Missing both |
| 66 | [Health_keys1](../../target_offset.txt#L66) | 0x9B63B26A | — | — | — | Missing both |
| 67 | [Health_keys2](../../target_offset.txt#L67) | 0xCA150EA5 | — | — | — | Missing both |
| 68 | [Health_keys3](../../target_offset.txt#L68) | 0x6A38488D | — | — | — | Missing both |
| 69 | [Health_keys4](../../target_offset.txt#L69) | 0xA911D0A | — | — | — | Missing both |
| 70 | [Health_keys5](../../target_offset.txt#L70) | 0x23DDA248 | — | — | — | Missing both |
| 71 | [Health_keys6](../../target_offset.txt#L71) | 0x9458DC8 | — | — | — | Missing both |
| 72 | [Health_keys7](../../target_offset.txt#L72) | 0xA521B921 | — | — | — | Missing both |
| 73 | [Health_keys8](../../target_offset.txt#L73) | 0xBA27A58 | — | — | — | Missing both |
| 74 | [Health_keys9](../../target_offset.txt#L74) | 0xB0EF6A87 | — | — | — | Missing both |
| 75 | [Health_keys10](../../target_offset.txt#L75) | 0xE2757FB9 | — | — | — | Missing both |
| 76 | [Health_keys11](../../target_offset.txt#L76) | 0x878ADB16 | — | — | — | Missing both |
| 77 | [Health_keys12](../../target_offset.txt#L77) | 0xBD0AAFD5 | — | — | — | Missing both |
| 78 | [Health_keys13](../../target_offset.txt#L78) | 0x6A938D07 | — | — | — | Missing both |
| 79 | [Health_keys14](../../target_offset.txt#L79) | 0x8D099E38 | — | — | — | Missing both |
| 80 | [Health_keys15](../../target_offset.txt#L80) | 0xEDD82AB0 | — | — | — | Missing both |
| 81 | [GroggyHealth](../../target_offset.txt#L81) | 0x1E8C | — | — | — | Missing both |
| 82 | [BlueBlockerGaugeTotalMax](../../target_offset.txt#L82) | 0x10 | M TslGame::TslCharacter@0x1E8C | M | — | Mismatch |
| 84 | [PlayerArray](../../target_offset.txt#L84) | 0x430 | E Engine::GameStateBase::PlayerArray | E | S [GAMESTATE_PLAYER_ARRAY](../../output/selected-offsets.rs#L84) | Both |
| 85 | [AccountId](../../target_offset.txt#L85) | 0x578 | E TslGame::TslPlayerStateBase::AccountId | E | E [ACCOUNT_ID](../../output/selected-offsets.rs#L95) | Both |
| 86 | [PlayerName](../../target_offset.txt#L86) | 0x430 | E Engine::PlayerState::PlayerName | E | E [PLAYER_NAME](../../output/selected-offsets.rs#L94) | Both |
| 87 | [PlayerStatusType](../../target_offset.txt#L87) | 0x440 | — | — | — | Missing both |
| 88 | [SquadMemberIndex](../../target_offset.txt#L88) | 0x5B4 | E TslGame::TslPlayerStateBase::SquadMemberIndex | E | — | SDK only |
| 89 | [PlayerState](../../target_offset.txt#L89) | 0x438 | E Engine::Pawn::PlayerState | E | E [PLAYER_STATE](../../output/selected-offsets.rs#L93) | Both |
| 90 | [PlayerStatistics](../../target_offset.txt#L90) | 0xA2C | — | — | — | Missing both |
| 91 | [DamageDealtOnEnemy](../../target_offset.txt#L91) | 0x80C | E TslGame::TslPlayerStateBase::DamageDealtOnEnemy | E | — | SDK only |
| 92 | [SpectatedCount](../../target_offset.txt#L92) | 0x121C | S TslGame::TslCharacter::*1eb4cd735f | S | E [SPECTATED_COUNT](../../output/selected-offsets.rs#L100) | Both |
| 93 | [ping](../../target_offset.txt#L93) | 0x448 | E Engine::PlayerState::Ping | E | — | SDK only |
| 94 | [MatchId](../../target_offset.txt#L94) | 0x488 | E TslGame::TslGameStateBase::MatchId | E | — | SDK only |
| 95 | [CapsuleComponent](../../target_offset.txt#L95) | 0x6E8 | E Engine::Character::CapsuleComponent | E | — | SDK only |
| 96 | [CustomTimeDilation](../../target_offset.txt#L96) | 0x198 | E Engine::Actor::CustomTimeDilation | E | — | SDK only |
| 98 | [PartnerLevel](../../target_offset.txt#L98) | 0x4BE | E TslGame::TslPlayerStateBase::PartnerLevel | E | — | SDK only |
| 99 | [SurvivalTier](../../target_offset.txt#L99) | 0xCE8 | M TslGame::WuPubgIdData@0x28 | M | — | Mismatch |
| 100 | [SurvivalLevel](../../target_offset.txt#L100) | 0xCEC | M TslGame::WuPubgIdData@0x2C | M | — | Mismatch |
| 101 | [PubgIdData](../../target_offset.txt#L101) | 0xCE0 | M TslGame::TslPlayerStateBase@0xCC8, TslGame::WuCharacterInfo@0x128, TslGame::*f6fb29885b@0x8 | M | — | Mismatch |
| 103 | [CharacterClanInfo](../../target_offset.txt#L103) | 0x9B0 | — | — | — | Missing both |
| 105 | [EquippedWeapons](../../target_offset.txt#L105) | 0x208 | S TslGame::*fdc37f7e0a::*c39f86b6f7 | S | E [EQUIPPED_WEAPONS](../../output/selected-offsets.rs#L122) | Both |
| 106 | [WeaponProcessor](../../target_offset.txt#L106) | 0xA48 | E TslGame::TslCharacterBase::WeaponProcessor | E | E [WEAPON_PROCESSOR](../../output/selected-offsets.rs#L121) | Both |
| 107 | [CurrentWeaponIndex](../../target_offset.txt#L107) | 0x319 | S composition: TslGame::WeaponProcessorComponent::*1b2cc5427b + TslGame::*1b2cc5427b::*0dcab2c586 | S composition | E [CURRENT_WEAPON_INDEX](../../output/selected-offsets.rs#L123) | Both |
| 108 | [WeaponTrajectoryData](../../target_offset.txt#L108) | 0x1220 | E TslGame::TslWeapon_Trajectory::WeaponTrajectoryData | E | E [WEAPON_TRAJECTORY_DATA](../../output/selected-offsets.rs#L124) | Both |
| 109 | [TrajectoryGravityZ](../../target_offset.txt#L109) | 0x3BC | D trajectory name-pool entry only; runtime capability is deferred and has no detector ([name](../../output/NamesDump.txt#L494492), [profile](../../src/capture_profile.rs#L293)) | — no trajectory declaration; `TslGame::*2a398b1137::GravityScale` is an exact-value wrong-owner collision ([SDK index](../../output/sdk-index.json#L875185), [C++](../../output/DUMP/TslGame_classes.h#L21337)) | U | Deferred gap |
| 110 | [FiringAttachPoint](../../target_offset.txt#L110) | 0x8E0 | S TslGame::TslWeapon::*7f2392564d | S | E [FIRING_ATTACH_POINT](../../output/selected-offsets.rs#L130) | Both |
| 111 | [ScopingAttachPoint](../../target_offset.txt#L111) | 0xB50 | E TslGame::TslWeapon_Gun::ScopingAttachPoint | E | E [SCOPING_ATTACH_POINT](../../output/selected-offsets.rs#L131) | Both |
| 112 | [TrajectoryConfig](../../target_offset.txt#L112) | 0x108 | S TslGame::WeaponTrajectoryData::*d928d0001b | S | E [TRAJECTORY_CONFIG](../../output/selected-offsets.rs#L125) | Both |
| 113 | [BallisticCurve](../../target_offset.txt#L113) | 0x28 | S TslGame::*c25387fb78::*cfe9e38b31 | S | E [BALLISTIC_CURVE](../../output/selected-offsets.rs#L126) | Both |
| 114 | [FloatCurves](../../target_offset.txt#L114) | 0x38 | S Engine::*0e108fdbdd::*a289dc7667 | S | E [FLOAT_CURVES](../../output/selected-offsets.rs#L127) | Both |
| 115 | [Mesh3P](../../target_offset.txt#L115) | 0x820 | S TslGame::TslWeapon::*a1810e71ce | S | S [MESH_3P_WEAPON](../../output/selected-offsets.rs#L129) | Both |
| 117 | [Keys](../../target_offset.txt#L117) | 0x60 | E Engine::RichCurve::Keys | E | E [KEYS](../../output/selected-offsets.rs#L128) | Both |
| 119 | [AttachedStaticComponentMap](../../target_offset.txt#L119) | 0x1508 | — | — | — | Missing both |
| 121 | [WeaponConfig_WeaponClass](../../target_offset.txt#L121) | 0x72D | S composition: TslGame::TslWeapon::WeaponConfig + TslGame::*43f471a853::*f48ff329e1 | S composition | E [WEAPON_CONFIG_WEAPON_CLASS](../../output/selected-offsets.rs#L132) | Both |
| 122 | [ElapsedCookingTime](../../target_offset.txt#L122) | 0xB30 | — | — | — | Missing both |
| 124 | [PlayerInput](../../target_offset.txt#L124) | 0x568 | E Engine::PlayerController::PlayerInput | E | — | SDK only |
| 125 | [InputAxisProperties](../../target_offset.txt#L125) | 0x138 | — | — | — | Missing both |
| 127 | [LastUpdateVelocity](../../target_offset.txt#L127) | 0x3E0 | — | — | — | Missing both |
| 128 | [Mesh](../../target_offset.txt#L128) | 0x480 | ? Engine::Character, PhysXVehicles::WheeledVehicle | ? | E [MESH](../../output/selected-offsets.rs#L116) | Both |
| 130 | [RootComponent](../../target_offset.txt#L130) | 0x358 | E Engine::Actor::RootComponent | E | E [ROOT_COMPONENT](../../output/selected-offsets.rs#L114) | Both |
| 131 | [StaticMesh](../../target_offset.txt#L131) | 0xAE8 | E Engine::StaticMeshComponent::StaticMesh | E | — | SDK only |
| 132 | [Eyes](../../target_offset.txt#L132) | 0x75C | — | — | — | Missing both |
| 133 | [bAlwaysCreatePhysicsState](../../target_offset.txt#L133) | 0x488 | E Engine::PrimitiveComponent::bAlwaysCreatePhysicsState | E | — | SDK only |
| 135 | [VehicleMovement](../../target_offset.txt#L135) | 0x488 | E PhysXVehicles::WheeledVehicle::VehicleMovement | E | — | SDK only |
| 136 | [VehicleRiderComponent](../../target_offset.txt#L136) | 0x2110 | E TslGame::TslCharacter::VehicleRiderComponent | E | E [VEHICLE_RIDER_COMPONENT](../../output/selected-offsets.rs#L135) | Both |
| 137 | [ReplicatedMovement](../../target_offset.txt#L137) | 0x70 | E Engine::Actor::ReplicatedMovement | E | E [REPLICATED_MOVEMENT](../../output/selected-offsets.rs#L138) | Both |
| 138 | [LastVehiclePawn](../../target_offset.txt#L138) | 0x270 | S TslGame::VehicleRiderComponent::*5f4e4bb905 | S | E [LAST_VEHICLE_PAWN](../../output/selected-offsets.rs#L136) | Both |
| 139 | [SeatIndex](../../target_offset.txt#L139) | 0x230 | E TslGame::VehicleRiderComponent::SeatIndex | E | E [SEAT_INDEX](../../output/selected-offsets.rs#L137) | Both |
| 141 | [Wheels](../../target_offset.txt#L141) | 0x328 | E PhysXVehicles::WheeledVehicleMovementComponent::Wheels | E | — | SDK only |
| 142 | [WheelLocation](../../target_offset.txt#L142) | 0x100 | — | — | — | Missing both |
| 143 | [DampingRate](../../target_offset.txt#L143) | 0x54 | — | — | — | Missing both |
| 144 | [ShapeRadius](../../target_offset.txt#L144) | 0x48 | — | — | — | Missing both |
| 146 | [DroppedItemGroup](../../target_offset.txt#L146) | 0xF8 | — | — | — | Missing both |
| 147 | [ItemPackageItems](../../target_offset.txt#L147) | 0x598 | — | — | — | Missing both |
| 148 | [DroppedItemGroupUItem](../../target_offset.txt#L148) | 0x870 | — | — | — | Missing both |
| 150 | [AttachedItems](../../target_offset.txt#L150) | 0x878 | E TslGame::TslWeapon::AttachedItems | E | — | SDK only |
| 151 | [WeaponAttachmentData](../../target_offset.txt#L151) | 0x128 | M TslGame::*a5fcd2c01c@0x260 | M | — | Mismatch |
| 152 | [ItemTable](../../target_offset.txt#L152) | 0xB0 | — | — | — | Missing both |
| 153 | [ItemID](../../target_offset.txt#L153) | 0x240 | E TslGame::*7c946aadc5::ItemID | E | — | SDK only |
| 154 | [DroppedItem](../../target_offset.txt#L154) | 0x478 | M TslGame::DeployedItem@0x440 | M | — | Mismatch |
| 156 | [AnimScriptInstance](../../target_offset.txt#L156) | 0xE30 | E Engine::SkeletalMeshComponent::AnimScriptInstance | E | E [ANIM_SCRIPT_INSTANCE](../../output/selected-offsets.rs#L117) | Both |
| 157 | [PreEvalPawnState](../../target_offset.txt#L157) | 0x638 | E TslGame::TslAnimInstance::PreEvalPawnState | E | — | SDK only |
| 159 | [bIsInVehicle_CP](../../target_offset.txt#L159) | 0x63C | M TslGame::*0c22d61e17@0x430, TslGame::*2961dc7c13@0x42D, TslGame::*8b0fe73618@0x4ED | M | — | Mismatch |
| 160 | [bIsParachuting_CP](../../target_offset.txt#L160) | 0x92E | E TslGame::TslAnimInstance::bIsParachuting_CP | E | — | SDK only |
| 161 | [bIsFreefalling_CP](../../target_offset.txt#L161) | 0x92D | E TslGame::TslAnimInstance::bIsFreefalling_CP | E | — | SDK only |
| 162 | [bEmergencyPickup_Flying_CP](../../target_offset.txt#L162) | 0x92F | E TslGame::TslAnimInstance::bEmergencyPickup_Flying_CP | E | — | SDK only |
| 163 | [bIsReviving_CP](../../target_offset.txt#L163) | 0x932 | E TslGame::TslAnimInstance::bIsReviving_CP | E | — | SDK only |
| 164 | [bIsSwimming_CP](../../target_offset.txt#L164) | 0x935 | E TslGame::TslAnimInstance::bIsSwimming_CP | E | — | SDK only |
| 166 | [VTable](../../target_offset.txt#L166) | 0xA68 | — | — | — | Missing both |
| 167 | [bIsDBNO_CP](../../target_offset.txt#L167) | 0x931 | E TslGame::TslAnimInstance::bIsDBNO_CP | E | — | SDK only |
| 168 | [bIsDBNO0](../../target_offset.txt#L168) | 0x353A | — | — | — | Missing both |
| 169 | [bIsDBNO1](../../target_offset.txt#L169) | 0x3538 | — | — | — | Missing both |
| 170 | [bIsDBNO2](../../target_offset.txt#L170) | 0x3539 | — | — | — | Missing both |
| 171 | [bIsScoping_CP](../../target_offset.txt#L171) | 0x85D | E TslGame::TslAnimInstance::bIsScoping_CP | E | — | SDK only |
| 172 | [bIsPreparingThrow_CP](../../target_offset.txt#L172) | 0x540 | E TslGame::TslAnimInstanceBase::bIsPreparingThrow_CP | E | — | SDK only |
| 173 | [bIsThrowing_CP](../../target_offset.txt#L173) | 0x938 | E TslGame::TslAnimInstance::bIsThrowing_CP | E | — | SDK only |
| 174 | [bIsFlashed_CP](../../target_offset.txt#L174) | 0x63F | E TslGame::TslAnimInstance::bIsFlashed_CP | E | — | SDK only |
| 175 | [bIsReloading_CP](../../target_offset.txt#L175) | 0x73D | E TslGame::TslAnimInstance::bIsReloading_CP | E | — | SDK only |
| 176 | [RecoilADSRotation_CP](../../target_offset.txt#L176) | 0x824 | — | — | — | Missing both |
| 177 | [ControlRotation_CP](../../target_offset.txt#L177) | 0x654 | E TslGame::TslAnimInstance::ControlRotation_CP | E | — | SDK only |
| 178 | [LeanLeftAlpha_CP](../../target_offset.txt#L178) | 0x69C | E TslGame::TslAnimInstance::LeanLeftAlpha_CP | E | — | SDK only |
| 179 | [LeanRightAlpha_CP](../../target_offset.txt#L179) | 0x6A0 | E TslGame::TslAnimInstance::LeanRightAlpha_CP | E | — | SDK only |
| 180 | [CurrentAmmoData](../../target_offset.txt#L180) | 0xCA8 | — | — | — | Missing both |
| 182 | [StaticSockets](../../target_offset.txt#L182) | 0xC8 | — | — | — | Missing both |
| 183 | [StaticSocketName](../../target_offset.txt#L183) | 0x30 | — | — | — | Missing both |
| 184 | [StaticRelativeScale](../../target_offset.txt#L184) | 0x50 | — | — | — | Missing both |
| 185 | [StaticRelativeLocation](../../target_offset.txt#L185) | 0x38 | — | — | — | Missing both |
| 186 | [StaticRelativeRotation](../../target_offset.txt#L186) | 0x44 | — | — | — | Missing both |
| 188 | [InputYawScale](../../target_offset.txt#L188) | 0x66C | E Engine::PlayerController::InputYawScale | E | — | SDK only |
| 190 | [AimOffsets](../../target_offset.txt#L190) | 0x1C78 | E TslGame::TslCharacter::AimOffsets | E | — | SDK only |
| 192 | [AntiCheatCharacterSyncManager](../../target_offset.txt#L192) | 0x1168 | — | — | — | Missing both |
| 194 | [TimeSeconds](../../target_offset.txt#L194) | 0x954 | M EngineMessages::*5bce242fec@0x10, SessionMessages::*0f173e9e3c@0x28, TslGameMode::ModLogData@0x0 | M | — | Mismatch |
| 195 | [TimeTillExplosion](../../target_offset.txt#L195) | 0x844 | E TslGame::TslProjectile::TimeTillExplosion | E | — | SDK only |
| 196 | [ExplodeState](../../target_offset.txt#L196) | 0x648 | — | — | — | Missing both |
| 197 | [TrainingMapGrid](../../target_offset.txt#L197) | 0x5E0 | E TslGameMode::TslTrainingWorldMapWidget::TrainingMapGrid | E | — | SDK only |
| 198 | [RecentlyRendered](../../target_offset.txt#L198) | 0xBD8 | — | — | — | Missing both |
| 199 | [MortarRotation](../../target_offset.txt#L199) | 0x540 | — | — | — | Missing both |
| 200 | [MortarEntity](../../target_offset.txt#L200) | 0xA8 | — | — | — | Missing both |
| 202 | [MapGrid_Map](../../target_offset.txt#L202) | 0x4A8 | — | — | — | Missing both |
| 203 | [Gender](../../target_offset.txt#L203) | 0xB58 | E TslGame::MutableCharacter::Gender | E | E [GENDER](../../output/selected-offsets.rs#L99) | Both |
| 205 | [MouseX](../../target_offset.txt#L205) | 0x5016 | — | — | — | Missing both |
| 206 | [MouseY](../../target_offset.txt#L206) | 0x5017 | — | — | — | Missing both |
| 208 | [LineTraceSingle](../../target_offset.txt#L208) | 0xCBED628 | — | — | — | Missing both |
| 209 | [HOOK](../../target_offset.txt#L209) | 0x117F9B58 | M TslGame::*ec1ba0a663@0x0 | M | — | Mismatch |
| 210 | [HOOK_TWO](../../target_offset.txt#L210) | 0xCEDB7E4 | — | — | — | Missing both |
| 212 | [InventoryFacade](../../target_offset.txt#L212) | 0x1F00 | E TslGame::TslCharacter::InventoryFacade | E | — | SDK only |
| 213 | [Inventory](../../target_offset.txt#L213) | 0xB0 | M TslGame::InventoryFacade@0x448, TslGame::TslItemDragWidget@0x508, TslGameUI::TslBackpackIconWidget@0x4A0 | M | — | Mismatch |
| 214 | [InventoryItems](../../target_offset.txt#L214) | 0x6A8 | M TslGame::*3a96ec6396@0x0 | M | — | Mismatch |
| 215 | [InventoryItemCount](../../target_offset.txt#L215) | 0x6B0 | — | — | — | Missing both |
| 216 | [InventoryItemTagItemCount](../../target_offset.txt#L216) | 0x40 | — | — | — | Missing both |
| 218 | [Equipment](../../target_offset.txt#L218) | 0x430 | E TslGame::InventoryFacade::Equipment | E | — | SDK only |
| 219 | [ItemsArray](../../target_offset.txt#L219) | 0x588 | — | — | — | Missing both |
| 220 | [Durability](../../target_offset.txt#L220) | 0x1E4 | E TslGame::*a811edd5e5::Durability | E | — | SDK only |
| 221 | [Durabilitymax](../../target_offset.txt#L221) | 0x1E0 | M TslGame::*8b27845427@0x26C | M | — | Mismatch |
| 223 | [VehicleCommonComponent](../../target_offset.txt#L223) | 0xB50 | E TslGame::TslWheeledVehicle::VehicleCommonComponent | E | — | SDK only |
| 224 | [FloatingVehicleCommonComponent](../../target_offset.txt#L224) | 0x4F8 | — | — | — | Missing both |
| 225 | [VehicleFuel](../../target_offset.txt#L225) | 0x2E0 | — | — | — | Missing both |
| 226 | [VehicleFuelMax](../../target_offset.txt#L226) | 0x2E4 | — | — | — | Missing both |
| 227 | [VehicleHealth](../../target_offset.txt#L227) | 0x2D8 | M TslGameMode::VehicleSpawnModData@0x24 | M | — | Mismatch |
| 228 | [VehicleHealthMax](../../target_offset.txt#L228) | 0x2DC | — | — | — | Missing both |
| 230 | [PhysxSDK](../../target_offset.txt#L230) | 0x118AAF48 | — | — | — | Missing both |
| 231 | [PhysicsScene](../../target_offset.txt#L231) | 0x368 | — | — | — | Missing both |
| 232 | [mPhysXScene](../../target_offset.txt#L232) | 0xD0 | — | — | — | Missing both |
| 233 | [rigid_dynamics](../../target_offset.txt#L233) | 0x3B98 | — | — | — | Missing both |
| 234 | [Unreal_Engine](../../target_offset.txt#L234) | 0x11DF6510 | — | — | — | Missing both |
| 236 | [CurrentMinimapViewScale1D](../../target_offset.txt#L236) | 0x4A4 | — | — | — | Missing both |
| 237 | [LastMinimapPos](../../target_offset.txt#L237) | 0x4B8 | — | — | — | Missing both |
| 238 | [Minimap](../../target_offset.txt#L238) | 0x2D8 | — | — | — | Missing both |
| 239 | [GlobalAnimRateScale](../../target_offset.txt#L239) | 0xED8 | E Engine::SkeletalMeshComponent::GlobalAnimRateScale | E | — | SDK only |
| 240 | [LastDamage](../../target_offset.txt#L240) | 0x1B60 | — | — | — | Missing both |
| 241 | [RecoilValueVector](../../target_offset.txt#L241) | 0x1134 | — | — | — | Missing both |
| 242 | [VerticalRecovery](../../target_offset.txt#L242) | 0x1168 | — | — | — | Missing both |

## Missing from both: 86 proved absences

These names/values have neither a proved SDK authority identity nor a selected item. “Absent” is evidence-scoped; it does not prove that no opaque or unreflected runtime field could ever correspond.

- MyHUD, BlockInputWidgetList, CharacterState, WorldToMap, SelectMinimapSizeIndex, WidgetStateMap, FeatureRepObject, BlueZonePosition, HeaFlag, Health1, Health2, Health3, Health4, Health5, Health6, Health_keys0, Health_keys1, Health_keys2
- Health_keys3, Health_keys4, Health_keys5, Health_keys6, Health_keys7, Health_keys8, Health_keys9, Health_keys10, Health_keys11, Health_keys12, Health_keys13, Health_keys14, Health_keys15, GroggyHealth, PlayerStatusType, PlayerStatistics, CharacterClanInfo, AttachedStaticComponentMap
- ElapsedCookingTime, InputAxisProperties, LastUpdateVelocity, Eyes, WheelLocation, DampingRate, ShapeRadius, DroppedItemGroup, ItemPackageItems, DroppedItemGroupUItem, ItemTable, VTable, bIsDBNO0, bIsDBNO1, bIsDBNO2, RecoilADSRotation_CP, CurrentAmmoData, StaticSockets
- StaticSocketName, StaticRelativeScale, StaticRelativeLocation, StaticRelativeRotation, AntiCheatCharacterSyncManager, ExplodeState, RecentlyRendered, MortarRotation, MortarEntity, MapGrid_Map, MouseX, MouseY, LineTraceSingle, HOOK_TWO, InventoryItemCount, InventoryItemTagItemCount, ItemsArray, FloatingVehicleCommonComponent
- VehicleFuel, VehicleFuelMax, VehicleHealthMax, PhysxSDK, PhysicsScene, mPhysXScene, rigid_dynamics, Unreal_Engine, CurrentMinimapViewScale1D, LastMinimapPos, Minimap, LastDamage, RecoilValueVector, VerticalRecovery

## One-sided and non-binary gaps

### SDK authority exists, selected item absent (49)

- ViewTarget, bShowMouseCursor, LayoutData, Offsets, Alignment, Visibility, Slot, SafetyZonePosition, SafetyZoneRadius, BlueZoneRadius, NumAliveTeams, SquadMemberIndex, DamageDealtOnEnemy, ping, MatchId, CapsuleComponent, CustomTimeDilation, PartnerLevel
- PlayerInput, StaticMesh, bAlwaysCreatePhysicsState, VehicleMovement, Wheels, AttachedItems, ItemID, PreEvalPawnState, bIsParachuting_CP, bIsFreefalling_CP, bEmergencyPickup_Flying_CP, bIsReviving_CP, bIsSwimming_CP, bIsDBNO_CP, bIsScoping_CP, bIsPreparingThrow_CP, bIsThrowing_CP, bIsFlashed_CP
- bIsReloading_CP, ControlRotation_CP, LeanLeftAlpha_CP, LeanRightAlpha_CP, InputYawScale, AimOffsets, TimeTillExplosion, TrainingMapGrid, InventoryFacade, Equipment, Durability, VehicleCommonComponent, GlobalAnimRateScale

### SDK spelling exists, target value/identity does not agree (14)

- [GameState](../../target_offset.txt#L11) 0x3E0: Engine::GameModeBase@0x480, Engine::LevelCollection@0x8, TslGame::TslAnimInstance@0xAE8
- [BlueBlockerGaugeTotalMax](../../target_offset.txt#L82) 0x10: TslGame::TslCharacter@0x1E8C
- [SurvivalTier](../../target_offset.txt#L99) 0xCE8: TslGame::WuPubgIdData@0x28
- [SurvivalLevel](../../target_offset.txt#L100) 0xCEC: TslGame::WuPubgIdData@0x2C
- [PubgIdData](../../target_offset.txt#L101) 0xCE0: TslGame::TslPlayerStateBase@0xCC8, TslGame::WuCharacterInfo@0x128, TslGame::*f6fb29885b@0x8
- [WeaponAttachmentData](../../target_offset.txt#L151) 0x128: TslGame::*a5fcd2c01c@0x260
- [DroppedItem](../../target_offset.txt#L154) 0x478: TslGame::DeployedItem@0x440
- [bIsInVehicle_CP](../../target_offset.txt#L159) 0x63C: TslGame::*0c22d61e17@0x430, TslGame::*2961dc7c13@0x42D, TslGame::*8b0fe73618@0x4ED
- [TimeSeconds](../../target_offset.txt#L194) 0x954: EngineMessages::*5bce242fec@0x10, SessionMessages::*0f173e9e3c@0x28, TslGameMode::ModLogData@0x0
- [HOOK](../../target_offset.txt#L209) 0x117F9B58: TslGame::*ec1ba0a663@0x0
- [Inventory](../../target_offset.txt#L213) 0xB0: TslGame::InventoryFacade@0x448, TslGame::TslItemDragWidget@0x508, TslGameUI::TslBackpackIconWidget@0x4A0
- [InventoryItems](../../target_offset.txt#L214) 0x6A8: TslGame::*3a96ec6396@0x0
- [Durabilitymax](../../target_offset.txt#L221) 0x1E0: TslGame::*8b27845427@0x26C
- [VehicleHealth](../../target_offset.txt#L227) 0x2D8: TslGameMode::VehicleSpawnModData@0x24

These are not SDK matches. The target file lacks owners and type identities, so an unrelated declaration with the same spelling cannot authorize the target.

### Runtime authority gaps in the audited capture (4)

- ActorsForGC is a genuine captured missing outcome: the current SDK index records 24 examined, zero viable, and zero accepted; it did not survive the ownership and bounded-array predicates ([sdk-index](../../output/sdk-index.json#L2071707)).
- ComponentToWorld and ComponentLocation were integration gaps, not absent SDK concepts. The component-transform detector emits typed `ComponentToWorld` and `RootComponentTranslation` records from one accepted transform layout ([runtime detector](../../src/runtime_offsets.rs#L2470)). The audited capture path had not invoked it. The follow-up implementation now wires that detector into eager `LiveRuntimeCapture`; only a fresh live capture is needed to replace the old omissions in checked-in output.
- At the raw C++ layer, SceneComponent 0x350 lies inside `pad_34D[0x33]`, so reflection cannot render it as a named field. ComponentLocation 0x360 is the physical composition 0x350 + `FTransform::Translation` 0x10 ([SceneComponent layout](../../output/DUMP/Engine_classes.h#L8230), [FTransform layout](../../output/DUMP/CoreUObject_struct.h#L614)). The reflected `K2_GetComponentToWorld` function corroborates the concept but does not authorize a member offset ([getter](../../output/DUMP/Engine_classes.h#L8281)). These native offsets belong in the SDK index through semantic runtime discovery rather than as fabricated reflected C++ properties.
- TrajectoryGravityZ is a different gap. `TrajectoryGravityZ` exists in NamesDump ([name pool](../../output/NamesDump.txt#L494492)), but not as a property in ObjectsDump or the SDK declaration index. There is a reflected `TslGame::*2a398b1137::GravityScale` at the same numeric offset 0x3BC; its owner is a `UAnimInstance` subclass and its neighbors are `DragScale`, `RBBlendInTime`, `RigidBodyForce`, and charm-attachment fields ([SDK index](../../output/sdk-index.json#L875185), [C++ layout](../../output/DUMP/TslGame_classes.h#L21337)). That identity is not a weapon-trajectory declaration, so the repository's no-numeric-coincidence rule rejects it. The current code declares TrajectoryGravityZ as a deferred optional capability ([capture profile](../../src/capture_profile.rs#L293)) and contains no semantic detector for it. Therefore 0x3BC is not yet SDK-authorized; adding it requires a detector or an exact trajectory-owned declaration identity, not name-pool presence or an unrelated same-value field.

### Intentionally excluded (1)

GNamesPtr = 0 is not required. It uses a different semantic from this repository's typed GNAMES root recipe, so the audit does not treat its absence from the SDK or selected output as a gap. The catalog's GNAMES root operations remain documented only as the repository's own representation ([selected provenance](../../output/selected-offsets-provenance.json#L168), [Rust artifact](../../output/selected-offsets.rs#L46)).

### Selected-only at the C++ header layer (17)

XenuineDecrypt, UWorld, GNames, ChunkSize, GObjects, Actors, GameInstance, LocalPlayer, PlayerController, ObjID, DecryptNameIndexRor, DecryptNameIndexXorKey1, DecryptNameIndexXorKey2, DecryptNameIndexXorKey3, DecryptNameIndexRval, DecryptNameIndexSval, DecryptNameIndexDval

These are not authority gaps: they are bootstrap records, runtime discoveries, or decoder-program components that selected-offsets.rs legitimately emits while raw/canonical reflected SDK headers do not. The runtime SDK companion explicitly keeps native runtime fields separate from reflected Engine_classes.h ([runtime SDK companion](../../output/selected-offsets-runtime-sdk.h#L5)).

## Important semantic refinements

- GNames 0x12082EB0 is the inner checkpoint GNAMES_INNER_STORAGE, while GNAMES itself is a typed root recipe whose storage RVA is 0x12082ED0 ([selected Rust](../../output/selected-offsets.rs#L52)).
- Actors 0x160 is the ACTOR_CONTAINER edge; ACTORS_ARRAY is a separate 0x0 field inside that native container ([selected Rust](../../output/selected-offsets.rs#L80)).
- LocalPlayer 0x50 maps to the LOCAL_PLAYERS array-field compatibility view, not a singular UObject member ([selected provenance](../../output/selected-offsets-provenance.json#L200)).
- LastTeamNum maps to TEAM_ID, whose exact source is opaque TslGame::TslCharacter::*9c22d38e92 at 0x1448 ([selected Rust](../../output/selected-offsets.rs#L97), [raw SDK](../../output/DUMP/TslGame_classes.h#L2960)).
- Mesh3P maps to MESH_3P_WEAPON ([selected provenance](../../output/selected-offsets-provenance.json#L346)).
- The seven DecryptNameIndex component constants are present semantically as the generated DecryptNameIndex function and as the SDK index UObject-layout decoder program, not as seven standalone selected constants ([selected Rust](../../output/selected-offsets.rs#L60), [SDK index](../../output/sdk-index.json#L2071162)).
- CameraCacheLocation, CameraCacheRotation, CameraCacheFOV, CurrentWeaponIndex, and WeaponConfig_WeaponClass are deterministic sums of exact reflected path components, not standalone reflected fields; the Rust comments preserve each path ([selected Rust](../../output/selected-offsets.rs#L107)).

## Limitations

- target_offset.txt supplies only a symbol and number: no package, owner kind/name, property type, provenance, capture ID, or build identity. Therefore 86 “missing both” results mean no provable current match, not a proof of runtime nonexistence.
- The comparison is build-specific to the checked-in/generated v2607.1.1.103 artifacts. The target file itself has no build marker and is currently untracked.
- selected-offsets.rs is consumer-request-scoped. Absence there does not mean a current SDK declaration is undiscoverable; the 49 SDK-only rows demonstrate that boundary.
- A spelling match at another offset, or a value match under an unrelated owner, is intentionally not accepted. Fourteen such cases are reported separately.
- Opaque raw SDK members were accepted only where canonical overlay or selected provenance supplied the exact identity/path. No alias was guessed from a familiar name or numeric coincidence.
- ComponentLocation is recorded as the target file's compatibility name for the repository's `RootComponentTranslation` runtime record. That mapping follows the user-specified semantic and the checked physical composition 0x350 + 0x10; it is not presented as a reflected property name.
