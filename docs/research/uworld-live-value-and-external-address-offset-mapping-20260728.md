# Live `UWorld` resolution and external `address.rs` offset mapping

**Date:** 2026-07-28
**Scope:** how a consumer obtains the invocation-local `UWorld *`, and an
authority audit of every constant in `../external/src/game/address.rs` against
the current Dumper SDK/runtime evidence.

**Build boundary:** every target-memory address, offset, extent, match,
mismatch, and derivation in this note applies only to captured build
`v2607.1.1.103`, PE timestamp `0x6A59CC87`, and `SizeOfImage = 0x19CE9000`.
The artifact records the same timestamp/image-size pair in decimal
([capture provenance](../../output/sdk-index.json#L6)), and the reviewed source
pins it in hexadecimal ([pinned identity](../../src/pinned_sdk.rs#L21)). A
numeric match with `address.rs` is not timeless authority: reject these values
and recapture if any build-identity component changes.

## Result

`GWorld` is not an array. In this TslGame build, `UWORLD` is the RVA of one
eight-byte, module-resident encrypted storage slot. The value obtained by
reading that slot and applying the accepted invocation-local Xe transition is
the ephemeral `UWorld *`. The retained set of World objects in `GObjects` is a
validation cohort, not a list from which the consumer may choose "the first
non-null world."

The latest successful live artifact in `output/` is schema 15 for that exact
build identity, capture `capture-47912-1785212117804860100`
([index identity](../../output/sdk-index.json#L2)). Current source emits schema
16 ([schema constant](../../src/sdk_snapshot.rs#L9)); therefore the schema-15
artifact is valid prior-capture evidence for this build, but it is not proof
that the post-ADR combined schema-16 workflow has been rerun live.

That capture examined 16 catalog-decoded `GWorld` storages, found one viable,
and accepted RVA `0x11DFA228`
([record and accounting](../../output/sdk-index.json#L2071493)). Its validation
cohort contained 14 exact `/Script/Engine.World` instances
([anchors](../../output/sdk-index.json#L2071516)). This distinction explains
both observations in the question: multiple World UObjects may remain live,
while the current-world module slot may transiently decode to null or change
during lifecycle transitions.

Epic's `UWorld` documentation says a standalone game generally has one World,
but both the destination and current World can exist during seamless travel.
Epic's `FWorldContext` documentation describes Worlds being brought up and
destroyed, tracks a current World, and updates external World pointers when it
changes. These first-party semantics independently rule out choosing an
arbitrary retained World UObject as "current."
([`UWorld`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/UWorld),
[`FWorldContext`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/FWorldContext),
[`GWorld`](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/Engine/Engine/GWorld?application_version=5.5))

## The authoritative way to obtain the current `UWorld *`

The consumer should treat the published Core values as a recipe with two
different lifetimes:

1. Bind `XENUINE_DECRYPT` and `UWORLD` to the same accepted build/capture
   identity. `UWORLD` is a module-relative storage address, so compute
   `storage = module_base + UWORLD`; it is not a persisted object pointer.
2. Read exactly one qword from `storage`, then apply the accepted
   current-invocation Xe pointer transition. Dumper itself admits only the
   `(raw is not World, Xe-decoded value is an exact World)` case
   ([production selector](../../src/gworld.rs#L298)).
3. Treat a failed read, zero result, non-canonical result, or non-World result as
   **current World unavailable**. Clear the cached World and every dependent
   Level/GameInstance/player/actor value before retrying. Never retain the last
   good pointer through this state.
4. Validate a non-null result as an exact `/Script/Engine.World` instance using
   the accepted UObject/GObjects layout. Dumper builds that exact membership set
   from the retained World class and its instances
   ([membership logic](../../src/gworld.rs#L58)). Do not substitute pointer
   plausibility alone.
5. Re-read and decode the module slot after validation. Accept the sample only
   if both decoded reads agree. This second read is a recommended race guard:
   there is no sequence counter in the published recipe, so a World transition
   during a dependent traversal must cause the traversal to be discarded and
   retried.
6. When the pointer changes, rebuild all World-rooted paths from the new value.
   If it remains unavailable, use bounded retry/backoff and publish an explicit
   unavailable state. If more than one storage candidate passes, fail as
   ambiguous rather than ranking candidates.

In compact pseudocode:

```text
raw1   = read_u64(module_base + core.UWORLD)       or unavailable
world1 = core.XeDecrypt(raw1)
if world1 == 0 or !canonical(world1): unavailable_and_clear()
if !is_exact_instance(world1, "/Script/Engine.World"): reject()

raw2   = read_u64(module_base + core.UWORLD)       or retry
world2 = core.XeDecrypt(raw2)
if world2 != world1: retry_from_root()

return invocation_only(world1)
```

This mirrors the repository's authority boundary: `GWorldDiscovery` carries
both a durable RVA and an invocation-only `world_address`
([type](../../src/gworld.rs#L17)); runtime detectors consume the latter while
the attachment is alive ([use](../../src/live_capture.rs#L559)); Core
publication extracts only the module RVA
([publication](../../src/runtime_publication.rs#L523)).

### Existing external-consumer hazard

The external consumer already performs the essential read/decode pair
([read and decrypt](../../../external/src/game/mod.rs#L1280)), but an invalid
decoded value returns `Ok(())` without clearing the previously stored World or
its dependents ([early return](../../../external/src/game/mod.rs#L1295)). The
poll loop then marks the metadata tier complete and may publish a snapshot
([scheduler](../../../external/src/game/mod.rs#L3303)). Its nearby comment
claims a null threshold and rebuild, but no such implementation exists. The
safe behavior is to clear dependent state immediately, publish unavailable,
and retry; otherwise a travel/loading null can leave a stale object graph
visible to faster polling tiers.

There is a second contract mismatch. The external decryptor copies and patches
1,022 bytes from the target routine
([implementation](../../../external/src/game/decrypt.rs#L99)), whereas the
accepted bootstrap record for this capture proves an executable extent of 35
bytes ([evidence](../../output/sdk-index.json#L2070913)). A consumer should use
the validated current-invocation Xe recipe/extent instead of assuming an
arbitrary 1,022-byte function body.

## Authority categories used below

- **Core** — build-bound bootstrap/runtime evidence required for the combined
  catalog; not an SDK property.
- **Runtime recipe** — live semantic discovery of an unreflected edge.
- **SDK exact** — an exact reflected declaration or exact nested declaration
  path from the captured SDK.
- **Core supporting** — a projection from a complete typed Core recipe; it may
  not feed discovery.
- **Deferred/unresolved** — no accepted current record proves the semantic
  field, even if the numeric location falls on a plausible or obfuscated SDK
  boundary.

The external constants are behavioral input only
([source table](../../../external/src/game/address.rs#L1)); none of their values
is used as authority in this audit.

Each row has exactly one of five verdicts:

- **Same** — the external numeric value agrees with accepted SDK/Core/runtime
  evidence for the captured build. The authority kind still matters.
- **Semantic rename/split** — a number may agree with part of the accepted
  recipe, but the external name or flattened shape misstates its meaning.
- **Reflected scalar; live path missing** — the SDK proves the member offset,
  but the last capture did not accept how the pointer is read at runtime.
- **Stale mismatch** — current captured-build SDK evidence proves a different
  value.
- **Unresolved/deferred** — current evidence does not prove the proposed
  semantic field, even where a number lands on padding or a typed boundary.

## Complete 44-symbol mapping

### Core and bootstrap

| External symbol | External value | Current authoritative mapping | Verdict |
|---|---:|---|---|
| `XENUINE_DECRYPT` | `0x1047DA28` | Core `XENUINE_DECRYPT = 0x1047DA28`; one examined/accepted routine ([SDK evidence](../../output/sdk-index.json#L2070908)). | **Same.** Exact Core match. |
| `UWORLD` | `0x11DFA228` | Core `UWORLD = 0x11DFA228`, a Module-to-World Xe storage recipe ([path](../../output/sdk-index.json#L2071570)). | **Same.** The value is a storage RVA, never the `UWorld *`. |
| `GNAMES` | `0x12082EB0` | Complete Core `GNAMES` begins at outer storage `0x12082ED0` ([schema-15 evidence](../../output/sdk-index.json#L2070969)). New code exposes the independently captured inner checkpoint only as `GNAMES_INNER_STORAGE` derived from `GNAMES` ([projection](../../src/selected_publication.rs#L741)); accepted ADR evidence identifies that checkpoint as `0x12082EB0` ([ADR](../adr/0026-eager-runtime-capture-and-combined-selected-catalog.md#L129)). | **Semantic rename/split.** The external scalar is only the inner supporting projection, not the complete `GNAMES` recipe; require a new schema-16 live capture before treating the new projection as publication authority. |
| `GNAMES_PTR_READ` | `0x0` | The prior schema records `pointer_read_offset = 0`, but also three Xe root stages ([typed evidence](../../output/sdk-index.json#L2070974)). Current publication has no scalar `GNAMES_PTR_READ`; it publishes ordered operations plus an inner resume point. | **Semantic rename/split.** This is a legacy decomposition, not a current standalone offset. |
| `CHUNK_SIZE` | `0x41C8` | Core `CHUNK_SIZE = 0x41C8` from the accepted GNames geometry ([SDK evidence](../../output/sdk-index.json#L2070975)). | **Same.** Exact Core match. |

### World, player, and actor roots

| External symbol | External value | Current authoritative mapping | Verdict |
|---|---:|---|---|
| `CURRENT_LEVEL` | `0x228` | SDK-exact `Engine::World::CurrentLevel = 0x228` ([selected SDK](../../output/selected-offsets.rs#L44)); the live path applies Xe ([actor recipe](../../output/selected-offsets.rs#L72)). | **Same.** Exact scalar and live recipe match. |
| `GAME_INSTANCE` | `0xA70` | Runtime World-to-GameInstance Xe edge at `0xA70` ([SDK runtime record](../../output/sdk-index.json#L2071761)). | **Same.** Exact runtime match; not reflected SDK authority. |
| `LOCAL_PLAYER` | `0x50` | Runtime `LOCAL_PLAYERS` TArray field at `0x50`, Raw header/data and Xe element zero ([SDK runtime path](../../output/sdk-index.json#L2071966)). | **Semantic rename/split.** `0x50` is the `LocalPlayers` array field, not a scalar `ULocalPlayer` member. |
| `ACTORS_ARRAY` | `0x160` | Runtime recipe splits `ACTOR_CONTAINER = 0x160` from container-local `ACTORS_ARRAY = 0x0` ([selected recipe](../../output/selected-offsets.rs#L45)). | **Semantic rename/split.** The external name collapses two edges; using `0x160` as the generated `ACTORS_ARRAY` is wrong. |
| `PLAYER_CONTROLLER` | `0x38` | Runtime LocalPlayer-to-PlayerController Xe edge at `0x38` ([SDK runtime record](../../output/sdk-index.json#L2071991)). | **Same.** Exact runtime match; not reflected SDK authority. |
| `LOCAL_PAWN` | `0x4C8` | SDK-exact alias of `Engine::PlayerController::*f354dd8dab` at `0x4C8` ([selected SDK](../../output/selected-offsets.rs#L50)). | **Reflected scalar; live path missing.** The last live capture found no accepted Raw/Xe pawn transition ([runtime outcome](../../output/sdk-index.json#L2072114)); do not infer one from the scalar. |
| `CONTROLLER_PAWN` | `0x420` | SDK-exact `Engine::Controller::Pawn = 0x420` ([selected SDK](../../output/selected-offsets.rs#L51)). | **Reflected scalar; live path missing.** Its live pointer transition was also missing ([runtime outcome](../../output/sdk-index.json#L2072182)). |
| `PLAYER_CAMERA_MANAGER` | `0x4F0` | SDK-exact scalar at `0x4F0`, with a live Raw PlayerController-to-CameraManager edge ([selected SDK](../../output/selected-offsets.rs#L65), [runtime validation](../../output/sdk-index.json#L2072250)). | **Same.** Exact scalar and recipe match. |
| `ROOT_COMPONENT` | `0x358` | SDK-exact `Engine::Actor::RootComponent = 0x358`, with a live Xe edge ([selected SDK](../../output/selected-offsets.rs#L72), [runtime validation](../../output/sdk-index.json#L2072348)). | **Same.** Exact scalar and recipe match. |
| `SPECTATED_COUNT` | `0x121C` | SDK-exact selected `TslCharacter::*1eb4cd735f = 0x121C` ([selected SDK](../../output/selected-offsets.rs#L60), [declaration](../../output/DUMP_CANONICAL/TslGame_classes.h#L2911)). | **Same.** Exact SDK match. |
| `TEAM_ID` | `0x1448` | SDK-exact selected `TslCharacter::*9c22d38e92 = 0x1448` ([selected SDK](../../output/selected-offsets.rs#L57), [declaration](../../output/DUMP_CANONICAL/TslGame_classes.h#L2960)). | **Same.** Exact SDK match. |
| `GENDER` | `0xB58` | SDK-exact selected `MutableCharacter::Gender = 0xB58` ([selected SDK](../../output/selected-offsets.rs#L59), [declaration](../../output/DUMP_CANONICAL/TslGame_classes.h#L1466)). | **Same.** Exact SDK match; the external comment's older `0xAA0` declaration is not current for this captured build. |

### Mesh, transforms, motion, and camera cache

| External symbol | External value | Current authoritative mapping | Verdict |
|---|---:|---|---|
| `BONE_ARRAY` | `0xAE8` | No accepted current BoneArray record. In the likely `USkinnedMeshComponent` owner, `0xAE8..0xB47` is unreflected padding ([SDK header](../../output/DUMP_CANONICAL/Engine_classes.h#L8551)); the profile lists BoneArray as deferred ([profile](../../src/capture_profile.rs#L293)). | **Unresolved/deferred.** Not SDK-derived. |
| `MESH` | `0x480` | SDK-exact `Engine::Character::Mesh = 0x480` ([selected SDK](../../output/selected-offsets.rs#L75)). | **Same.** Exact SDK match. |
| `COMPONENT_TO_WORLD` | `0x350` | No accepted current ComponentToWorld record. `SceneComponent +0x350` lies inside padding after Mobility ([SDK header](../../output/DUMP_CANONICAL/Engine_classes.h#L8239)); current eager capture hard-disables this runtime ID ([profile](../../src/capture_profile.rs#L227)). | **Unresolved/deferred.** Not SDK-derived. |
| `ACTOR_ROOT_COMPONENT_POSITION` | `0x360` | Arithmetic proposal `COMPONENT_TO_WORLD + FTransform::Translation` (`0x350 + 0x10`); the SDK does prove `FTransform::Translation +0x10` ([struct](../../output/DUMP_CANONICAL/CoreUObject_struct.h#L614)), but not the `0x350` base. | **Unresolved/deferred.** The derived value cannot be authoritative until ComponentToWorld is accepted. |
| `COMPONENT_VELOCITY` | `0x2CC` | The SDK has an obfuscated `FVector` boundary at `SceneComponent +0x2CC` ([header](../../output/DUMP_CANONICAL/Engine_classes.h#L8232)), but no canonical semantic identity or accepted temporal runtime record; current eager capture disables this ID ([profile](../../src/capture_profile.rs#L227)). | **Unresolved/deferred.** A numeric boundary exists, but semantic `ComponentVelocity` is unproved. |
| `CAMERA_CACHE_FOV` | `0x1790` | SDK-exact derivation: camera-cache aggregate `0x1770` ([owner](../../output/DUMP_CANONICAL/Engine_classes.h#L1414)) + POV `0x10` ([entry](../../output/DUMP_CANONICAL/Engine_struct.h#L9087)) + `FOV 0x10` ([view info](../../output/DUMP_CANONICAL/Engine_struct.h#L7783)). | **Same.** Exact SDK-derived value, though no selected alias exists in the current manifest/output. |
| `CAMERA_CACHE_LOCATION` | `0x1780` | SDK-exact selected nested path `0x1770 + 0x10 + 0x0` ([selected SDK](../../output/selected-offsets.rs#L67)). | **Same.** Exact SDK match. |
| `CAMERA_CACHE_ROTATION` | `0x179C` | SDK-exact selected nested path `0x1770 + 0x10 + 0x1C` ([selected SDK](../../output/selected-offsets.rs#L68)). | **Same.** Exact SDK match. |

### Weapons and curves

| External symbol | External value | Current authoritative mapping | Verdict |
|---|---:|---|---|
| `WEAPON_PROCESSOR` | `0xA48` | SDK-exact selected `TslCharacterBase::WeaponProcessor = 0xA48` ([selected SDK](../../output/selected-offsets.rs#L80), [declaration](../../output/DUMP_CANONICAL/TslGame_classes.h#L3722)). | **Same.** Exact SDK match. |
| `EQUIPPED_WEAPONS` | `0x208` | SDK-exact selected base-property path at `0x208` ([selected SDK](../../output/selected-offsets.rs#L81)). | **Same.** Exact SDK match. |
| `CURRENT_WEAPON_INDEX` | `0x319` | SDK-exact nested path `0x318 + 0x1` ([selected SDK](../../output/selected-offsets.rs#L82), [outer declaration](../../output/DUMP_CANONICAL/TslGame_classes.h#L19305)). | **Same.** Exact SDK match. |
| `WEAPON_TRAJECTORY_DATA` | `0x1220` | SDK-exact `TslWeapon_Trajectory::WeaponTrajectoryData = 0x1220` ([selected SDK](../../output/selected-offsets.rs#L83), [declaration](../../output/DUMP_CANONICAL/TslGame_classes.h#L10862)). | **Same.** Exact SDK match. |
| `TRAJECTORY_CONFIG` | `0x108` | SDK-exact `WeaponTrajectoryData::*d928d0001b = 0x108` ([selected SDK](../../output/selected-offsets.rs#L84), [declaration](../../output/DUMP_CANONICAL/TslGame_classes.h#L19332)). | **Same.** Exact SDK match. |
| `TRAJECTORY_GRAVITY_Z` | `0x1134` | No accepted current runtime record. In the current weapon hierarchy, `0x1134` lies inside `ATslWeapon_Gun` padding `0x1110..0x117F` ([SDK header](../../output/DUMP_CANONICAL/TslGame_classes.h#L10423)); the profile defers TrajectoryGravityZ ([profile](../../src/capture_profile.rs#L293)). | **Unresolved/deferred.** Not SDK-derived. |
| `MESH_3P` | `0x830` | SDK-exact selected `MESH_3P_WEAPON = 0x820` ([selected SDK](../../output/selected-offsets.rs#L88), [declaration](../../output/DUMP_CANONICAL/TslGame_classes.h#L10187)). | **Stale mismatch.** Stale by `0x10`; captured-build value is `0x820`. |
| `FIRING_ATTACH_POINT` | `0x8F0` | SDK-exact selected obfuscated FName path at `0x8E0` ([selected SDK](../../output/selected-offsets.rs#L89), [declaration](../../output/DUMP_CANONICAL/TslGame_classes.h#L10208)). | **Stale mismatch.** Stale by `0x10`; captured-build value is `0x8E0`. The adopted alias is explicit selection authority because the SDK name is obfuscated. |
| `SCOPING_ATTACH_POINT` | `0xE98` | SDK-exact `TslWeapon_Gun::ScopingAttachPoint = 0xB50` ([selected SDK](../../output/selected-offsets.rs#L90)). | **Stale mismatch.** Captured-build value is `0xB50`. |
| `WEAPON_CONFIG_WEAPON_CLASS` | `0x651` | SDK-exact composite `WeaponConfig 0x540 + nested member 0x1ED = 0x72D` ([selected SDK](../../output/selected-offsets.rs#L91), [outer](../../output/DUMP_CANONICAL/TslGame_classes.h#L10180), [inner](../../output/DUMP_CANONICAL/TslGame_struct.h#L16754)). | **Stale mismatch.** Captured-build composite is `0x72D`. |
| `BALLISTIC_CURVE` | `0x28` | SDK-exact selected trajectory-config nested curve pointer at `0x28` ([selected SDK](../../output/selected-offsets.rs#L85), [declaration](../../output/DUMP_CANONICAL/TslGame_struct.h#L22489)). | **Same.** Exact SDK match. |
| `FLOAT_CURVES` | `0x38` | SDK-exact selected curve member at `0x38` ([selected SDK](../../output/selected-offsets.rs#L86), [declaration](../../output/DUMP_CANONICAL/Engine_classes.h#L9758)). | **Same.** Exact SDK match. |
| `KEYS` | `0x60` | SDK-exact `Engine::RichCurve::Keys = 0x60` ([selected SDK](../../output/selected-offsets.rs#L87), [declaration](../../output/DUMP_CANONICAL/Engine_struct.h#L6218)). | **Same.** Exact SDK match. |

### Animation, vehicles, movement, and UObject identity

| External symbol | External value | Current authoritative mapping | Verdict |
|---|---:|---|---|
| `ANIM_SCRIPT_INSTANCE` | `0xE30` | SDK-exact `Engine::SkeletalMeshComponent::AnimScriptInstance = 0xE30` ([selected SDK](../../output/selected-offsets.rs#L76)). | **Same.** Exact SDK match. |
| `VEHICLE_RIDER_COMPONENT` | `0x2110` | SDK-exact `TslCharacter::VehicleRiderComponent = 0x2110` ([selected SDK](../../output/selected-offsets.rs#L94), [declaration](../../output/DUMP_CANONICAL/TslGame_classes.h#L3175)). | **Same.** Exact SDK match. |
| `LAST_VEHICLE_PAWN` | `0x270` | SDK-exact selected `VehicleRiderComponent::*5f4e4bb905 = 0x270` ([selected SDK](../../output/selected-offsets.rs#L95), [declaration](../../output/DUMP_CANONICAL/TslGame_classes.h#L19107)). | **Same.** Exact SDK match. |
| `REPLICATED_MOVEMENT` | `0x70` | SDK-exact nested path `Actor::ReplicatedMovement 0x70 + RepMovement first FVector 0x0` ([selected SDK](../../output/selected-offsets.rs#L97), [declarations](../../output/DUMP_CANONICAL/Engine_struct.h#L6184)). | **Same.** Exact SDK match for the external LinearVelocity read. |
| `SEAT_INDEX` | `0x230` | SDK-exact `VehicleRiderComponent::SeatIndex = 0x230` ([selected SDK](../../output/selected-offsets.rs#L96), [declaration](../../output/DUMP_CANONICAL/TslGame_classes.h#L19105)). | **Same.** Exact SDK match. |
| `OBJECT_ID` | `0x24` | Bootstrap `UObjectLayout.name_index_offset = 0x24` ([SDK evidence](../../output/sdk-index.json#L2071222)); the generated decoder also records input member `0x24` ([selected output](../../output/selected-offsets.rs#L29)). | **Same.** Exact layout match, though this is accepted UObject-layout evidence rather than a reflected game property. |

## Required changes implied for the external consumer

This research does not edit `../external`, but the evidence supports the
following next implementation work:

1. For the captured build only, replace the four stale weapon values with
   generated SDK-backed values:
   `MESH_3P=0x820`, `FIRING_ATTACH_POINT=0x8E0`,
   `SCOPING_ATTACH_POINT=0xB50`, and
   `WEAPON_CONFIG_WEAPON_CLASS=0x72D`.
2. Replace the flattened `ACTORS_ARRAY=0x160` contract with the typed
   `ACTOR_CONTAINER=0x160` then `ACTORS_ARRAY=0x0` recipe.
3. Consume the complete `GNAMES` root recipe; do not equate its inner checkpoint
   with the outer root or keep `GNAMES_PTR_READ` as independent authority.
4. Leave `BONE_ARRAY`, `COMPONENT_TO_WORLD`,
   `ACTOR_ROOT_COMPONENT_POSITION`, `COMPONENT_VELOCITY`, and
   `TRAJECTORY_GRAVITY_Z` explicitly unresolved until production capture emits
   accepted runtime records for their semantics.
5. Make World sampling invalidate all dependent cached state on null/change and
   use a bounded retry with a second root read before publishing a traversal.
6. Generate/consume values from the build-bound combined catalog instead of
   manually maintaining `address.rs`.

## Documentation inconsistency found

`docs/CONTEXT.md` still says Core does not publish
`GNAMES_INNER_STORAGE` ([stale text](../CONTEXT.md#L210)). Accepted ADR 0026 and
current code make it a mandatory Core Supporting Projection
([ADR](../adr/0026-eager-runtime-capture-and-combined-selected-catalog.md#L115),
[implementation](../../src/selected_publication.rs#L77)). The ADR and code are
the newer authority; the glossary wording should be corrected separately.
