# Unreal Engine startup versus SDK bootstrap roots

**Researched:** 2026-07-28
**Question:** Does Unreal Engine initialize from GNames or UWorld, and which
root should an SDK dumper find first?
**Scope:** packaged/standalone UE4 and UE5 lifecycle concepts, with concrete
consequences for this repository's customized UE4.16.3-based TslGame target.
**Status:** Research guidance. Repository production authority remains
[`docs/CONTEXT.md`](../CONTEXT.md).

## Short answer

Neither **GNames** nor **UWorld/GWorld** is the Unreal executable's initialization
entry point.

- The application starts through the platform/Launch layer and the engine loop.
  Epic describes `FEngineLoop` as the main engine loop and exposes distinct
  application initialization, `PreInit`, engine-loop `Init`, tick, and exit
  phases. `PreInit` loads or prepares work needed before `Init`; it is not a
  name-table or World callback. See Epic's [`FEngineLoop`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Launch/FEngineLoop),
  [`FEngineLoop::PreInit`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Launch/FEngineLoop/PreInit?lang=en-US),
  and [`IEngineLoop`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/IEngineLoop?lang=en-US)
  API references.
- The global name system and global UObject array are **early infrastructure**.
  Normal UObjects depend on a name and an object-array slot, and the final
  UObject bootstrap registers native auto-registered objects into the main data
  structures. They are prerequisites used by engine initialization, not the
  entry point that drives it. See Epic's [`FName`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Core/FName),
  [`UObjectBase::AddObject`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/CoreUObject/UObjectBase/AddObject?lang=en-US),
  [`UObjectBaseInit`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/CoreUObject/UObjectBaseInit),
  and [`UObjectInitialized`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/CoreUObject/UObjectInitialized)
  references.
- `UWorld` is a later, replaceable runtime object representing a map or sandbox.
  A standalone game generally has one current World, but seamless travel can
  temporarily produce two, while the editor can have many. Therefore a World
  pointer is not an engine-start root and may be null, replaced, or ambiguous
  during startup/travel. See Epic's [`UWorld`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/UWorld?lang=en-US)
  and [`FWorldContext`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/FWorldContext?lang=en-US)
  references.

For an SDK dumper, the practical order is consequently **names, objects, core
UObject/reflection layout, reflected declarations, then World/runtime paths**.
That is a dumper dependency order, not a claim that Unreal enters through
GNames.

## Do not merge three different meanings of “init”

The question becomes clearer when three operations are kept separate:

1. **Process/engine startup** is controlled by the executable's platform entry
   and `FEngineLoop` lifecycle.
2. **Core registry bootstrap** makes the FName system and UObject system usable
   and registers native objects.
3. **Game/world startup** creates the game-facing engine objects, GameInstance,
   World context, and the World loaded from the startup map.

Epic's UE4.27 Game Flow documentation gives the stable high-level standalone
order as engine initialization, GameInstance creation/initialization, level
load, and play. It also states that the startup map is loaded after the game
engine's start function. See [Game Flow Overview](https://dev.epicgames.com/documentation/en-us/unreal-engine/game-flow-overview?application_version=4.27).
`UGameEngine::Start` is explicitly separate from its initialization call in the
official [`UGameEngine`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/UGameEngine?lang=en-US)
API.

A useful dependency sketch for a packaged game is:

```text
platform entry / Launch
  -> FEngineLoop application setup and PreInit
       -> core modules and low-level services
       -> FName and CoreUObject bootstrap become usable
       -> native auto-registered UObjects enter the main object structures
  -> FEngineLoop Init
       -> UEngine/UGameEngine initialization
       -> standalone GameInstance and World-context setup
  -> UGameEngine Start / startup-map load
       -> current UWorld and its levels/actors
  -> tick loop
       -> travel may replace the current UWorld
```

