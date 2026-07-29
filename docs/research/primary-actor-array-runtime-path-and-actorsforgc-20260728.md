# Primary Actor Array runtime path and `ActorsForGC`

**Date:** 2026-07-28

**Question:** Why is the primary Actors array absent from the generated SDK,
how should it be read after `GWorld` resolves to an exact `Engine.World`, and
where do `CURRENT_LEVEL`, `ACTOR_CONTAINER`, and `ACTORS_ARRAY` originate?

## Result

The primary Actor List is absent from `Engine_classes.h` because it is not an
accepted reflected property in this capture. The reflected `Engine.Level`
aggregate has a `PropertiesSize` of `0x350`; the generator emits only captured
`FProperty` declarations and represents uncovered bytes as padding. In the
generated Level declaration, `0x160..0x1A7` is therefore `pad_160`, not a named
`Actors` field ([generated `ULevel`](../../output/DUMP_CANONICAL/Engine_classes.h#L5395),
[reflection capture](../../src/sdk_dump.rs#L547),
[padding renderer](../../src/sdk_dump.rs#L1516)).

The accepted primary path is instead a current-invocation runtime recipe:

```text
exact UWorld
  + CURRENT_LEVEL 0x228     --Xe--> exact ULevel
  + ACTOR_CONTAINER 0x160   --Xe--> native heap container
  + ACTORS_ARRAY 0x0        --Raw--> TArray header
      data     +0x0         --Raw--> AActor* slots
      count    +0x8
      capacity +0xC
```

Those numbers are proven only for captured build `v2607.1.1.103`, PE timestamp
`0x6A59CC87`, `SizeOfImage = 0x19CE9000`, capture
`capture-47912-1785212117804860100` ([artifact provenance](../../output/sdk-index.json#L1)).
They are not timeless SDK constants. The selected output preserves the split
and complete pointer recipe ([selected aliases](../../output/selected-offsets.rs#L43),
[selected path](../../output/selected-offsets.rs#L70)).

## Why reflection does not contain the primary list

The SDK generator obtains an aggregate's size from `UStruct::PropertiesSize`,
walks `UStruct.ChildProperties`, accepts valid property records, sorts them,
and renders all uncovered ranges as anonymous padding
([capture algorithm](../../src/sdk_dump.rs#L547),
[property collection](../../src/sdk_dump.rs#L587),
[rendering](../../src/sdk_dump.rs#L1516)). It does not infer native C++ members
from readable bytes.

That boundary matters here:

- `UWorld::CurrentLevel` is present as an exact reflected
  `TEncryptedObjectPtr<ULevel>` at `0x228`
  ([generated declaration](../../output/DUMP_CANONICAL/Engine_classes.h#L9477)).
- `ULevel` has no reflected `Actors` property. Its generated declaration shows
  padding beginning at `0x160`; the accepted native-container pointer happens
  to occupy one qword in that gap
  ([Level gap](../../output/DUMP_CANONICAL/Engine_classes.h#L5414)).
- The decoded pointee is a native heap container, not a `UObject`. The detector
  deliberately does not require that container address to exist in `GObjects`
  ([native-container test](../../src/runtime_offsets.rs#L6926)).

Naming that padding `Actors` in the reflected header would therefore convert a
live semantic inference into a false reflection claim. The repository instead
publishes native meaning in a provenance-bound runtime recipe and companion
header; the current companion exposes `NativeActorContainer = 0x160` while
leaving reflected headers unchanged
([runtime companion](../../output/selected-offsets-runtime-sdk.h#L18),
[publisher](../../src/selected_publication.rs#L2268)).

## How to retrieve the primary Actor List after `GWorld`

Start only with the invocation-local pointer already validated as an exact
`/Script/Engine.World`. Then consume the ordered recipe, not three unrelated
flat constants:

1. Read one qword at `world + CURRENT_LEVEL`. Apply the recipe's
   current-invocation Xe transition. The result must be one exact retained
   `Engine.Level` instance with an acyclic retained Outer chain. The detector
   normalizes exact `CurrentLevel` and `PersistentLevel` declarations only when
   they resolve to one offset/live Level; distinct valid Levels are ambiguous
   ([Level selection](../../src/runtime_offsets.rs#L283),
   [normalization policy](../adr/0017-tui-selected-runtime-discovery-targets.md#L89)).
2. Read one qword at `level + ACTOR_CONTAINER`. Apply Xe. The result is the
   native container address; validate it as a canonical readable address, but
   do **not** require a `GObjects` identity
   ([native-gap branch](../../src/runtime_offsets.rs#L656)).
3. Locate the array header at `container + ACTORS_ARRAY`. For this capture that
   is `container + 0`. Read the header's data qword, count dword, and capacity
   dword at the recorded relative offsets. Apply the recorded data-pointer
   recipe; this capture uses Raw
   ([candidate decoder](../../src/runtime_offsets.rs#L5054)).
4. Require `0 < count <= capacity <= 1,048,576`, read exactly `count * 8`
   element slots, and apply one accepted element-pointer recipe to the entire
   cohort. In this capture the elements are Raw. Every non-null element must be
   canonical and resolve through retained `GObjects` to an exact Actor class;
   null tombstones are allowed only within the detector's explicit bound
   ([array predicates](../../src/runtime_offsets.rs#L5118)).
5. Identify the **primary** list, not merely an Actor-looking list: all retained
   Actor entries must be directly owned by the current Level, and element zero
   must be the exact retained `Engine.WorldSettings` owned by that Level
   ([primary discriminator](../../src/runtime_offsets.rs#L1739)).
6. Accept only exactly one complete path. A missing, unreadable, or multiple
   viable result is unavailable/ambiguous and must not be resolved by offset
   order or a familiar value
   ([fail-closed selection](../../src/runtime_offsets.rs#L825)).

Compact consumption pseudocode for the captured recipe is:

```text
level_raw = read_u64(world + 0x228)
level = XeDecrypt(level_raw)
require exact_instance(level, "/Script/Engine.Level")

container_raw = read_u64(level + 0x160)
container = XeDecrypt(container_raw)
require canonical_and_readable(container)

header = container + 0x0
data = read_u64(header + 0x0)       // Raw in this capture
count = read_u32(header + 0x8)
capacity = read_u32(header + 0xC)
require 0 < count <= capacity <= bound

actors = read_u64_array(data, count) // Raw elements in this capture
require primary_level_actor_invariants(actors, level)
```

The last live artifact independently records 115 examined paths, one viable
and accepted path, 129 slots with 128 non-null exact Actors and one tombstone,
an exact `WorldSettings` head, and direct current-Level ownership for all
retained Actors ([accepted record](../../output/sdk-index.json#L2071586),
[validation](../../output/sdk-index.json#L2071635),
[typed edges and geometry](../../output/sdk-index.json#L2071717)).

## Where each published offset comes from

| Name | Captured value | Authority and meaning |
|---|---:|---|
| `CURRENT_LEVEL` | `0x228` | Exact GObjects reflection declaration `Engine::World::CurrentLevel`, normalized against the accepted live World-to-Level edge. It is a World-relative member offset and uses Xe in the accepted recipe ([alias publisher](../../src/selected_publication.rs#L987)). |
| `ACTOR_CONTAINER` | `0x160` | Runtime Semantic Discovery. The detector enumerates pointer-shaped declarations and qword slots proven outside every reflected `ULevel` field, then accepts the unique native container that closes the primary Actor invariants. The gap supplies only a bounded nomination, never the name or value ([candidate enumeration](../../src/runtime_offsets.rs#L656), [relocation test](../../src/runtime_offsets.rs#L7376)). |
| `ACTORS_ARRAY` | `0x0` | Runtime Semantic Discovery of the TArray header **relative to the decoded native container**, not relative to `ULevel`. Complete data/count/capacity and Raw/Xe recipes remain in the path geometry ([runtime alias publisher](../../src/selected_publication.rs#L1245)). |

The values are emitted only when the Actor List runtime target is accepted.
`CURRENT_LEVEL` is a property alias; the two native values are runtime-offset
aliases and are withheld when Actor List discovery fails
([authority policy](../adr/0017-tui-selected-runtime-discovery-targets.md#L100),
[omission test](../../src/selected_publication.rs#L3388)).

## External consumer: numerically compatible, semantically flattened

`../external/src/game/address.rs` currently declares
`ACTORS_ARRAY = 0x160` ([external table](../../../external/src/game/address.rs#L12)).
The consumer reads `current_level + 0x160`, Xe-decrypts that qword, then treats
the decoded address itself as the TArray header: count at `+8`, data at `+0`,
and raw actor slots from the data pointer
([container read/decode](../../../external/src/game/mod.rs#L1824),
[count read](../../../external/src/game/mod.rs#L1917),
[data and slots](../../../external/src/game/mod.rs#L2422)).

That behavior matches the captured recipe, but the constant name collapses two
edges. A generated-recipe consumer should instead express:

```text
container = XeDecrypt(read_u64(level + ACTOR_CONTAINER))
header = container + ACTORS_ARRAY
```

Using generated `ACTORS_ARRAY = 0x0` directly as `level + ACTORS_ARRAY` would be
wrong; using the external `0x160` as a container-relative array offset would
also be wrong.

## The primary list is not `ActorsForGC`

These are distinct runtime targets and ownership shapes:

| Target | Path | Selection meaning |
|---|---|---|
| Primary Actor List | `World -> Level --Xe--> native container -> TArray` | Direct primary Level list, distinguished by exact `WorldSettings` at element zero and direct Level ownership. |
| `ActorsForGC` | `World -> Level -> inline TArray in the post-PropertiesSize Level tail` | Separate GC-exposure cohort; it may equal, overlap, reorder, subset, superset, or differ from the primary list. Similarity is evidence only. |

`ActorsForGC` discovery begins at aligned `ULevel::PropertiesSize`, scans only
the next `0x40` bytes for aligned inline TArray headers, requires exact directly
Level-owned Actor elements, and requires the same field/recipes/geometry/cohort
across two separated epochs. It has its own `ActorsForGc` ID,
`ActorGcArray` role, and UObject-owned array geometry
([algorithm](../../src/runtime_offsets.rs#L943),
[ADR 0023](../adr/0023-publish-native-level-tail-layout-separately.md#L21)).

The current selected manifest requests `root_component` (which closes over the
primary Actor List) but not the optional `actor_gc_list`
([manifest](../../offset-selections.yaml#L3)). Consequently the current runtime
companion publishes only `ULevelPrimaryActorRuntimeLayout`; it has no accepted
`ULevelRuntimeLayout::ActorsForGC` value. A familiar proposed value such as
`0x358` must not be substituted. When a future live capture uniquely accepts
the GC target, publication will derive `ActorsForGC` from that separate recipe
([runtime SDK publication](../../src/selected_publication.rs#L2254)).

Tests enforce the separation: the primary container may be absent from
`GObjects` ([native-container test](../../src/runtime_offsets.rs#L6926)); its
field may relocate within an SDK gap without a source numeric oracle
([gap-relocation test](../../src/runtime_offsets.rs#L7376)); and a separately
relocated inline tail array is discovered as `ActorsForGc` without replacing
the primary path ([GC-tail test](../../src/runtime_offsets.rs#L7065)).
