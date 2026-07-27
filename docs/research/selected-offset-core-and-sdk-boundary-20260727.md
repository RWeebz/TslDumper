# Selected-offset, Core Catalog, and SDK authority boundary research

**Date:** 2026-07-27

**Status:** Research only. No source, test, configuration, generated-artifact, or graph implementation was changed.

**Scope:** Explain why `output-selected-process-20260727-225645-skip-data/offsets.rs` lacks `XENUINE_DECRYPT`, `UWORLD`, `GNAMES`, `CHUNK_SIZE`, and `GOBJECTS`; determine what can genuinely come from the captured SDK; and use the actor and World ownership paths as the concrete examples.

## Conclusion

The five Core symbols were not absent from discovery. They were omitted because the examined `offsets.rs` is a **caller-selected Offset Catalog** written under the filename reserved by convention for the fixed **Core Offset Catalog**. The file identifies itself as selected output ([artifact](../../output-selected-process-20260727-225645-skip-data/offsets.rs#L1)), its provenance is selected schema 7 ([provenance](../../output-selected-process-20260727-225645-skip-data/offsets-provenance.json#L1)), and the selected publisher is explicitly separate from the fixed five-symbol catalog ([selected_publication.rs](../../src/selected_publication.rs#L1)).

The current `sdk-index.json` already contains unique accepted semantic records for all five Core outputs. `XENUINE_DECRYPT`, `GNAMES`, `CHUNK_SIZE`, and `GOBJECTS` are bootstrap-semantic facts stored in that index; `UWORLD` is the module-relative result of runtime GWorld discovery. They are not ordinary reflected C++ member offsets. The fixed publisher consumes those records and emits exactly those five names ([runtime_publication.rs](../../src/runtime_publication.rs#L330), [runtime_publication.rs](../../src/runtime_publication.rs#L470), [runtime_publication.rs](../../src/runtime_publication.rs#L1638)).

The selected artifact also contains the accepted ownership and actor values inside typed recipes, even though several planned flat aliases are absent. For example, `CAMERA_MANAGER_RECIPE` contains `GameInstance = 0xA70`, `LocalPlayers = 0x50`, and `PlayerController = 0x38` ([offsets.rs](../../output-selected-process-20260727-225645-skip-data/offsets.rs#L65)); the actor recipe contains `CurrentLevel = 0x228`, native actor container `0x160`, and array field `0x0` ([offsets.rs](../../output-selected-process-20260727-225645-skip-data/offsets.rs#L72)). That is a selected-publication seam, not a failed runtime discovery.

## Reproduction and acceptance check

The exact read-only symptom check was:

```powershell
$artifact = 'output-selected-process-20260727-225645-skip-data/offsets.rs'
$required = @('XENUINE_DECRYPT','UWORLD','GNAMES','CHUNK_SIZE','GOBJECTS')
$text = Get-Content -Raw -LiteralPath $artifact
$missing = @($required | Where-Object { $text -notmatch "(?m)^pub const $($_)\b" })
if ($missing.Count -gt 0) {
    "RED: missing required Core Offset Catalog symbols: $($missing -join ', ')"
    exit 1
}
'GREEN: all required Core Offset Catalog symbols are present'
```

Observed result, exit code `1`:

```text
RED: missing required Core Offset Catalog symbols: XENUINE_DECRYPT, UWORLD, GNAMES, CHUNK_SIZE, GOBJECTS
```

The green condition is the same command exiting `0` against a future artifact intentionally produced by the fixed Core publisher. It was **not run to green** because this session performed no implementation or artifact regeneration. A stronger future acceptance check should also require fixed provenance keys `XENUINE_DECRYPT`, `UWORLD`, `GNAMES`, `CHUNK_SIZE`, and `GOBJECTS`, whose schema is defined by `OffsetsProvenance` ([runtime_publication.rs](../../src/runtime_publication.rs#L330)).

A separate read-only check against the captured SDK index did run green for all five accepted facts. This proves the discovery records are present, but it is deliberately not treated as a green result for the malformed/misnamed Rust publication:

```text
XENUINE_DECRYPT=True
GNAMES=True
CHUNK_SIZE=True
GOBJECTS=True
UWORLD=True
GREEN: all five core facts are accepted in sdk-index.json
```

## Answers

### 1. Why are the five symbols missing?

The immediate, proven cause is artifact type. The file header says “Generated selected offsets” ([offsets.rs](../../output-selected-process-20260727-225645-skip-data/offsets.rs#L1)); its sibling provenance begins with `schema_version: 7`, `authority_model`, `request`, `availability`, `layout`, and `items` ([offsets-provenance.json](../../output-selected-process-20260727-225645-skip-data/offsets-provenance.json#L1)), exactly matching `SelectedOffsetCatalog` ([selected_publication.rs](../../src/selected_publication.rs#L29)). The selected resolver emits FName decoder functions, manifest reflection aliases, canonical aliases, runtime aliases, and requested target recipes ([selected_publication.rs](../../src/selected_publication.rs#L415)); it does not call the Core resolver.

The detached `offset-generator` accepts an arbitrary `--output` path, although its default is `output/selected-offsets.rs` ([main.rs](../../src/main.rs#L205)), and passes that path directly to the selected publisher ([main.rs](../../src/main.rs#L630)). The selected publisher derives sibling names from the supplied stem, so an output named `offsets.rs` also yields `offsets-provenance.json` and `offsets-discovery-report.json` ([selected_publication.rs](../../src/selected_publication.rs#L1821)).

**Inference:** an exact invocation history was not retained, but the content, schemas, filenames, and later timestamps are consistent with a selected-publication invocation targeting `.../offsets.rs`, thereby replacing or occupying the fixed Core filenames. This collision mechanism is strongly supported; the exact command that caused it is not proven.

By contrast, the full semantic `--generate` route calls `runtime_publication::generate_artifacts_with_candidates` and labels its result the fixed Core Catalog ([main.rs](../../src/main.rs#L451)). That publisher always chooses `offsets.rs`, `offsets-provenance.json`, and `offsets-discovery-report.json` within its output directory ([runtime_publication.rs](../../src/runtime_publication.rs#L2193)).

### 2. What authority supplies each missing symbol?

The current index is schema 13 with `authority_model.kind = current_invocation_semantic`. Its accepted records contain:

| Output | Exact artifact evidence | Value/type | Authority |
|---|---|---:|---|
| `XENUINE_DECRYPT` | `$.bootstrap_discoveries[?(@.id=="decrypt")].evidence.outcome.detail.value.routine_storage_rva` | `0x1047DA28` scalar RVA | Bootstrap semantic discovery |
| `GNAMES` | `$.bootstrap_discoveries[?(@.id=="g_names")].evidence.outcome.detail.value` | storage `0x12082ED0` plus typed root operations and geometry | Bootstrap semantic discovery |
| `CHUNK_SIZE` | `$.bootstrap_discoveries[?(@.id=="g_names")].evidence.outcome.detail.value.chunk_size` | `0x41C8` | Same GNames bootstrap record |
| `GOBJECTS` | `$.bootstrap_discoveries[?(@.id=="g_objects")].evidence.outcome.detail.value` | storage `0x11DBACE0`, count delta `8`, Xe array pointer, stride `0x18` | Bootstrap semantic discovery |
| `UWORLD` | `$.runtime_discoveries[?(@.id=="g_world")].outcome.detail.value` | module RVA `0x11DFA228` | Runtime semantic discovery |

These JSONPaths refer to the captured [sdk-index.json](../../output-selected-process-20260727-225645-skip-data/sdk-index.json). Each outcome is `unique`. The fixed resolver requires unique Decrypt, GNames, GObjects, and GWorld records ([runtime_publication.rs](../../src/runtime_publication.rs#L470)), derives `CHUNK_SIZE` from the accepted GNames record, and builds typed GNames/GObjects recipes ([runtime_publication.rs](../../src/runtime_publication.rs#L545)). The project’s normative contract likewise defines the Core Catalog as exactly these five outputs and specifies that `GNAMES` and `GOBJECTS` are recipes rather than plain offsets ([CONTEXT.md](../CONTEXT.md#L647)).

Therefore “find them from the SDK” has two meanings. If SDK means the persisted `sdk-index.json`, the information is already there. If SDK means reflected declarations in the generated C++ headers, these four bootstrap facts and the GWorld module storage are outside that authority and must not be invented from property names.

### 3. Can `UWORLD` be recovered by traversing all objects at runtime?

The GObjects walk is necessary but not sufficient. It finds the exact `/Script/Engine.World` class and the retained live objects whose class pointer equals it ([gworld.rs](../../src/gworld.rs#L58)). This provides one or more live `UWorld` **object addresses**. `UWORLD`, however, is the module-relative RVA of the encrypted GWorld **storage slot**; the distinction is normative ([CONTEXT.md](../CONTEXT.md#L647)).

The existing production detector obtains catalog-authorized direct-store targets, reads each storage, Xe-decrypts it, and accepts exactly one target whose decoded value is a retained exact World identity ([gworld.rs](../../src/gworld.rs#L231), [gworld.rs](../../src/gworld.rs#L257)). It intentionally has no broad writable-section fallback. Thus walking the whole GObjects array can identify a World, but it cannot by itself prove which module storage owns the encrypted GWorld pointer. The current pipeline already performs the correct combination: retained GObjects identities plus bounded direct-store candidates.

The two-phase live capture also already uses the selected World address to run actor and ownership discovery after GWorld selection ([live_capture.rs](../../src/live_capture.rs#L467), [live_capture.rs](../../src/live_capture.rs#L561)). No new “traverse everything and guess UWORLD” mechanism is warranted by this artifact.

### 4. Which required path members actually exist in the captured SDK?

The captured headers prove `Engine::World::CurrentLevel` at `0x228` as `TEncryptedObjectPtr<ULevel>` ([raw header](../../output-selected-process-20260727-225645-skip-data/DUMP/Engine_classes.h#L9468), [canonical header](../../output-selected-process-20260727-225645-skip-data/DUMP_CANONICAL/Engine_classes.h#L9477)). This exact declaration legitimately emits `CURRENT_LEVEL` ([offsets.rs](../../output-selected-process-20260727-225645-skip-data/offsets.rs#L44)).

The same headers do **not** expose the accepted ownership members under the required owners:

- `Engine::World` has padding from `0xA68` through the accepted `GameInstance = 0xA70`, before `Levels` at `0xA90` ([raw header](../../output-selected-process-20260727-225645-skip-data/DUMP/Engine_classes.h#L9503)).
- `Engine::GameInstance` has `pad_50`, covering the accepted `LocalPlayers = 0x50` ([raw header](../../output-selected-process-20260727-225645-skip-data/DUMP/Engine_classes.h#L4271)).
- `Engine::LocalPlayer` inherits `UPlayer` ([raw header](../../output-selected-process-20260727-225645-skip-data/DUMP/Engine_classes.h#L5612)), while `UPlayer` has padding covering accepted `PlayerController = 0x38` ([raw header](../../output-selected-process-20260727-225645-skip-data/DUMP/Engine_classes.h#L7544)).

The runtime ownership detector first tries exact SDK declarations, then uses bounded unreflected qword gaps when those declarations are absent ([runtime_offsets.rs](../../src/runtime_offsets.rs#L2458), [runtime_offsets.rs](../../src/runtime_offsets.rs#L3027)). The accepted index records are `GameInstance = 0xA70`, `LocalPlayers = 0x50` with array geometry `0/8/C`, and `PlayerController = 0x38`; their shared report anchor explicitly labels all three roles “SDK-gap-nominated unreflected” ([offsets-discovery-report.json](../../output-selected-process-20260727-225645-skip-data/offsets-discovery-report.json#L78)). These values are runtime-semantic discoveries bounded by SDK layout gaps, not reflection aliases.

### 5. What does the Actors example establish?

There are two distinct SDK-related actor paths, and name matching must not collapse them.

The headers contain a reflected `Engine::Level::ActorCluster` pointer at `0x1E0` ([raw header](../../output-selected-process-20260727-225645-skip-data/DUMP/Engine_classes.h#L5425)). Its raw obfuscated target class contains `TArray<AActor*> Actors` at `0x30` ([raw header](../../output-selected-process-20260727-225645-skip-data/DUMP/Engine_classes.h#L12000)). Those are genuine exact declarations, but they are not the accepted primary actor-list path in this capture.

The selected runtime record instead proves:

```text
World + 0x228 --Xe--> Level
Level + 0x160 --Xe--> native actor container
container + 0x0 --raw--> TArray<AActor*>
array geometry: data +0x0, count +0x8, capacity +0xC
```

That exact typed recipe is published in the artifact ([offsets.rs](../../output-selected-process-20260727-225645-skip-data/offsets.rs#L72)). The detector anchors the reflected `CurrentLevel` edge, tests declaration-backed container arrays, and also considers only bounded SDK-gap locations for an unreflected native container ([runtime_offsets.rs](../../src/runtime_offsets.rs#L293)). It accepts exactly one complete traversal and records that the primary array begins with exact `Engine.WorldSettings` and every retained Actor is directly owned by the current Level ([runtime_offsets.rs](../../src/runtime_offsets.rs#L868); corresponding artifact predicates at [offsets-discovery-report.json](../../output-selected-process-20260727-225645-skip-data/offsets-discovery-report.json#L275)).

So Actors demonstrates the intended boundary: SDK reflection nominates exact declarations and bounds gaps; current live semantics decides which complete path is the primary actor collection. The reflected `ActorCluster -> Actors` spelling is evidence for another structure, not authority to replace the accepted native `0x160 -> 0x0` path.

#### Exact current-build trace after `CurrentLevel`

The accepted current-build traversal is unambiguous:

```text
UWorld + 0x228 --current-invocation Xe--> ULevel
ULevel + 0x160 --current-invocation Xe--> native actor container
native actor container + 0x0 --raw--> TArray<AActor*> header
header: data +0x0 (raw), count +0x8, capacity +0xC; elements raw
```

The current index records `actors_array` as `unique`, with `level_to_container_offset = 352 (0x160)`, `array_field_offset = 0`, and `0/8/12` data/count/capacity geometry ([sdk-index.json](../../output-selected-process-20260727-225645-skip-data/sdk-index.json#L2033724)). Its typed path records the World-to-Level edge at `552 (0x228)` as Xe/UObject, the Level-to-native-container edge at `352 (0x160)` as Xe/native-container, and the container-to-array edge at `0` as raw/array ([sdk-index.json](../../output-selected-process-20260727-225645-skip-data/sdk-index.json#L2033854)); the array record explicitly marks both data and element recipes raw ([sdk-index.json](../../output-selected-process-20260727-225645-skip-data/sdk-index.json#L2033887).) Selection examined 115 candidates and accepted the sole viable path ([sdk-index.json](../../output-selected-process-20260727-225645-skip-data/sdk-index.json#L2033746)). The live header held count `129`, with 128 exact Actor identities and one bounded tombstone; the first element was exact `WorldSettings`, and all 128 retained Actors were directly owned by the current `ULevel` ([sdk-index.json](../../output-selected-process-20260727-225645-skip-data/sdk-index.json#L2033773)).

Only the first edge is a reflected SDK declaration. The generated header exposes `UWorld::CurrentLevel` at `0x228` ([Engine_classes.h](../../output-selected-process-20260727-225645-skip-data/DUMP/Engine_classes.h#L9468)). In `ULevel`, however, `0x160..0x1A7` is emitted as `pad_160`, so there is no reflected member at the accepted `0x160` location ([Engine_classes.h](../../output-selected-process-20260727-225645-skip-data/DUMP/Engine_classes.h#L5394)). The later reflected `ActorCluster` member is instead at `0x1E0` ([Engine_classes.h](../../output-selected-process-20260727-225645-skip-data/DUMP/Engine_classes.h#L5425)), and its obfuscated target class owns a different reflected `Actors` array at `0x30` ([Engine_classes.h](../../output-selected-process-20260727-225645-skip-data/DUMP/Engine_classes.h#L11997)). The accepted record therefore depends on exact `World::CurrentLevel`, GWorld, and reflection layout, but not on an exact `Level::ActorCluster` or `ActorCluster::Actors` declaration ([sdk-index.json](../../output-selected-process-20260727-225645-skip-data/sdk-index.json#L2033805)); its own anchor explicitly calls the selected field an “SDK-gap-nominated unreflected native actor container” ([sdk-index.json](../../output-selected-process-20260727-225645-skip-data/sdk-index.json#L2033751)).

The HTML collapses this into `CurrentLevel -> ActorArray ["Actors"] -> Actor[i]` and supplies neither the intermediate native container nor current numeric offsets ([Full Offset Tree](../../Full%20Offset%20Tree_%5Bunknowncheats.me%5D_.html#L307)). It is therefore a topology reference only. The external consumer’s name is similarly compressed: `ACTORS_ARRAY = 0x160` ([address.rs](../../../external/src/game/address.rs#L12)), but its behavior reveals the real shape. It reads and Xe-decrypts the word at `current_level + 0x160` ([mod.rs](../../../external/src/game/mod.rs#L1824)), then treats the decoded address as a TArray header by reading count at `+8`, data at `+0`, and `count * 8` raw element slots ([mod.rs](../../../external/src/game/mod.rs#L2422)). Thus its `ACTORS_ARRAY` constant is actually the Level-to-native-container/header offset, not evidence of a reflected `ULevel::Actors` property.

The dumper implements exactly this authority split. It first resolves exact `World::{CurrentLevel,PersistentLevel}` declarations to one live exact Level ([runtime_offsets.rs](../../src/runtime_offsets.rs#L275)). It then adds qword locations outside every reflected `ULevel` property as bounded candidates—not as semantic names—and probes each as a possible native container with a 16-byte TArray grammar ([runtime_offsets.rs](../../src/runtime_offsets.rs#L655)). A surviving gap candidate is recorded with `NativeContainer` transition and “SDK-gap-nominated unreflected” provenance ([runtime_offsets.rs](../../src/runtime_offsets.rs#L779)). The focused relocation test proves that both `0x160` and `0x190` can be discovered from a reflected gap without creating a `Level` declaration dependency, while preserving `0/8/12` geometry ([runtime_offsets.rs](../../src/runtime_offsets.rs#L6245)). This matches the normative definition: Actor Container is a live native container not assumed to be a UObject/GObjects member, while Actor Array is the separately validated bounded array inside it ([CONTEXT.md](../CONTEXT.md#L287)); ADR 0016 assigns those unreflected edges to reviewed native/runtime detection rather than SDK authority ([ADR 0016](../adr/0016-layer-core-offsets-and-runtime-enrichment.md#L128)).

#### What `ULevel + 0x160` actually proves

**Proven ABI facts.** The storage at `ULevel + 0x160` is one eight-byte word: it occupies the first qword of the header’s unreflected `0x160..0x1A7` region ([Engine_classes.h](../../output-selected-process-20260727-225645-skip-data/DUMP/Engine_classes.h#L5413)). For this invocation, applying the accepted Xe pointer transition to that word produced the selected container address; it is not a raw pointer edge ([sdk-index.json](../../output-selected-process-20260727-225645-skip-data/sdk-index.json#L2033866)). At the decoded address, the proven prefix is exactly TArray-compatible: raw data pointer at `+0`, signed count at `+8`, signed capacity at `+0xC`, and raw eight-byte Actor pointer elements ([sdk-index.json](../../output-selected-process-20260727-225645-skip-data/sdk-index.json#L2033887)). Live validation proved count 129, capacity at least 129, 128 non-null exact Actor identities, and one tombstone ([sdk-index.json](../../output-selected-process-20260727-225645-skip-data/sdk-index.json#L2033773)). The external consumer independently follows the same ABI: it Xe-decodes the qword read from `Level + 0x160`, then reads count at `+8`, data at `+0`, and `count * 8` element bytes ([mod.rs](../../../external/src/game/mod.rs#L1824), [mod.rs](../../../external/src/game/mod.rs#L2422)).

**Not proven.** `NativeActorContainer` is a domain/path role, not a recovered C++ identifier. The accepted record contains no native symbol, RTTI/vtable identity, allocation-site identity, instruction-site identity, reflected property selector, full object size, fields after `+0xF`, or destructor/ownership semantics. Its dependencies are GWorld, exact reflected `World::CurrentLevel`, and reflection layout only ([sdk-index.json](../../output-selected-process-20260727-225645-skip-data/sdk-index.json#L2033805)). The detector reaches `0x160` by enumerating every qword outside captured reflected fields and then selecting by live Actor invariants ([runtime_offsets.rs](../../src/runtime_offsets.rs#L655)); it does not recover a native type from an accessor or constructor. The test deliberately demonstrates that the same mechanism accepts a native address absent from GObjects membership ([runtime_offsets.rs](../../src/runtime_offsets.rs#L6107)), so the path does not authorize calling the pointee a `UObject`. No matching Ghidra program was available during this follow-up, and a live executable displacement scan was non-unique; consequently no additional binary access site could be promoted to type/name evidence. The strongest honest conclusion is therefore **opaque Xe-decoded pointer to a container whose first 16 bytes have the proven array ABI**, not a recovered concrete native class.

**Proposed presentation, not recovered SDK reflection.** The authoritative representation already present in `sdk-index.json` is the typed runtime path recipe. If a C++-shaped SDK view is desired, it should be a separate current-build runtime overlay, not an ordinary `ULevel` `UProperty`. A minimally honest sketch is:

```cpp
// Presentation overlay only: current-build runtime-semantic evidence, not reflection.
struct FRuntimeActorContainerPrefix {
    AActor** Data;       // +0x00, raw pointer; elements are raw AActor*
    int32_t Count;       // +0x08
    int32_t Capacity;    // +0x0C
};
static_assert(sizeof(FRuntimeActorContainerPrefix) == 0x10);

struct FLevelActorRuntimeView {
    static constexpr size_t ContainerStorageOffset = 0x160;
    // Read uint64_t at ULevel + offset, then apply current-invocation Xe.
    // The result may be viewed only as FRuntimeActorContainerPrefix.
};
```

Names such as `FRuntimeActorContainerPrefix`, `ContainerStorageOffset`, and `Data` are explanatory labels. They must be marked runtime-semantic/current-build and must not be serialized as exact declaration dependencies. If visual adjacency inside generated `ULevel` is required, the least misleading form is an explicitly non-reflected overlay of the existing padding with `uint64_t RuntimeActorContainerXeStorage` at `0x160`; it should not use `TEncryptedObjectPtr`, because the captured reflected wrapper used by `CurrentLevel` is 16 bytes at `0x228` ([Engine_classes.h](../../output-selected-process-20260727-225645-skip-data/DUMP/Engine_classes.h#L9468)), whereas only an eight-byte storage word is proven here. Nor should the overlay claim the pointee’s complete size is `0x10`: only that prefix was read and validated. The code’s native-container probe makes the same bounded choice by reading a 16-byte header without requiring an unrelated trailing qword ([runtime_offsets.rs](../../src/runtime_offsets.rs#L704)).

**`ActorCluster` is separate, with one qualification.** It is definitively a different declared storage path: reflected `ULevel::ActorCluster` is at `0x1E0`, targets captured UObject class `Engine::*9673e73911`, and that class has reflected `Actors` at `+0x30` ([Engine_classes.h](../../output-selected-process-20260727-225645-skip-data/DUMP/Engine_classes.h#L5425), [Engine_classes.h](../../output-selected-process-20260727-225645-skip-data/DUMP/Engine_classes.h#L11997)). The accepted primary path instead uses `ULevel + 0x160 -> native container + 0`, and its exact-declaration dependencies contain no `ActorCluster`/`Actors` selector ([sdk-index.json](../../output-selected-process-20260727-225645-skip-data/sdk-index.json#L2033805)). Across all 115 examined candidates only the gap-backed path was viable and accepted ([sdk-index.json](../../output-selected-process-20260727-225645-skip-data/sdk-index.json#L2033746)). What is **not** proven is that the two structures can never share backing actor data at some other moment or build; the evidence proves distinct fields, types of transition, and current accepted traversal, not a universal no-alias theorem.

#### Why native actor storage is absent from reflection, including `ActorsForGC + 0x358`

**Engine/reflection cause.** Unreal reflection is opt-in rather than a complete C++ ABI description: Epic documents that `UPROPERTY` makes a variable known to the engine’s property system ([Epic reflection system](https://dev.epicgames.com/documentation/unreal-engine/reflection-system-in-unreal-engine?lang=en-US), [Epic property declaration](https://dev.epicgames.com/documentation/en-us/unreal-engine/unreal-engine-uproperties)). Epic’s upstream `ULevel` API separately lists `Actors` as the general level actor list and `ActorsForGC` as the array exposed to garbage collection; both have blank Unreal-specifier columns, while `ActorCluster` carries reflected specifiers ([Epic `ULevel` API](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/Engine/ULevel)). This upstream page is semantic reference, not proof of this customized build’s offsets, but it explains how native actor arrays can exist without an `FProperty` declaration.

The local capture does exactly what its reflection authority promises. It reads `UStruct.PropertiesSize`, walks only `UStruct.ChildProperties`, converts linked objects whose class is a Property into `SdkProperty`, and stores that reflected list ([sdk_dump.rs](../../src/sdk_dump.rs#L541), [sdk_dump.rs](../../src/sdk_dump.rs#L665), [sdk_dump.rs](../../src/sdk_dump.rs#L734)). Rendering iterates those captured properties and fills every uncovered byte inside `PropertiesSize` with padding ([sdk_dump.rs](../../src/sdk_dump.rs#L1465), [sdk_dump.rs](../../src/sdk_dump.rs#L1516)). Epic defines `GetPropertiesSize()` as the total size of all UProperties and warns that allocated structure storage may be larger ([Epic `UStruct::GetPropertiesSize`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/CoreUObject/UObject/UStruct/GetPropertiesSize?application_version=5.5)). Therefore the generated header’s `// Size: 0x0350` is the captured reflected-property span, not proof that readable/native `ULevel` storage ends at `0x350`. The current index confirms `ULevel.size = 848 (0x350)` as this captured value ([sdk-index.json](../../output-selected-process-20260727-225645-skip-data/sdk-index.json#L352346)); the header stops at `0x350` accordingly ([Engine_classes.h](../../output-selected-process-20260727-225645-skip-data/DUMP/Engine_classes.h#L5431)).

**Current dumper boundary and the reported `+0x358`.** The reported working `constexpr ActorsForGC = 0x358` lies eight bytes beyond that reflected span. It cannot be discovered by the current gap scanner: `unreflected_qword_offsets` caps enumeration at `aggregate.size`, so with `size = 0x350` it never proposes a qword at `+0x358` ([runtime_offsets.rs](../../src/runtime_offsets.rs#L998)). The report is consistent with Epic’s native `ActorsForGC` concept, but under this repository’s closed authority policy a supplied numeric offset is a diagnostic hypothesis, not publication authority ([ADR 0009](../adr/0009-runtime-semantic-offset-authority.md#L42)). A current-invocation detector must still prove the header’s data/count/capacity recipes, bounded population, exact Actor identities, and Level ownership.

`+0x160` and `+0x358` must remain separate candidate paths. The accepted `+0x160` path is an Xe-decoded eight-byte field leading to a separate native-container TArray prefix ([sdk-index.json](../../output-selected-process-20260727-225645-skip-data/sdk-index.json#L2033854)). The reported `+0x358` path is instead hypothesized as a TArray header inline in the `ULevel` native tail. Epic’s semantics also distinguish the ordinary Actors list from the GC-exposure list. Both can coexist and may have equal, overlapping, stale, differently ordered, or different backing cohorts; neither equality nor non-aliasing is currently proven. `ActorsForGC` must not silently replace the accepted primary actor path merely because its entries look like Actors.

**Concrete next-session mitigation—proposed presentation and authority, not implementation.** Keep the reflected SDK unchanged except for clarifying its header comment as “reflected property span” rather than complete native `sizeof`. Add a separate, provenance-labelled runtime overlay/recipe rather than inserting a fake `ULevel::ActorsForGC` `UProperty`. The first implementation pass should introduce an optional `ActorGcList` runtime discovery distinct from `ActorList`, with a direct `Level -> ActorGcArray` array edge and `RuntimeArrayOwner::UObject`; the current `ActorsArray` schema requires a separate `Level -> NativeActorContainer -> ActorArray` path and cannot honestly encode an inline Level array ([sdk_snapshot.rs](../../src/sdk_snapshot.rs#L1001), [ADR 0015](../adr/0015-typed-runtime-path-artifacts.md#L14)).

Candidate enumeration should derive a small bounded native-tail window from `align_up(PropertiesSize, 8)`—for example `[aligned_properties_size, aligned_properties_size + 0x40)`—rather than embed `0x358` as an oracle. Every readable 16-byte header in that window should face the existing array predicates plus direct ownership and multi-epoch comparison against the accepted primary list. The detector must return missing when none survive and ambiguous when more than one survives; it must not rank by the reported value, upstream name, proximity, or cohort similarity. If the GC and primary paths share a data pointer or actor set, record that as validation evidence only. If they differ, preserve both typed outcomes and their intended semantics.

Fail-closed tests for that design should prove: (1) reflection capture still has no exact `Level::ActorsForGC` selector; (2) the existing in-span gap detector still cannot nominate `+0x358`; (3) the new tail window is bounds-derived and rejects unreadable/empty/invalid headers; (4) an accepted GC array retains full pointer recipes, geometry, build/capture identity, and runtime-semantic—not reflection—provenance; (5) simultaneous viable primary and GC arrays are not collapsed or ranked; and (6) missing, ambiguous, stale, subset, superset, and reordered GC cohorts cannot become the primary Actor List without a separately accepted semantic rule. This preserves the policy that native actor facts belong to current-invocation Runtime Semantic Discovery ([CONTEXT.md](../CONTEXT.md#L765), [ADR 0016](../adr/0016-layer-core-offsets-and-runtime-enrichment.md#L128)).

### 6. Why are `GAME_INSTANCE`, `LOCAL_PLAYERS`, and `PLAYER_CONTROLLER` absent as flat constants while their values are in recipes?

The selected layout plans those names ([offsets-provenance.json](../../output-selected-process-20260727-225645-skip-data/offsets-provenance.json#L52)), and the selected artifact’s camera recipe contains their accepted runtime values ([offsets.rs](../../output-selected-process-20260727-225645-skip-data/offsets.rs#L65)). However, canonical property alias generation only emits them when exact declarations such as `World::GameInstance`, `GameInstance::LocalPlayers`, and `LocalPlayer::PlayerController` resolve ([selected_publication.rs](../../src/selected_publication.rs#L754)). The current SDK has no such declarations. Runtime alias generation has a special case only for `ACTOR_CONTAINER` and `ACTORS_ARRAY` ([selected_publication.rs](../../src/selected_publication.rs#L1001)).

This is the precise planned-but-unemitted flat-alias seam. It does not invalidate the accepted typed recipe, and it should not be “fixed” by falsely labeling gap-derived runtime values as GObjects reflection.

### 7. What should a later implementation session verify or change?

No implementation is proposed as an accomplished result here. The research-directed sequence is:

1. Generate the fixed `offsets.rs` pair through the full semantic Core publisher, not the detached selected publisher. Preserve selected output under `selected-offsets.rs` or another non-colliding stem.
2. Add an artifact-kind guard or equivalent workflow protection so selected schema 7 cannot silently occupy the fixed Core filenames. This follows the existing architectural separation, also recorded in ADR 0018 ([ADR 0018](../adr/0018-persist-selected-offset-layout.md#L31)).
3. Decide separately whether selected artifacts need compatibility flat aliases for accepted runtime ownership edges. If added later, their authority must remain runtime recipe/edge provenance; the typed recipes remain the complete traversal contract.
4. Re-run the red check to green and verify the provenance has the fixed five Core keys. Also verify that selected generation still produces schema 7 selected artifacts separately.
5. Retain the existing fail-closed behavior: exact SDK property resolution requires one exact owner/property match and rejects missing or ambiguous paths ([sdk_snapshot.rs](../../src/sdk_snapshot.rs#L2600), [sdk_snapshot.rs](../../src/sdk_snapshot.rs#L2713), [offset_generator.rs](../../src/offset_generator.rs#L600)).

## Consumer and HTML cross-check (reference evidence only)

The supplied HTML describes the same topology—Game base to UWorld, GameInstance, LocalPlayer, and PlayerController ([HTML](../../Full%20Offset%20Tree_%5Bunknowncheats.me%5D_.html#L163)); its actor branch is CurrentLevel to ActorArray/Actors ([HTML](../../Full%20Offset%20Tree_%5Bunknowncheats.me%5D_.html#L307)); and its name branch uses GNames plus ChunkSize ([HTML](../../Full%20Offset%20Tree_%5Bunknowncheats.me%5D_.html#L368)). It is useful as a consumer-shape reference, not current-build authority.

The external consumer likewise reads encrypted `UWORLD`, then World ownership members ([external mod.rs](../../../external/src/game/mod.rs#L1283), [external mod.rs](../../../external/src/game/mod.rs#L1327), [external mod.rs](../../../external/src/game/mod.rs#L1419), [external mod.rs](../../../external/src/game/mod.rs#L1475)), and reads/decrypts the native actor container from `CurrentLevel + ACTORS_ARRAY` ([external mod.rs](../../../external/src/game/mod.rs#L1824)). Its constants match the current accepted `XENUINE_DECRYPT`, `UWORLD`, `CHUNK_SIZE`, `CURRENT_LEVEL`, `GAME_INSTANCE`, actor-container, and PlayerController values ([external address.rs](../../../external/src/game/address.rs#L1)). Its scalar `GNAMES = 0x12082EB0` differs from the current index’s typed root storage `0x12082ED0`, which is a concrete reason not to copy the external table as current authority.

In short: use the external code and HTML to state the traversal consumers need; use the current invocation’s exact SDK declarations, bounded gaps, bootstrap records, runtime recipes, and fixed publisher to authorize what is emitted.
