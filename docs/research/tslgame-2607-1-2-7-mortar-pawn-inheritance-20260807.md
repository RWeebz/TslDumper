# TslGame 2607.1.2.7 `ATslMortarPawn` declared inheritance

## Scope and method

This is a static, build-scoped reading of the checked-in canonical SDK for
TslGame `2607.1.2.7`.  It does not infer a superclass from member names, use a
live object, or rely on a previous-version SDK.  The declarations and their
reported inherited spans are the authority for this note.

## Conclusion

The complete declared class chain is:

```text
UObject
  └─ AActor
       └─ APawn
            └─ ATslMortarPawn
```

`ATslMortarPawn` has exactly one declared direct base, `APawn`; it is not
declared as an `ACharacter`, `ATslVehicle`, `AWheeledVehicle`, or any other
intermediate type.  `APawn` in turn directly declares `AActor`, and `AActor`
directly declares `UObject`.  `UObject` has no base clause in the canonical
header, so it is the root of the recovered chain.

| Type | Declared direct base | Full reflected span | Inherited span | Class-owned region |
| --- | --- | ---: | ---: | --- |
| `UObject` | none | `0x30` | `0x00` | `0x000..0x02F` |
| `AActor` | `UObject` | `0x410` | `0x30` | `0x030..0x40F` |
| `APawn` | `AActor` | `0x480` | `0x410` | `0x410..0x47F` |
| `ATslMortarPawn` | `APawn` | `0x578` | `0x480` | `0x480..0x577` |

Sources: `CoreUObject_classes.h:186-192`, `Engine_classes.h:6-8`,
`Engine_classes.h:1274-1276`, and `TslGame_classes.h:6565-6567`.

The span arithmetic is also a useful negative control: a receiver-relative
member at `+0x540` cannot come from `APawn`, because that base ends at
`+0x480`.  It lies in `ATslMortarPawn`'s own `0xF8`-byte extension.

## Inherited fields relevant to a pawn/camera investigation

`APawn` contributes only the range `+0x410..+0x47F`.  Its directly declared
members include the controller-rotation flags at `+0x418`, `BaseEyeHeight` at
`+0x41C`, AI-controller metadata at `+0x420..+0x438`, encrypted `PlayerState`
at `+0x448`, `Controller` at `+0x458`, and two `FVector` values at `+0x464`
and `+0x470`.  Its declared `GetControlRotation` function confirms that a
pawn-control rotation is an inherited API, but the declaration does not place
that rotation at `ATslMortarPawn + 0x540`.

Source: `Engine_classes.h:1276-1326` (especially `1278-1296` and `1316-1320`).

`AActor` is the owner of the inherited actor region `+0x030..+0x40F`; notably,
the encrypted `RootComponent` member is at `+0x1D0`.  That establishes the
normal actor-component transform route as inherited composition, not another
base class between `APawn` and `ATslMortarPawn`.

Source: `Engine_classes.h:6-8`, `Engine_classes.h:20-21`, and
`Engine_classes.h:69-72`.

## `ATslMortarPawn` members: composition, not extra inheritance

Every member below is declared after `ATslMortarPawn : APawn`; none is a base
class.  In particular, pointers with `Vehicle`, `Weapon`, `Input`, or `Spring`
in their type/name are component references owned by the mortar-pawn object,
not evidence that the object is a vehicle-derived pawn.

| Offset | Declared item | Classification |
| ---: | --- | --- |
| `0x480` | `pad_480[0x40]` | unreflected/local gap |
| `0x4C0` | `USkeletalMeshComponent* VehicleMeshComponent` | direct component pointer |
| `0x4C8` | `UChildActorComponent* _a2e36f3e37` | direct component pointer |
| `0x4D0` | `UWeaponProcessorComponent* WeaponProcessorComponent` | direct component pointer |
| `0x4D8` | `U_0131278100* VehicleSeatComponent` | direct component pointer |
| `0x4E0` | `FVector _a6804af4e0` | direct value |
| `0x4EC`, `0x4F0` | `_69940ab91d`, `_d48b654b2a` | direct floats |
| `0x4F4` | `pad_4F4[0x4]` | padding |
| `0x4F8` | `FName _e783e0a46b` | direct value |
| `0x500` | `pad_500[0x4]` | padding |
| `0x504` | `FRotator _95b24430cc` | direct reflected rotation-shaped value |
| `0x510`, `0x514`, `0x518` | `_e345ac5a1c`, `_f6c0dcdad9`, `_7ea534eebd` | direct floats |
| `0x51C` | `pad_51C[0x4]` | padding |
| `0x520` | `U_954115322e* TslGamepadInputComponent` | direct component pointer |
| `0x528` | `UTslPawnInputBindingComponent* TslPawnInputBindingComponent` | direct component pointer |
| `0x530` | `UVehicleDropItemInteractionComponent* VehicleDropItemInteractionComponent` | direct component pointer |
| `0x538` | `USpringArmComponent* _435f71e522` | direct component pointer |
| `0x540` | `pad_540[0x30]` | unreflected/direct native gap |
| `0x570`, `0x571` | `_5b214e125e`, `_7a75f39fbb` | direct booleans |
| `0x572` | `pad_572[0x6]` | padding to the `0x578` class end |

Source: `TslGame_classes.h:6567-6591`.

The class also directly declares the three-float `SetMortarCameraLoc` and
`SetMortarCameraRot` methods.  They are mortar-pawn methods, but method
declarations alone do not identify the storage for their parameters or add a
superclass.  Source: `TslGame_classes.h:6593-6599`.

## Offset implications

- `+0x504` is the SDK's only named, directly reflected `FRotator` in
  `ATslMortarPawn`.
- `+0x540..+0x56F` is owned by `ATslMortarPawn` but is emitted as padding, so
  the canonical SDK does not name or type its contents.
- Vehicle-named component pointers at `+0x4C0`, `+0x4D8`, and `+0x530` are
  composition.  They do not justify substituting a vehicle class's layout for
  the `APawn` inheritance chain.
- Consequently, a future runtime probe may use the exact class identity and
  the `APawn`/`AActor` bounds as receiver-validation controls, but must still
  establish the semantics of anything in the native `+0x540` gap separately.

## Current live `UClass::Super` chain

Cheat Engine independently reproduced the reflected chain in the current
process by decoding each `UClass` name and following `UStruct::Super` at
`+0x38`. The resolved sequence was:

```text
TslMortarPawn → Pawn → Actor → Object → null
```

The live class-object addresses were, in order,
`0x1A68F79C640`, `0x1A68F611900`, `0x1A68F0E73C0`, and
`0x1A680540880`. These are ephemeral session observations, not offsets or
publication candidates. The first link also agrees with the exact
`ATslMortarPawn : APawn` SDK declaration, closing the owner identity used by
the mortar-native rotation data-flow investigation.

This proves the complete Unreal reflected superclass chain. The canonical SDK
does not encode native, non-`UObject` C++ mix-in interfaces as `UClass` super
links; therefore it cannot make a positive claim about such an ABI-only
implementation detail. No extra reflected superclass, including a vehicle or
weapon pawn, exists for `ATslMortarPawn` in this build.
