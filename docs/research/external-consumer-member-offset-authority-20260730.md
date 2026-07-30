# External-consumer member-offset authority for TslGame v2607.1.2.3

Date: 2026-07-30 (Asia/Jakarta)

## Question

How does `../external` actually consume the following values, which ones are
already supported by current Dumper authority, and which values can safely be
added to `offset-selections.yaml`?

```text
LOCAL_PLAYER        0x58
ACTORS_ARRAY        0x50
PLAYER_CONTROLLER   0x38

TIME_SECONDS        0x9A0
TIME_TILL_EXPLOSION 0x844
EXPLODE_STATE       0x648
TRAINING_MAP_GRID   0x5E0
RECENTLY_RENDERED   0xBE8
MORTAR_ROTATION     0x538
MORTAR_ENTITY       0xC0
```

## Result

Three of the seven gameplay/private names are now exact Property Offset
selectors:

- `TIME_TILL_EXPLOSION = 0x844` is
  `TslGame::TslProjectile::TimeTillExplosion`.
- `TRAINING_MAP_GRID = 0x5E0` is
  `TslGameMode::TslTrainingWorldMapWidget::TrainingMapGrid`.
- `RECENTLY_RENDERED = 0xBE8` selects the reflected
  `Engine::SkinnedMeshComponent::*678dbccd73` bitfield after the native render
  update data flow proves that this opaque property is mask `0x04`.

