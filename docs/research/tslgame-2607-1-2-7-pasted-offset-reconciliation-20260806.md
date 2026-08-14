# TslGame v2607.1.2.7 pasted-offset reconciliation

Date: 2026-08-06

## Question

For every concept in the supplied C++ `Offset` namespace, determine whether
the current v2607.1.2.7 artifact already provides an authoritative selected
output, proves only a differently-owned/type-qualified declaration, or provides
no authority for a manifest addition.

## Scope and decision rule

This is a source-only reconciliation.  It uses the current semantic artifact
set, whose SDK index identifies v2607.1.2.7 / timestamp `0x6A705790` / image
size `0x19C66000` ([index](../../output/2607.1.2.7/sdk-index.json#L1-L14)), the
manifest, generator, and generated catalog.  It does **not** attach to a
process or promote a number merely because it appears in the paste.

The semantic route accepts only current-invocation bootstrap, exact GObjects
reflection, or runtime-semantic evidence; persisted values and CE/Ghidra
observations are not production authority ([normative policy](../CONTEXT.md#L47-L84),
[ADR 0009](../adr/0009-runtime-semantic-offset-authority.md#L42-L82)).  A YAML
reflection entry is an exact declaration path or a constrained semantic alias,
not an arbitrary number ([selector types](../../src/offset_generator.rs#L552-L590));
each exact step must name package, owner kind, owner, and property
([validation](../../src/offset_generator.rs#L1143-L1158)).  ADR 0014's
build-pinned SDK exception explicitly does not authorize runtime-offset or
manifest generation ([ADR 0014](../adr/0014-build-pinned-default-sdk-capture.md#L37-L81)).

**Decision:** retain the existing canonical selections and add only the two
owner-qualified, exact reflected member offsets authorized by the requested
fail-closed scope: `CAPSULE_COMPONENT` and `INVENTORY`.  The first remains an
encrypted-pointer member boundary, not a raw-pointer traversal. Do not insert
the pasted identifiers or values that are absent, different, a container
internal, a module/code coordinate, or missing a pointer/semantic proof.

## Already accepted: use the canonical generated output

The following requested concepts are already covered.  The pasted spelling is
not a request to duplicate the selector: consume the canonical output shown
instead.  The generated catalog gives its authority on every item, while the
manifest contains the corresponding exact paths/consumer mappings
([catalog core and world](../../output/2607.1.2.7/selected-offsets.rs#L256-L420),
[manifest reflection selectors](../../offset-selections.yaml#L10-L1004),
[consumer contract](../../src/offset_generator.rs#L170-L470)).

| Pasted concept(s) | Canonical v2607.1.2.7 output | Classification |
|---|---|---|
| `XenuineDecrypt`, `UWorld`, `ChunkSize`, `GObjects` | `XENUINE_DECRYPT`, `UWORLD`, `CHUNK_SIZE`, `GOBJECTS_ARRAY_STORAGE` | Accepted core storage/registry facts. `GOBJECTS` is a recipe; the pasted RVA is its array-storage projection. |
| `GNames`, `GNamesPtr` | `GNAMES_INNER_STORAGE`, `GNAMES_PTR_READ` (within `GNAMES`) | Accepted compatibility projections. `0x1202A4B0` is the inner checkpoint, not the `GNAMES` root recipe's storage `0x1202A4D0`; `0x0` is the chunks-pointer member read. |
| `ObjID` | `OBJECT_ID` | Accepted bootstrap layout fact. The individual `DecryptNameIndex*` fields are addressed separately below. |
| `CurrentLevel`, `Actors`, `GameInstance`, `LocalPlayer`, `PlayerController` | `CURRENT_LEVEL`, `ACTOR_CONTAINER` + `ACTORS_ARRAY`, `GAME_INSTANCE`, `LOCAL_PLAYERS`, `PLAYER_CONTROLLER` | Accepted world/player traversal outputs; actor and local-player values are typed recipes/projections, not free-standing pointer claims. |
| `AcknowledgedPawn`, `PlayerCameraManager`, `ViewTarget`, `CameraCacheLocation`, `CameraCacheRotation`, `CameraCacheFOV` | `ACKNOWLEDGED_PAWN`, `PLAYER_CAMERA_MANAGER`, `VIEW_TARGET`, `CAMERA_CACHE_LOCATION`, `CAMERA_CACHE_ROTATION`, `CAMERA_CACHE_FOV` | Accepted reflected properties and checked inline compositions ([catalog](../../output/2607.1.2.7/selected-offsets.rs#L517-L564)). |
| `LastTeamNum`, `TeamNumber` | `TEAM_ID`, `TEAM_NUMBER` | Accepted values with a corrected canonical name for the former ([catalog](../../output/2607.1.2.7/selected-offsets.rs#L521-L538)). |
| `MyHUD`, `BlockInputWidgetList`, `bShowMouseCursor`, `CharacterState`, `CharacterName`, `CharacterMovement` | `MY_HUD`, `BLOCK_INPUT_WIDGET_LIST`, `B_SHOW_MOUSE_CURSOR`, `CHARACTER_STATE`, `CHARACTER_NAME`, `CHARACTER_MOVEMENT` | Accepted exact selections ([player/actor output](../../output/2607.1.2.7/selected-offsets.rs#L526-L536), [HUD/actor output](../../output/2607.1.2.7/selected-offsets.rs#L629-L636)). |
| `ComponentToWorld`, `ComponentLocation` | `COMPONENT_TO_WORLD`, `ACTOR_ROOT_COMPONENT_POSITION` | Accepted runtime-semantic `NativeOffset`s. `ComponentLocation` is the checked transform-plus-translation composition, **not** a new reflected field ([recipe/output](../../output/2607.1.2.7/selected-offsets.rs#L585-L631); [unique acceptance](../../output/2607.1.2.7/selected-offsets-discovery-report.json#L1415-L1437)). |
| `LayoutData`, `Offsets`, `Alignment`, `Visibility`, `Slot`, `FeatureRepObject`, `SafetyZonePosition`, `SafetyZoneRadius`, `BlueZonePosition`, `BlueZoneRadius`, `NumAliveTeams` | `LAYOUT_DATA`, `OFFSETS`, `ALIGNMENT`, `VISIBILITY`, `SLOT`, `FEATURE_REP_OBJECT`, `SAFETY_ZONE_POSITION`, `SAFETY_ZONE_RADIUS`, `BLUE_ZONE_POSITION`, `BLUE_ZONE_RADIUS`, `NUM_ALIVE_TEAMS` | Accepted UI/world properties ([catalog](../../output/2607.1.2.7/selected-offsets.rs#L413-L419), [catalog](../../output/2607.1.2.7/selected-offsets.rs#L704-L711)). |
| `PlayerArray`, `AccountId`, `PlayerName`, `SquadMemberIndex`, `PlayerState`, `PlayerStatistics`, `DamageDealtOnEnemy`, `SpectatedCount`, `ping`, `MatchId`, `CustomTimeDilation` | `GAMESTATE_PLAYER_ARRAY`, `ACCOUNT_ID`, `PLAYER_NAME`, `SQUAD_MEMBER_INDEX`, `PLAYER_STATE`, `PLAYER_STATISTICS`, `DAMAGE_DEALT_ON_ENEMY`, `SPECTATED_COUNT`, `PING`, `MATCH_ID`, `CUSTOM_TIME_DILATION` | Accepted exact selections. `PLAYER_STATISTICS` is the owner-qualified opaque record at `TslPlayerStateBase + 0x934`, supported by the matching replication callback; it does not give semantics to the record's two opaque fields ([current ownership audit](tslgame-2607-1-2-7-health-player-statistics-audit-20260806.md#L52-L66)). |
| `PartnerLevel`, `CharacterClanInfo`, `PlayerInput`, `InputYawScale`, `Mesh`, `RootComponent`, `StaticMesh`, `bAlwaysCreatePhysicsState` | `PARTNER_LEVEL`, `CHARACTER_CLAN_INFO`, `PLAYER_INPUT`, `INPUT_YAW_SCALE`, `MESH`, `ROOT_COMPONENT`, `STATIC_MESH`, `B_ALWAYS_CREATE_PHYSICS_STATE` | Accepted exact selections ([catalog](../../output/2607.1.2.7/selected-offsets.rs#L535-L538), [catalog](../../output/2607.1.2.7/selected-offsets.rs#L629-L636), [catalog](../../output/2607.1.2.7/selected-offsets.rs#L714-L730)). |
| `EquippedWeapons`, `WeaponProcessor`, `CurrentWeaponIndex`, `WeaponTrajectoryData`, `FiringAttachPoint`, `ScopingAttachPoint`, `TrajectoryConfig`, `BallisticCurve`, `FloatCurves`, `Mesh3P`, `Keys`, `AttachedItems`, `WeaponConfig_WeaponClass` | `EQUIPPED_WEAPONS`, `WEAPON_PROCESSOR`, `CURRENT_WEAPON_INDEX`, `WEAPON_TRAJECTORY_DATA`, `FIRING_ATTACH_POINT`, `SCOPING_ATTACH_POINT`, `TRAJECTORY_CONFIG`, `BALLISTIC_CURVE`, `FLOAT_CURVES`, `MESH_3P_WEAPON`, `KEYS`, `ATTACHED_ITEMS`, `WEAPON_CONFIG_WEAPON_CLASS` | Accepted weapon properties/compositions ([catalog](../../output/2607.1.2.7/selected-offsets.rs#L639-L662)). |
| `VehicleMovement`, `VehicleRiderComponent`, `ReplicatedMovement`, `LastVehiclePawn`, `SeatIndex`, `Wheels`, `WheelLocation` | `VEHICLE_MOVEMENT`, `VEHICLE_RIDER_COMPONENT`, `REPLICATED_MOVEMENT`, `LAST_VEHICLE_PAWN`, `SEAT_INDEX`, `WHEELS`, `WHEEL_LOCATION` | Accepted vehicle properties/composition ([catalog](../../output/2607.1.2.7/selected-offsets.rs#L670-L676)). |
| `ItemPackageItems` | `ITEM_PACKAGE_ITEMS` | Accepted exact `TslGame::ItemPackage::Items = 0x590`; it is not a dropped-item-group traversal ([catalog](../../output/2607.1.2.7/selected-offsets.rs#L664-L667)). |
| `AnimScriptInstance`, `PreEvalPawnState`, `bIsParachuting_CP`, `bIsFreefalling_CP`, `bEmergencyPickup_Flying_CP`, `bIsReviving_CP`, `bIsSwimming_CP`, `bIsDBNO_CP`, `bIsScoping_CP`, `bIsPreparingThrow_CP`, `bIsThrowing_CP`, `bIsFlashed_CP`, `bIsReloading_CP`, `ControlRotation_CP`, `LeanLeftAlpha_CP`, `LeanRightAlpha_CP`, `AimOffsets` | Same-named uppercase canonical outputs | Accepted animation/state properties ([catalog](../../output/2607.1.2.7/selected-offsets.rs#L684-L700)). |
| `StaticSockets`, `StaticSocketName`, `StaticRelativeScale`, `StaticRelativeLocation`, `StaticRelativeRotation` | Same-named uppercase canonical outputs | Accepted static-mesh/socket properties ([catalog](../../output/2607.1.2.7/selected-offsets.rs#L713-L719)). |
| `TimeTillExplosion`, `TrainingMapGrid`, `RecentlyRendered`, `MapGrid_Map`, `Gender`, `GlobalAnimRateScale` | `TIME_TILL_EXPLOSION`, `TRAINING_MAP_GRID`, `RECENTLY_RENDERED` + mask, `MAP_GRID_MAP`, `GENDER`, `GLOBAL_ANIM_RATE_SCALE` | Accepted properties; `RECENTLY_RENDERED` requires its generated bool mask ([catalog](../../output/2607.1.2.7/selected-offsets.rs#L527-L527), [catalog](../../output/2607.1.2.7/selected-offsets.rs#L700-L743)). |
| `InventoryFacade`, `InventoryItems`, `Equipment`, `ItemsArray`, `Durability`, `Durabilitymax` | `INVENTORY_FACADE`, `INVENTORY_ITEMS`, `EQUIPMENT`, `ITEMS_ARRAY`, `DURABILITY`, `DURABILITY_MAX` | Accepted exact inventory properties ([catalog](../../output/2607.1.2.7/selected-offsets.rs#L721-L727)). |
| `VehicleCommonComponent`, `FloatingVehicleCommonComponent`, `VehicleFuel`, `VehicleFuelMax`, `VehicleHealth`, `VehicleHealthMax` | Same-named uppercase canonical outputs | Accepted vehicle-common properties ([catalog](../../output/2607.1.2.7/selected-offsets.rs#L677-L682)). |

## Exact declarations found, but not an accepted pasted value

These are useful corrections, not authorization to add the pasted constant.

| Pasted concept | Current v2607.1.2.7 evidence | Classification |
|---|---|---|
| `CapsuleComponent = 0x4A8` | `Engine::Character::CapsuleComponent` is exactly a `TEncryptedObjectPtr<UCapsuleComponent>` at `0x4A8` ([SDK declaration](../../output/2607.1.2.7/DUMP_CANONICAL/Engine_classes.h#L350-L365)). | A potential **exact reflected selector** for the member coordinate, but not a raw pointer traversal. No decoder/consumer contract currently selects it. |
| `Inventory = 0x428` | `TslGame::InventoryFacade::Inventory` is exactly an `AInventory*` at `0x428` ([SDK declaration](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L896-L900)). | A potential **exact reflected selector**. It is distinct from the already-selected `INVENTORY_FACADE` and `INVENTORY_ITEMS`; adding it would be a separately scoped manifest/consumer decision. |
| `PubgIdData = 0xCD0`, `SurvivalTier = 0xCD8`, `SurvivalLevel = 0xCDC` | The named outer `PubgIdData` is at `0xCB8`, while the named `FWuPubgIdData` fields are at inline `0x28`/`0x2C` ([outer declaration](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L7954-L7962), [struct declaration](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_struct.h#L13294-L13308)). | Owner/type/coordinate mismatch. The pasted values are not these exact declaration coordinates; no selector should be inferred from proximity. |
| `BlueBlockerGaugeTotalMax = 0x10`, `GroggyHealth = 0x1118` | `TslCharacter::BlueBlockerGaugeTotalMax` is a `float` at `0x1118`, not at `0x10` ([SDK declaration](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L2899-L2910)). | The two requested labels conflict with the only direct named field. Omit both until their intended roles are independently specified and selected. |
| `TrajectoryGravityZ = 0x108C` | The selected, exact `TRAJECTORY_GRAVITY_Z` is `0x115C` ([catalog](../../output/2607.1.2.7/selected-offsets.rs#L639-L645)). | Value mismatch: use the canonical `0x115C`, never overwrite it with `0x108C`. |
| `AntiCheatCharacterSyncManager = 0xE78` | `TslGame::TslCharacter::ProneStateAttachSocketName` is an `FName` at `0xE78`; the only named anti-cheat member in this class is `AntiCheatComponent` at `0x1528` ([character declaration](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L2827-L2850), [anti-cheat member](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L2968-L2975)). | Owner/type/coordinate mismatch. Do not label the socket name as an anti-cheat manager or add it as such. |
| `DroppedItemGroup = 0x268`, `DroppedItemGroupUItem = 0x890`, `ItemTable = 0xB0`, `ItemID = 0x240`, `DroppedItem = 0x470` | The audited SDK paths prove `AItemPackage::Items = 0x590`, `ADroppedItem::Item` as an **encrypted** pointer at `0x470`, an opaque-owner raw `UItem*` at `0x890`, and row `ItemID: FName` at `0x240`; they do not prove the pasted group chain ([owner/type audit](sdk-2607.1.2.7-requested-offset-authority-20260806.md#L28-L31), [source-proven paths](sdk-2607.1.2.7-requested-offset-authority-20260806.md#L208-L238)). | Owner/path/type mismatch. Retain only the three already-selected declaration offsets (`DROPPED_ITEM_GROUP_MANAGER`, `DROPPED_ITEM_GROUP_ACTORS`, `ITEM_PACKAGE_ITEMS`); do not create a group-to-item/table recipe. |

## Unsupported, unresolved, or outside the manifest model

Every remaining pasted name is covered here; none is an existing exact selector
or accepted semantic output.  A matching number in an unrelated owner cannot
establish semantic identity ([ADR 0009](../adr/0009-runtime-semantic-offset-authority.md#L111-L182)).

| Reason | Pasted concepts to omit |
|---|---|
| No current accepted runtime-semantic record / no owner-qualified exact selector | `ActorsForGC`, `GameState`, `SelectMinimapSizeIndex`, `WidgetStateMap`, `HeaFlag`, `Health1`, `Health2`, `Health3`, `Health4`, `Health5`, `Health6`, `Health_keys0`–`Health_keys15`, `PlayerStatusType`, `AttachedStaticComponentMap`, `ElapsedCookingTime`, `InputAxisProperties`, `LastUpdateVelocity`, `Eyes`, `DampingRate`, `ShapeRadius`, `bIsInVehicle_CP`, `VTable`, `bIsDBNO0`, `bIsDBNO1`, `bIsDBNO2`, `RecoilADSRotation_CP`, `CurrentAmmoData`, `LastDamage`, `RecoilValueVector`, `VerticalRecovery`, `CurrentMinimapViewScale1D`, `LastMinimapPos`. The current-build health/DBNO and player-statistics ownership findings are recorded separately in the [follow-up audit](tslgame-2607-1-2-7-health-player-statistics-audit-20260806.md). |
| Explicitly unresolved runtime targets in the current discovery report | `TimeSeconds`, `ExplodeState`, `MortarRotation`, `MortarEntity` ([report](../../output/2607.1.2.7/selected-offsets-discovery-report.json#L1911-L1995)). |
| Wrong coordinate or a collection-internal rather than a reflected property | `WorldToMap` (the named `0x844` selection is `TIME_TILL_EXPLOSION`), `WeaponAttachmentData`, `InventoryItemCount`, `InventoryItemTagItemCount`, `Minimap` (also syntactically has no value). A container's count/data member is not an independently selected property. |
| Decoder implementation fragments, not independently publishable offset selectors | `DecryptNameIndexRor`, `DecryptNameIndexXorKey1`, `DecryptNameIndexXorKey2`, `DecryptNameIndexXorKey3`, `DecryptNameIndexRval`, `DecryptNameIndexSval`, `DecryptNameIndexDval`. The accepted output is the complete `DecryptNameIndex` program ([generated decoder](../../output/2607.1.2.7/selected-offsets.rs#L344-L359)); do not split or replace it with pasted key constants. |
| Module/storage/code or input-buffer coordinate with no approved native-global/discovery recipe | `LineTraceSingle`, `HOOK`, `HOOK_TWO`, `MouseX`, `MouseY`, `PhysxSDK`, `PhysicsScene`, `mPhysXScene`, `rigid_dynamics`, `Unreal_Engine`. `PhysxSDK` is only an unproven native global-storage candidate and is specifically not manifest-ready ([research boundary](sdk-2607.1.2.7-requested-offset-authority-20260806.md#L70-L180)). |

## Manifest consequence

The manifest now selects `Engine::Character::CapsuleComponent = 0x4A8` as
`CAPSULE_COMPONENT` and `TslGame::InventoryFacade::Inventory = 0x428` as
`INVENTORY`. The first is explicitly a member-only encrypted-pointer boundary;
neither entry supplies a decoder or a pointer traversal. Every other accepted
row is already represented by an existing exact declaration path or runtime
semantic output. Adding any omitted row would duplicate a canonical item or
violate the generator's identity/authority constraints.
