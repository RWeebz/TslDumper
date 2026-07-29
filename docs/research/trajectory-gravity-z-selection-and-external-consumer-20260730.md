# Trajectory Gravity Z selection and external-consumer contract

Date: 2026-07-30 (Asia/Jakarta)

## Question

How should `TRAJECTORY_GRAVITY_Z` be represented in the Dumper's Weapons
selection group and generated selected Rust, given the way
`../external/src/game/address.rs` is consumed, and what evidence closes the
authority required to publish it?

## Result

`TRAJECTORY_GRAVITY_Z` is the reflected `FloatProperty
TslGame.TslWeapon_Trajectory.*d4547d23ac` at member offset **`0x117C`** on the
current weapon UObject. It is not relative to `WeaponTrajectoryData` or
`TrajectoryConfig`: the consumer
obtains `weapon_entity` from the equipped-weapon slot and reads a `f32` at
`weapon_entity + TRAJECTORY_GRAVITY_Z`
([weapon pointer](../../../external/src/game/mod.rs#L1298),
[gravity read](../../../external/src/game/mod.rs#L1375)). The trajectory-data
and trajectory-config addresses are separately based and traversed before that
read ([trajectory-data pointer](../../../external/src/game/mod.rs#L1327),
[trajectory-config value](../../../external/src/game/mod.rs#L1355)).

The current external working-copy oracle is `0x284`
([consumer table](../../../external/src/game/address.rs#L47)). It conflicts with
the earlier consumer value `0x1134` recorded by the previous build-mapping
research ([earlier mapping](uworld-live-value-and-external-address-offset-mapping-20260728.md#L198))
and `0x3BC` in the historical target list
([historical target](../../target_offset.txt#L109)). These numbers are research
oracles only. Current-build reflection metadata and native data flow reject all
three as publication authority and uniquely accept `0x117C`.

The generated selected Rust now publishes:

```rust
// [Weapons]
pub const TRAJECTORY_GRAVITY_Z: PropertyOffset = PropertyOffset(0x117C);
```

The value carries exact GObjects Reflection provenance: the captured property
has an exact `TslGame::TslWeapon_Trajectory::*d4547d23ac` owner/name identity,
`FloatProperty` type, element size four, and decoded member coordinate. The
checked-in artifact is named `selected-offsets.rs`, not `selection-offsets.rs`;
the symbol is now present in its Weapons section
([current Weapons output](../../output/2607.1.2.3/selected-offsets.rs#L595)).

## Published manifest and selection state

Before this change, the symbol appeared only in two non-authoritative places:

1. The External Consumer Coverage contract calls it a
   `suspicious_candidate`, points at the unrelated reflected `GRAVITY_SCALE`,
   and says the missing authority is `runtime_semantic_discovery`.
2. The presentation layout puts the placeholder in `Suspicious` beside
   `GRAVITY_SCALE`.

That baseline generated report recorded `unsupported` and emitted only the
wrong-owner candidate. `GRAVITY_SCALE = 0x3BC` belongs to an unrelated
AnimInstance-derived class, as its surrounding `DragScale`, `RBBlendInTime`,
and rigid-body fields show. The accepted ADR explicitly forbids treating its
numeric equality as trajectory authority and says a future unique trajectory
discovery makes the suspicious mapping stale until review
([ADR 0028](../adr/0028-publish-component-transform-and-live-capture-catalog.md#L16),
[stale-on-discovery rule](../adr/0028-publish-component-transform-and-live-capture-catalog.md#L42)).

With the unique reflection/native closure below, the manifest now:

- has an exact reflection path for
  `TslGame::TslWeapon_Trajectory::*d4547d23ac`;
- replaces the `suspicious_candidate` coverage row with a reviewed
  `canonical_item` mapping for `TRAJECTORY_GRAVITY_Z`, with
  `authority: g_objects_reflection`;
- places `TRAJECTORY_GRAVITY_Z` immediately after `TRAJECTORY_CONFIG` in the
  existing Weapons layout ([Weapons group](../../offset-selections.yaml#L1164))
  and remove it from Suspicious.

The field was omitted from the SDK only because the current boundary validator
requires every derived property to begin at or after the superclass
`PropertiesSize`. This field occupies exactly the superclass's final four-byte
tail (`0x117C..0x1180`). The implementation now admits only an exact
end-of-super tail reuse while continuing to reject arbitrary inherited overlap.
Generated C++ renders such a declaration as a commented tail-reuse member so a
C++ compiler does not place it after the base subobject; the SDK index retains
the exact reflected declaration for selection.

The final current-build capture and selected publication share capture ID
`capture-8244-1785361900911568000`. The selected discovery report accepts the
external coverage row with `g_objects_reflection` authority, and the raw and
canonical SDK headers preserve the member as
`// float _d4547d23ac; // 0x117C(0x0004) reflected superclass-tail reuse`.

## Accepted static and live evidence

The build-matched elevated semantic capture retained GObjects slot `42260` as
`FloatProperty TslGame.TslWeapon_Trajectory.*d4547d23ac`, live address
`0x249A3D48490`. The uniquely selected reflection layout places scattered
offset bytes at `+0x5A,+0x59,+0x48,+0x58`, uses selector address `property+0x80`,
and has 50 selector cases. Read-only Cheat Engine bytes produce cipher
`0xD82F1D9D`; the live address selects case `0x16`, whose build-matched static
inverse is:

```text
((cipher + 0x946DF876) ^ 0xE2CBBC07) + 0x71A96768 = 0x117C
```

ArrayDim is one and ElementSize is four. The property's `UField::Next` points
to the known `*0570605665` property at `0x1188`, and its exact Outer is the
captured `TslWeapon_Trajectory` class. This is direct current-invocation
reflection authority, not a value scan.

Ghidra independently closes the owner and behavior:

- constructor `FUN_7ff61ca944d0` initializes the complete
  `ATslWeapon_Trajectory` layout, including the known `+0x1188`, `+0x11A0`,
  `+0x11A8`, `+0x1214`, `+0x1238`, `+0x1480`, and `+0x1488` fields, and clears
  the qword beginning at `+0x117C`;
- `FUN_7ff629270368` calls the confirmed trajectory-data accessor
  `FUN_7ff61cb94ef0`, loads four bytes from trajectory data `+0x164`, and stores
  them at weapon `+0x117C` before invoking a weapon virtual; and
- Cheat Engine sees the identical instructions at live `0x7FF7D45145BF` and
  `0x7FF7E0CF0393`, respectively. The base and `WeapKar98k_C` class-default
  objects are readable at `+0x117C`; both currently contain zero, consistent
  with constructor/default state and insufficient by themselves as authority.

The native executable scans are also negative evidence for alternatives. There
are 13 `movss` consumers of `+0x284`; Ghidra/CE classification places every
inspected site in generic coordinate, navigation, collision, or state code,
never the trajectory-weapon layout. `0x284` is within generic `AActor` storage.
`0x3BC` remains the exact reflected `GravityScale` of a different owner. The
only current-build property with the exact trajectory owner/type identity is
the decoded `0x117C` member.

## Tool-session boundary

### Resumed current-build session

| Boundary | Evidence | Status |
|---|---|---|
| Static program | Ghidra `/current-6A6366E0/TslGame_dump.exe`, image base `0x7FF61BF60000`; backing PE timestamp `0x6A6366E0`, `SizeOfImage 0x19E44000`, SHA-256 `21ED094217403FFEA8C843A9CD13F9BB4C5EA740D7E2C935E70AC9AB2F540EEA` | Selected |
| Live module | Cheat Engine bridge v12.0.0, PID `35564`, `TslGame.exe` base `0x7FF7D39E0000`, module size `0x19E44000` | Selected read-only |
| Static/live identity | The first `0x200` PE-header bytes agree byte-for-byte; the Ghidra backing PE and live module have the same timestamp and `SizeOfImage` | Closed for research |
| Baseline publication failure | Manifest records `TrajectoryGravityZ` as a suspicious candidate; generated discovery status is `unsupported` with no emitted value | Reproduced |
| Candidate scan | `+0x284`: 13 executable `movss` candidates, all rejected as wrong-owner behavior; `+0x1134`: 2 displacement candidates, neither exact current reflection identity; `+0x3BC`: 25 displacement candidates and one wrong-owner reflected field; `+0x117C`: one exact-owner reflected property plus constructor/updater closure | Accepted `0x117C` |
| Live reflection | Elevated semantic capture, slot `42260`, property `0x249A3D48490`; selector `0x16`, cipher `0xD82F1D9D`, decoded offset `0x117C`, size four | Unique |
| Static behavior | Ghidra constructor `0x7FF61CA944D0`; updater `0x7FF629270368`; trajectory-data accessor `0x7FF61CB94EF0` | Owner and data flow closed |

The result is accepted for exact GObjects Reflection publication on build
`v2607.1.2.3`. The live class-default zero is deliberately recorded as a
post-selection observation only; the authority is the exact owner/type metadata
and build-matched native data flow.