The first two selectors already existed in the manifest
([manifest](../../offset-selections.yaml#L327)), resolve in the current SDK,
and are emitted with exact declaration paths
([selected provenance](../../output/2607.1.2.3/selected-offsets-provenance.json#L4298)).
This research adds the owner-qualified `RECENTLY_RENDERED` exact path; the
selector publishes the member offset, while this note retains its required
packed-bool mask.

Two more names have owner- and behavior-closed **static native** evidence but
no reflected declaration:

- `TIME_SECONDS = 0x9A0` is the `UWorld` float used by the render-recency
  calculation.
- `MORTAR_ROTATION = 0x538` is the first float in the native `FRotator` updated
  by the callback bound to `MortarRotatePitch` on `ATslMortarPawn`.

These are not reflected properties, so that proof does not turn them into
`exact_path` selectors. Their publication needs an authority-bearing native
field representation/detector that retains owner, type, static
data-flow, and build identity.

The first three values are also already recovered, but they are Runtime
Semantic Discovery results rather than reflected properties. `LOCAL_PLAYER` is
a legacy name for the `LOCAL_PLAYERS` array field, `ACTORS_ARRAY = 0x50` is a
legacy flattened name for `ACTOR_CONTAINER`, and `PLAYER_CONTROLLER = 0x38` is
the LocalPlayer-to-PlayerController runtime edge. Their typed recipes are
already selected and published
([selected Rust](../../output/2607.1.2.3/selected-offsets.rs#L98),
[runtime provenance](../../output/2607.1.2.3/selected-offsets-provenance.json#L1524)).

`EXPLODE_STATE` and `MORTAR_ENTITY` remain **unresolved**.
The current consumer's sole use among them is an untyped `u32` read of
`EXPLODE_STATE` from a projectile candidate
([consumer read](../../../external/src/game/mod.rs#L3158)). A historical
application snapshot corroborates that the field belongs to a projectile and
is intended to be a one-byte `EProjectileExplodeState`, but its numeric value
comes from an unavailable localhost offset feed and the read value is never
used behaviorally. The current SDK puts the proposed values in unreflected
padding or an ownerless coordinate. No current-build owner-qualified native
data flow or live state transition ties either proposed numeric coordinate to
that identity. They must remain unresolved and must not be added as
`exact_path` selectors.

## Evidence boundary

The SDK index and selected artifacts used here belong to one exact capture:
TslGame `v2607.1.2.3`, PE timestamp `0x6A6366E0`, image size `0x19E44000`,
capture `capture-24760-1785344742020047700`
([SDK identity](../../output/2607.1.2.3/sdk-index.json#L3),
[selected identity](../../output/2607.1.2.3/selected-offsets-provenance.json#L7)).
The Ghidra program was `TslGame_dump.exe`, image base `0x7FF61BF60000`, with the
same timestamp-derived current-build dump. Cheat Engine was attached read-only
to live `TslGame.exe` PID 5616 at module base `0x7FF7D39E0000`, module size
`0x19E44000` as reported by the CE module API. The live module size therefore
matches the captured PE `SizeOfImage`; the CE session is still corroboration of
loaded code bytes rather than a substitute for the complete capture identity
gate.

No Cheat Engine write, injected call, debugger mutation, or memory-record
creation was performed. CE read the decrypt-routine pointer from
`base + XENUINE_DECRYPT` and the encrypted World value from `base + UWORLD`, but
this research did not execute or emulate the current XeDecrypt routine.
Consequently it does **not** claim a
fresh CE walk of the live World/Player/Actor object graph. The accepted runtime
recipes below come from the build-matched current-invocation capture, while CE
is used only to confirm selected machine bytes in the loaded image.

## What the external consumer really does

### Local player and controller

The consumer's constant table calls the GameInstance member `LOCAL_PLAYER`
([constant](../../../external/src/game/address.rs#L16)), but
`update_main_addresses()` shows the actual shape:

1. It reads and Xe-decrypts `World + GAME_INSTANCE`
   ([read and decode](../../../external/src/game/mod.rs#L1514)).
2. It reads a **raw TArray data pointer** at `GameInstance + 0x58`, then reads
   element zero from that pointer and Xe-decrypts that element as the
   `ULocalPlayer *` ([array-field read](../../../external/src/game/mod.rs#L1609),
   [element read/decode](../../../external/src/game/mod.rs#L1625)).
3. It reads and Xe-decrypts `LocalPlayer + 0x38` as the PlayerController
   ([controller edge](../../../external/src/game/mod.rs#L1665)).

The selected catalog records exactly the same structure: `LOCAL_PLAYERS = 0x58`
is a native array-field edge and `PLAYER_CONTROLLER = 0x38` is a native Xe
pointer edge
([published recipe](../../output/2607.1.2.3/selected-offsets.rs#L102),
[controller provenance](../../output/2607.1.2.3/selected-offsets-provenance.json#L1801)).
The normative contract therefore says `LOCAL_PLAYER` can only be a deprecated
compatibility alias of `LOCAL_PLAYERS`; it never means element zero or a scalar
member ([domain rule](../CONTEXT.md#L493)).

### Primary actor list

The consumer reads the qword at `CurrentLevel + 0x50`, Xe-decrypts it, then
treats the decoded address itself as a native TArray header: data is at `+0`,
count is at `+8`, and elements are raw 8-byte pointers
([container read](../../../external/src/game/mod.rs#L2017),
[count read](../../../external/src/game/mod.rs#L2110),
[data read](../../../external/src/game/mod.rs#L2173)).

The current catalog intentionally splits that flattened legacy name into:

```text
Level + ACTOR_CONTAINER 0x50 --Xe--> native container
container + ACTORS_ARRAY 0x0 --Raw--> TArray header
header + 0x0                    --> data
header + 0x8                    --> count
header + 0xC                    --> capacity
```

That split is present both in generated code
([actor recipe](../../output/2607.1.2.3/selected-offsets.rs#L103)) and typed
provenance
([two runtime aliases](../../output/2607.1.2.3/selected-offsets-provenance.json#L1537)).
The repository reserves `ACTORS_ARRAY` for the header *inside* the decoded
container and names the Level member `ACTOR_CONTAINER`
([domain rule](../CONTEXT.md#L576)). Thus copying the consumer's
`ACTORS_ARRAY = 0x50` into a canonical selector would collapse two different
coordinates and silently break generated consumers.

The existing External Consumer Coverage Contract already represents both legacy
mappings numerically-free: `LOCAL_PLAYER` uses `local_players_array` and the
flattened Actors entry uses `actor_list_split`
([coverage entries](../../offset-selections.yaml#L926)).

## Gameplay/private field assessment

| Requested name | Proposed value | Owner/shape established by primary evidence | Status for `offset-selections.yaml` |
|---|---:|---|---|
| `TIME_SECONDS` | `0x9A0` | Reflection shows `UWorld + 0x9A0` inside `pad_998[0x18]` ([UWorld layout](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L9495)). Targeted Ghidra data flow closes the native identity: `FUN_7ff61c368248` obtains World from the component, reads float `[World+0x9A0]`, subtracts `1.0`, and compares it with the component's inherited float at `+0x76C`. | **Statically proved native field, not a reflected selector.** Preserve `UWorld`, `f32`, use-site, and build identity in a native authority record; do not invent an `exact_path`. |
| `TIME_TILL_EXPLOSION` | `0x844` | Exact float property on `ATslProjectile`, adjacent to `PreExplosionTime`, with an `OnRep_TimeTillExplosion` function ([SDK class](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L8180)). The consumer reads it as `f32` from each projectile candidate ([consumer](../../../external/src/game/mod.rs#L3146)). | **Proved and already selected.** Keep the existing `TslGame::TslProjectile::TimeTillExplosion` exact path. |
| `EXPLODE_STATE` | `0x648` | Current consumer reads a `u32` at the same candidate address, while the historical application reads an `EProjectileExplodeState` directly from a classified projectile actor; that enum is explicitly `uint8_t`. This corroborates owner and intended type, not the proposed number or the current consumer's four-byte width. In the current SDK, `ATslProjectile + 0x648` is within `pad_640[0xC]`; the next reflected integer is at `0x64C` ([SDK class](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L8143)). | **Unresolved native/private field.** Application-path/type corroboration only; requires a native-field detector or owner-qualified instruction/data-flow proof and live state-transition validation. |
| `TRAINING_MAP_GRID` | `0x5E0` | Exact `UMapGridWidget *` property on `UTslTrainingWorldMapWidget` ([SDK class](../../output/2607.1.2.3/DUMP_CANONICAL/TslGameMode_classes.h#L8065)). A different owner, `TslWorldMapTrainingInfoWidget`, has another property with the same name at `0x480`, so the owner is essential ([second declaration](../../output/2607.1.2.3/DUMP_CANONICAL/TslGameMode_classes.h#L8127)). | **Proved and already selected.** Keep the owner-qualified exact path. |
| `RECENTLY_RENDERED` | `0xBE8`, mask `0x04` | `USkinnedMeshComponent + 0xBE8` contains three opaque reflected bitfields with masks `0x01`, `0x02`, and `0x04` ([SDK class](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L8549)). The same targeted Ghidra function sets/clears exactly bit `0x04` from the `World.TimeSeconds - 1.0` comparison and later tests exactly that bit. This closes the third SDK bit `*678dbccd73`, not the whole byte. | **Proved and selected by exact path.** The selection emits offset `0xBE8`; consumers must retain mask `0x04`. |
| `MORTAR_ROTATION` | `0x538` | `ATslMortarPawn` reflection ends its named SpringArm pointer at `0x538` and emits the following native bytes as padding ([SDK class](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L6566)). Ghidra binds `MortarRotatePitch` to callback `0x7FF6291D71B4`; that callback reads/writes `+0x538`, then loads `+0x53C/+0x540` and normalizes all three floats as a rotator. | **Statically proved native `FRotator`, not a reflected selector.** Requires a native authority record before publication. |
| `MORTAR_ENTITY` | `0xC0` | No owner or access path is present in either external source. The historical application contains mortar names/classification only and no `MortarEntity` key/read or relevant `+0xC0` access. `0xC0` is below the `ATslMortarPawn` derived-member start (`APawn` ends at `0x478`), so it cannot be selected as a direct `TslMortarPawn` declaration merely by matching the number ([mortar class](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L6566)). | **Unresolved coordinate.** Negative cross-consumer evidence only; first identify whether this is an inherited UObject member, a native helper-struct member, or an application-side entity record. |

## Historical `kaka code` application-path corroboration

The local `E:\E-Xenon\PUBG\kaka code` snapshot supplies a second consumer path,
but not current-build authority. `Hack` reads and Xe-decrypts `CurrentLevel`,
then obtains the Actors container through the configured `Actors` coordinate
([world-to-actors path](<../../../../PUBG/kaka code/Source/Hack/Hack.h#L78>)).
`Actors::Update` reads that address as a `TArray<uint64_t>` and enumerates its
elements ([TArray enumeration](<../../../../PUBG/kaka code/Source/Hack/Actors.h#L46>));
when an element is classified as `EntityType::Project`, it stores the actor
address in `ProjectInfo.Entity` and publishes it to the projectile cache
([project classification](<../../../../PUBG/kaka code/Source/Hack/Actors.h#L154>),
[cache publication](<../../../../PUBG/kaka code/Source/Hack/Actors.h#L205>)).

`Projects::Update` retrieves those records and reads `TimeTillExplosion` and
`ExplodeState` directly from `ProjectInfo.Entity + configured offset`
([project reads](<../../../../PUBG/kaka code/Source/Hack/Projects.h#L37>)). The
destination member is declared `EProjectileExplodeState`
([project record](<../../../../PUBG/kaka code/Source/Common/Data.h#L423>)), and
that enum has the explicit underlying type `uint8_t`
([enum declaration](<../../../../PUBG/kaka code/Source/Utils/Engine.h#L143>)).
This is useful owner/type corroboration for `EXPLODE_STATE`, and it exposes a
width mismatch: the current Rust consumer reads `u32`, whereas this application
requests one enum byte. It does not close behavior. The only exact-identifier
occurrences are the enum, record field, offset loader, and scatter read; unlike
`TimeTillExplosion`, which is compared and cached later in the update
([timer behavior](<../../../../PUBG/kaka code/Source/Hack/Projects.h#L53>)),
`ExplodeState` is never branched on or otherwise consumed.

Nor does this snapshot prove `EXPLODE_STATE = 0x648`. At startup, `Hack::Init`
calls `Offset::Sever_Init`
([initialization](<../../../../PUBG/kaka code/Source/Hack/Hack.h#L376>)), which
downloads `http://localhost/offset.txt` into a buffer
([unavailable feed](<../../../../PUBG/kaka code/Source/Common/Offset.h#L144>))
and extracts the two numeric coordinates by name
([offset extraction](<../../../../PUBG/kaka code/Source/Common/Offset.h#L300>)).
That payload is not in the snapshot, and a bounded source search found no
relevant literal `0x648`; consequently the application does not independently
establish the proposed number.

The same bounded search found no `MortarEntity` offset key, read path, or
relevant `+0xC0` access. The only useful mortar hits are classification/name
records such as `WeapMortar_C`
([weapon classification](<../../../../PUBG/kaka code/Source/Common/Entitys.cpp#L371>))
and `MortarPawn_C` ([name map](<../../../../PUBG/kaka code/map.h#L92>)). This is
negative evidence only: it provides no owner or coordinate semantics for
`MORTAR_ENTITY`.

Finally, the apparently ambiguous displayed timestamp `10/11/2025` was resolved
with PowerShell's invariant `LastWriteTime:o`: the inspected source files are
dated `2025-11-10T18:59:52+07:00` (with `Engine.h` one second later). This makes
the snapshot historical application evidence, not authority for TslGame
`v2607.1.2.3`.

## Ghidra and Cheat Engine corroboration

The owner/behavior closure for `TIME_SECONDS` and `RECENTLY_RENDERED` comes from
the single targeted Ghidra function `FUN_7ff61c368248`, not from ranking raw
displacement matches. Its decompilation performs this operation:

```text
world = component->GetWorld-like path
cutoff = *(float *)(world + 0x9A0) - 1.0
recent = *(float *)(component + 0x76C) > cutoff
component[0xBE8].bit_04 = recent
...
if (component[0xBE8].bit_04) { ... }
```

The SDK independently places the compared `+0x76C` float in inherited
`UPrimitiveComponent` storage
([primitive layout](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L7741))
and the written/tested `+0xBE8` mask `0x04` bit in
`USkinnedMeshComponent`
([skinned layout](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L8570)).
The relevant static instructions are:

```text
0x7FF61C368392  F3 0F 10 80 A0 09 00 00  movss xmm0,[rax+0x9A0]
0x7FF61C36839F  8B 83 E8 0B 00 00        mov eax,[rbx+0xBE8]
0x7FF61C3683AD  0F 2F 83 6C 07 00 00     comiss xmm0,[rbx+0x76C]
0x7FF61C3683C0  89 8B E8 0B 00 00        mov [rbx+0xBE8],ecx
0x7FF61C36840A  F6 83 E8 0B 00 00 04     test byte ptr [rbx+0xBE8],0x04
```

Read-only CE disassembly at the rebased live addresses reproduced every byte:

```text
0x7FF7D3DE8392  movss xmm0,[rax+0x9A0]
0x7FF7D3DE839F  mov eax,[rbx+0xBE8]
0x7FF7D3DE83AD  comiss xmm0,[rbx+0x76C]
0x7FF7D3DE83C0  mov [rbx+0xBE8],ecx
0x7FF7D3DE840A  test byte ptr [rbx+0xBE8],0x04
```

This live byte parity binds the targeted static proof to the loaded build. It
does not replace a future dynamic observation showing the bit change as a mesh
crosses the one-second render threshold, but the owner, coordinate, mask, and
calculation are no longer ambiguous.

For contrast, full-program scalar searches for `0x9A0` and `0x844` returned
many unrelated float, integer, qword, stack, and virtual-call operands. A number
becomes useful only after receiver/data-flow closure such as the function above,
or exact GObjects Reflection closure such as
`TslProjectile::TimeTillExplosion`.

CE also read the current qwords at the published storage locations:

```text
base + 0x10530E28 (decrypt-routine pointer) = 0x00007FF48A860FA6
base + 0x11EBE2A8 (encrypted World storage) = 0x08007FF5BAF7AE0E
```

The second value is visibly not a canonical `UWorld *`. This is expected for an
Xe storage edge and reinforces that a raw pointer-chain read cannot validate
`LOCAL_PLAYERS`, `ACTOR_CONTAINER`, or `PLAYER_CONTROLLER`; the current
XeDecrypt transition and semantic terminal checks are part of the authority.

The mortar proof follows a second bounded path. Ghidra's registration sequence
binds the exact `MortarRotatePitch` string to callback `0x7FF6291D71B4`. Inside
that callback, the owner register is read and written as three contiguous
floats:

```text
0x7FF6291D76EC  movss xmm3,[rbx+0x538]
0x7FF6291D76FB  movss [rbx+0x538],xmm3
0x7FF6291D770A  movss xmm0,[rbx+0x53C]
0x7FF6291D7712  movss xmm2,[rbx+0x540]
0x7FF6291D7777  movss [rbx+0x53C],xmm0
0x7FF6291D777F  movss [rbx+0x540],xmm1
```

The intervening packed arithmetic normalizes the three angles, and the
callback also clamps the first component against adjacent mortar limits at
`+0x4E4/+0x4E8`. Read-only CE disassembly reproduced the same bytes at live
`0x7FF7E0C576EC` through `0x7FF7E0C5777F`. Together with the registered
`TslMortarPawn` size `0x570` and the SDK's opaque `+0x538` span, this closes the
owner, coordinate, and `FRotator` shape without pretending it is reflected.

## Rejected and historical mappings

The repository's older input list contains different values for four of the
same names: `TimeSeconds = 0x954`, `RecentlyRendered = 0xBD8`,
`MortarRotation = 0x540`, and `MortarEntity = 0xA8`
([historical input](../../target_offset.txt#L194)). These are useful stale-value
oracles, not authority. The new numbers changing without any owner-qualified
derivation is further reason to reject numeric carry-forward.

Also rejected:

- selecting `LOCAL_PLAYER` as a singular pointer at `GameInstance + 0x58`;
- publishing canonical `ACTORS_ARRAY = 0x50` instead of the typed
  `ACTOR_CONTAINER 0x50 -> ACTORS_ARRAY 0x0` recipe;
- selecting `EXPLODE_STATE` from a name/value pair even though reflection shows
  only padding at the byte;
- publishing `RECENTLY_RENDERED` as the whole byte, mask `0x01`, or mask `0x02`;
  the targeted native data flow closes mask `0x04` specifically;
- treating the static `MORTAR_ROTATION` proof as GObjects Reflection authority;
  the current selector grammar cannot represent its native `FRotator` field;
- treating `MORTAR_ENTITY = 0xC0` as a `TslMortarPawn` property without proving
  the coordinate owner.

## Safe manifest action

One new `exact_path` entry is justified by combined Reflection and native
behavior evidence: `RECENTLY_RENDERED` selects the reflected
`Engine::SkinnedMeshComponent::*678dbccd73` property. Its required bool mask is
`0x04`.

- Preserve the existing `TIME_TILL_EXPLOSION` and `TRAINING_MAP_GRID` selectors.
- Preserve the selected PlayerController and Actor List Runtime Path Recipes and
  their existing compatibility mappings.
- Record `TIME_SECONDS` as the current-build native `UWorld` float and
  `MORTAR_ROTATION` as the current-build native `ATslMortarPawn` rotator only in
  an authority type that can preserve the targeted Ghidra data flow and exact
  build binding. The present reflection-selector grammar cannot express either
  fact faithfully.
- Represent `EXPLODE_STATE` and `MORTAR_ENTITY` as typed
  unresolved external requirements if external coverage must enumerate them;
  do not emit numeric placeholders.
- Promote either unresolved coordinate only after one bounded discovery procedure records
  the owner, coordinate kind, type/bit mask, native use-site semantics, live
  observations, uniqueness/ambiguity accounting, and exact build/capture
  provenance. That follows the repository rule that an external coverage entry
  may classify an unresolved requirement but may not contain a fallback number
  ([coverage policy](../CONTEXT.md#L901)).