This is intentionally a dependency diagram rather than a claim about one exact
line-by-line call sequence in every release. Epic's full source repository is
login-gated, and exact startup implementation details vary across branches and
licensee forks. Epic documents the required account linking in
[Downloading Unreal Engine Source Code from GitHub](https://dev.epicgames.com/documentation/unreal-engine/downloading-source-code-in-unreal-engine?lang=en-US).
No authenticated Epic 4.16 checkout was available for this research, so claims
below distinguish official public lifecycle contracts from target-specific
inference.

## Role and timing of each “global”

### FName registry / “GNames”

Epic's public contract is that Unreal maintains a global table of unique strings
and an `FName` contains an index/reference plus an instance number. The current
API calls `FNameEntry` a global deduplicated name stored in that table. It does
not promise a public ABI named `GNames`, one fixed storage shape, or a stable
module-relative address. See [FName in Unreal Engine](https://dev.epicgames.com/documentation/unreal-engine/fname-in-unreal-engine)
and the official [Core API index](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Core).

“GNames” is therefore best treated as dumper vocabulary for **the live name
registry needed to resolve FName identities**. It is often one of the earliest
useful SDK roots because every meaningful reflected UObject has a name, but it
does not call `FEngineLoop::PreInit`, create `GEngine`, or load a map.

There is also no portable rule that a fully usable name table is the very first
C++ object to exist. Current UE documents `FNameAndObjectHashIndex` as temporary
storage that allows const-initialized UObjects to hold their names *before* the
FName system is initialized. Later, `UObjectBaseInit` performs the final UObject
initialization phase and adds auto-registered objects to the main structures.
This is direct evidence that static/bootstrap ordering is more nuanced than
“GNames is always first.” See Epic's
[`FNameAndObjectHashIndex`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/CoreUObject/UObjectBase/FNameAndObjectHashIndex)
and [`UObjectBaseInit`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/CoreUObject/UObjectBaseInit)
references.

### GUObjectArray / “GObjects”

Epic exposes `GUObjectArray` as the global UObject allocator/array and documents
`UObjectBase::AddObject` as adding a newly created object to both the name hash
tables and object array. `UObjectBase` also carries an internal index into the
object array. See the official [CoreUObject API index](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/CoreUObject?lang=en-US),
[`UObjectBase`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/CoreUObject/UObjectBase?lang=en-US),
and [`AddObject`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/CoreUObject/UObjectBase/AddObject?lang=en-US).

SDK tools often shorten this concept to `GObjects`. It is the registry that lets
a dumper enumerate UObjects and validate index, class, outer, and name closure.
It is not the engine-loop entry point. Because `UEngine`, `UGameInstance`, and
`UWorld` are all UObjects, their normal creation necessarily relies on the
CoreUObject machinery being ready. The dependency is an inference from the
documented type hierarchy and registry contract, not a claim that one global
constructor has the same instruction address in every build. See Epic's
[`UEngine`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/UEngine),
[`UGameInstance`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/UGameInstance),
and [`UWorld`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/UWorld?lang=en-US)
type references.

### UEngine / GEngine

`UEngine` is the UObject responsible for management of systems critical to game
or editor operation, and `UGameEngine` is the game-specific engine class. Its
`Init(IEngineLoop*)` initializes the game engine, while `Start()` begins the game
after post-initialize configuration. These are much closer to what “the Engine
initializes” means than either GNames or GWorld. See Epic's [`UEngine`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/UEngine)
and [`UGameEngine`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/UGameEngine?lang=en-US)
references.

### FWorldContext, UWorld, and “GWorld”

`FWorldContext` is the engine-level state used to track Worlds as they are
brought up, replaced, and destroyed. Epic describes a GameEngine as normally
having one context, but an EditorEngine may have several; the context also
tracks travel and can update outside `UWorld*` references when the current World
changes. See [`FWorldContext`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/FWorldContext?lang=en-US).

`UWorld` is the top-level map/sandbox object. It appears only after the required
engine and object infrastructure can create or load it. `UWorld::CreateWorld`
is documented as a static function that creates and returns a new World, while
`UEngine::LoadMap` operates on an `FWorldContext`. See [`UWorld`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/UWorld?lang=en-US)
and [`UEngine::LoadMap`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/UEngine/LoadMap?application_version=5.5).

“GWorld” commonly means some build's convenient storage for a current World
pointer. It is useful for a live gameplay traversal, but it is not the complete
world-management model and it is not guaranteed to identify exactly one World
at every instant. An SDK dumper should therefore validate a candidate against
known World object identity, not merely accept a canonical-looking pointer.

## UE4 versus UE5: what is safe to carry across versions

The semantic concepts are stable: FNames refer into a global deduplicated name
system; UObjects participate in a global object array; a game engine owns World
contexts; Worlds represent maps/sandboxes. The internal ABI is not stable.

For this repository, direct target evidence identifies a heavily customized
PUBG fork with UE4.16 release-line metadata and a 4.16.3-shaped version record.
The evidence and its limitations are recorded in
[TslGame Unreal Engine version evidence](tslgame-unreal-engine-version.md).
The repository's normative glossary consequently identifies the accepted layout
family for this lineage as a Chunked Name Entry Array of `FNameEntry` pointers
and explicitly says not to label that observed shape `FNamePool`; a future true
pool requires a different adapter and validation. See
[`GNames` in CONTEXT.md](../CONTEXT.md#gnames).

Current UE5 public documentation still promises a global FName table, but does
not publish `FNamePool` as a stable public layout contract. It also exposes
current `GUObjectArray`/`FUObjectArray` concepts without guaranteeing this
target's item stride, count relation, pointer encoding, or UObject member
offsets. Consequently:

- do not import a stock UE5 `FNamePool` locator into this UE4.16.3-based target;
- do not infer an exact historical name-pool cutover from current API docs;
- do not copy a stock `FUObjectItem` or `UObjectBase` numeric layout across
  releases;
- treat “GNames,” “GObjects,” and “GWorld” as semantic roles whose storage and
  decoding recipes must be proved for the inspected build.

The current UE5 const-initialized UObject/name mechanism discussed above is
also a version distinction, not evidence that the customized TslGame 4.16 fork
uses the same bootstrap implementation.

## Concrete consequences for SDK and runtime discovery

### 1. Do not start the SDK walk from UWorld

A World gives live gameplay state, not the metadata required to interpret an
unknown UObject graph. Before a dumper can prove that a candidate is a World,
it needs enough name, object-array, class, outer, and reflection semantics to
classify the object. Starting from an unvalidated pointer creates a circular
argument: “this is UWorld because the traversal looks World-shaped.”

This repository resolves that dependency explicitly. Its semantic pipeline is:

```text
current module/live memory
  -> XeDecrypt and pre-GNames bootstrap
  -> one complete GNames Walk
  -> GObjects + core UObject tuple
  -> one complete GObjects Walk
  -> reflection-layout selection and declaration capture
  -> durable SDK checkpoint
  -> GWorld discovery from retained exact World identities
  -> World-rooted runtime-offset discovery
```

That ordering is normative in
[`Semantic-discovery stages and dependencies`](../CONTEXT.md#semantic-discovery-stages-and-dependencies)
and implemented directly by [`LiveCapture::capture`](../../src/live_capture.rs#L136-L200).
The retained stage types also enforce a single complete GNames Walk before the
GObjects Walk and a GObjects snapshot before reflection selection in
[`sdk_runtime.rs`](../../src/sdk_runtime.rs#L51-L218).

### 2. Find and validate registries by semantics, not by who initialized first

You do not need to attach at the instant the engine starts. In an already
running packaged game, the useful registries and current World storage remain
reachable. Initialization routines and cross-references can be good *candidate
enumerators*, but temporal order is not proof of a locator.

For this Dumper, a defensible locator workflow is:

1. **Name registry candidate:** identify code/storage associated with name-table
   access, decode the complete root recipe, then prove count/chunk/entry
   invariants and known names such as `None`. Do not reduce `GNAMES` to a single
   pointer if the target uses multiple transformations or dereferences.
2. **Object registry candidate:** identify registry root and count consumers,
   recover item geometry and the UObject-pointer recipe, then prove slot/index
   agreement, name resolution, class closure, and acyclic outer chains. Do not
   treat an array storage RVA alone as `GOBJECTS`.
3. **Reflection ABI:** only after retained name/object snapshots exist, recover
   the `UField`/`UStruct`/`UProperty` roles and validate complete declarations.
4. **World storage candidate:** decode candidate stores, resolve their raw/Xe
   transition, and require exactly one result equal to an exact retained
   `/Script/Engine.World` instance. Then use that ephemeral World for live
   Level/GameInstance/player/actor traversal.

These are the repository's defined `GNames Root Recipe`, `GObjects Registry
Recipe`, and `GWorld` acceptance boundaries in
[`CONTEXT.md`](../CONTEXT.md#canonical-terms). Production GWorld selection uses
the retained Object Snapshot to build the exact World identity set and accepts
only the catalog-decoded store whose Xe-decoded value is one of those objects;
see [`world_objects`](../../src/gworld.rs#L58-L75) and
[`discover_from_catalog`](../../src/gworld.rs#L231-L399).

### 3. Treat generated outputs as different kinds of values

For consumers of this repository's output:

| Output concept | What it is | What it is not |
|---|---|---|
| `GNAMES` | Complete ordered root/traversal recipe for the live name registry | Necessarily one scalar pointer or an `FNamePool` |
| `GOBJECTS` | Registry storage/count/item-layout/pointer-decoding recipe | Just an object-array address |
| `UWORLD` | The accepted GWorld Storage RVA | A persisted `UWorld*`, UWorld Property Offset, or Pointer Transition |
| Property Offset | Exact member location from a Reflected Declaration in the admissible SDK Snapshot | Evidence that a live encoded Pointer Transition works |
| Runtime Path Recipe | Validated current-build traversal and decoding geometry | A stock UE layout copied from another release |

In particular, the absolute `world_address` retained by `GWorldDiscovery` is
same-invocation traversal state, while the durable consumer value is the module
RVA and typed recipe. The type makes that split explicit in
[`GWorldDiscovery`](../../src/gworld.rs#L17-L25). During the runtime phase,
unresolved GWorld blocks dependent World-rooted targets instead of falling back
to an old pointer; see [`LiveRuntimeCapture`](../../src/live_capture.rs#L417-L565).

### 4. Use the startup lifecycle only to choose good code neighborhoods

If static analysis is available, the lifecycle suggests different search
neighborhoods:

- FName construction/string lookup and native UObject registration are better
  neighborhoods for name-registry references than map loading.
- object allocation, object iterators, garbage collection, and internal-index
  checks are better neighborhoods for `GUObjectArray` than a World getter.
- engine startup and native registration can expose both registries, but a
  startup xref still requires live semantic validation.
- map load, World-context changes, travel, and code that stores the current
  World are better neighborhoods for a GWorld storage candidate.

The public contracts supporting those neighborhoods are Epic's `FName` table,
`UObjectBase::AddObject`, `FUObjectArray`/`GUObjectArray`, `UEngine::LoadMap`,
and `FWorldContext` references cited above. The exact TslGame patterns and
decoder grammars remain build-specific Pattern Catalog research, not facts
derived from the generic Unreal lifecycle.

## Practical decision

For the user's immediate SDK and runtime-discovery goal:

1. Find/validate **GNames** and its name-entry layout first because names are
   required to label and semantically validate objects.
2. Find/validate **GObjects plus the core UObject tuple** next because object
   enumeration and class/outer/index closure are required for reflection.
3. Recover the reflection layout and generate the SDK from the retained
   registries.
4. Find/validate **GWorld/UWORLD after that** for offsets that require a live
   World path, such as CurrentLevel, GameInstance, LocalPlayers, controller, and
   actor containers.

This means “start from GNames” is correct as a **Dumper bootstrap strategy** for
this repository, while “Unreal Engine starts from GNames” is not correct as an
engine lifecycle statement.

## Source quality and limitations

- Unreal lifecycle and public type claims above use Epic's official API and
  UE4.27 Game Flow documentation.
- Current UE public APIs are used only for semantic contracts, not as proof of a
  numeric ABI for a customized UE4.16.3 fork.
- The exact Epic 4.16 `LaunchEngineLoop.cpp`, UObject initialization code, and
  name-registry implementation were not inspected because no authenticated
  Epic source checkout was available. The note therefore avoids asserting an
  exact cross-translation-unit static-constructor order or a stock numeric
  layout.
- TslGame version/layout claims use this repository's hash/build-bound binary
  research and normative policy. They do not claim the target is byte-for-byte
  stock UE4.16.3.

## Primary-source index

- Epic: [`FEngineLoop`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Launch/FEngineLoop),
  [`PreInit`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Launch/FEngineLoop/PreInit?lang=en-US),
  and [`IEngineLoop`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/IEngineLoop?lang=en-US).
- Epic UE4.27: [Game Flow Overview](https://dev.epicgames.com/documentation/en-us/unreal-engine/game-flow-overview?application_version=4.27).
- Epic: [`FName`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Core/FName),
  [FName guide](https://dev.epicgames.com/documentation/unreal-engine/fname-in-unreal-engine),
  and [Core API](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Core).
- Epic: [`UObjectBase`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/CoreUObject/UObjectBase?lang=en-US),
  [`AddObject`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/CoreUObject/UObjectBase/AddObject?lang=en-US),
  [`UObjectBaseInit`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/CoreUObject/UObjectBaseInit),
  [`UObjectInitialized`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/CoreUObject/UObjectInitialized),
  and [CoreUObject API](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/CoreUObject?lang=en-US).
- Epic: [`UEngine`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/UEngine),
  [`UGameEngine`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/UGameEngine?lang=en-US),
  [`UGameInstance`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/UGameInstance),
  [`FWorldContext`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/FWorldContext?lang=en-US),
  [`UWorld`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/UWorld?lang=en-US),
  and [`UEngine::LoadMap`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/UEngine/LoadMap?application_version=5.5).
- Epic: [source-code access requirements](https://dev.epicgames.com/documentation/unreal-engine/downloading-source-code-in-unreal-engine?lang=en-US).
- Repository primary implementation/policy:
  [`CONTEXT.md`](../CONTEXT.md),
  [`live_capture.rs`](../../src/live_capture.rs),
  [`sdk_runtime.rs`](../../src/sdk_runtime.rs), and
  [`gworld.rs`](../../src/gworld.rs).
