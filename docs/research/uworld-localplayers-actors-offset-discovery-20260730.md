# `UWorld`, `LocalPlayers`, and Actors offset discovery

**Date:** 2026-07-30
**Scope:** how this repository discovers, validates, publishes, and consumes the
current `UWorld`, `LocalPlayers`, and primary Level Actors path; and how to
rediscover all three after a TslGame update.

**Build boundary:** all numbers in the current-result sections apply only to
captured build `v2607.1.2.3`, PE timestamp `0x6A6366E0`,
`SizeOfImage = 0x19E44000`, capture
`capture-39284-1785362661388254000`
([artifact identity](../../output/2607.1.2.3/selected-offsets-discovery-report.json#L4)).
They must be rediscovered when that identity changes. The Offset Manifest is
numeric-free intent; neither old output nor `../external/src/game/address.rs`
may generate, rank, rescue, or disambiguate a new-build candidate
([authority policy](../CONTEXT.md#L45)).

## Executive result

There is no single interchangeable “UWorld/LocalPlayers/Actors offset.” The
current accepted consumer path is:

```text
module + UWORLD (Storage RVA 0x11EBE2A8)
  --read qword, Xe decode--> invocation-local UWorld object

UWorld + 0x3E8
  --read qword, Xe decode--> UGameInstance object
UGameInstance + 0x58
  --Raw TArray header--> LocalPlayers
  data + 0 * 8
  --read qword, Xe decode--> ULocalPlayer object
ULocalPlayer + 0x38
  --read qword, Xe decode--> APlayerController object

UWorld + 0x750
  --read qword, Xe decode--> ULevel object
ULevel + 0x50
  --read qword, Xe decode--> native actor-container address
native container + 0x0
  --Raw TArray header { Data +0x0, Count +0x8, Capacity +0xC }
  --Raw elements--> AActor objects
```

The generated types preserve those distinctions:

| Published item | Current value | Coordinate/authority | Meaning |
|---|---:|---|---|
| `UWORLD` | `0x11EBE2A8` | `StorageRva`, Runtime Semantic | Module-relative encrypted GWorld storage, not a `UWorld *`. |
| `GAME_INSTANCE` | `0x3E8` | `NativeOffset`, Runtime Semantic | `UWorld -> UGameInstance` member edge; Xe-decoded. |
| `LOCAL_PLAYERS` | `0x58` | `NativeOffset`, Runtime Semantic | `UGameInstance`-relative `TArray` field, not one `ULocalPlayer`. |
| `CURRENT_LEVEL` | `0x750` | `PropertyOffset`, GObjects Reflection | Exact `Engine::World::CurrentLevel`; its stored pointer is Xe-decoded by the runtime recipe. |
| `ACTOR_CONTAINER` | `0x50` | `NativeOffset`, Runtime Semantic | `ULevel`-relative storage for an Xe-decoded native-container address. |
| `ACTORS_ARRAY` | `0x0` | `NativeOffset`, Runtime Semantic | Actor `TArray` header inside that native container. |

These values and their typed recipes are emitted together in
[`selected-offsets.rs`](../../output/2607.1.2.3/selected-offsets.rs#L254), with
the World and actor constants at lines 355–406 and the LocalPlayers chain at
lines 418–473. The companion C++ layout intentionally models the Level storage,
native container, and array header separately
([runtime SDK](../../output/2607.1.2.3/selected-offsets-runtime-sdk.h#L13)).

Epic's first-party API documentation confirms only the engine semantics, not
the TslGame offsets or pointer encodings: `UWorld` owns a persistent Level and
returns its owning GameInstance; `UGameInstance` owns the local-player list; and
`ULevel` contains the actor list
([`UWorld`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/UWorld),
[`UGameInstance`](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/Engine/UGameInstance),
[`ULevel`](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/Engine/ULevel)).
The executable-specific layout still requires the repository's current-
invocation proof.

## Authority model

The semantic pipeline deliberately waits until it has completed one GNames
walk, one GObjects walk, captured reflected declarations, written and reloaded
the SDK index, and retained exact object/class identities. Only then does
`LiveRuntimeCapture` resolve GWorld and run the World-rooted detectors on the
same attachment ([pipeline policy](../CONTEXT.md#L1075),
[`LiveRuntimeCapture`](../../src/live_capture.rs#L500)).

The three allowed authorities used here are different:

- `UWORLD` is a Core catalog item produced by current-invocation Runtime
  Semantic GWorld discovery. The durable result is the storage RVA. The
  decoded live `UWorld` address is traversal state only.
- `CURRENT_LEVEL` is an exact reflected Property Offset. Reflection proves the
  declaration identity and offset; the actor runtime recipe separately proves
  the current pointer transition and destination identity.
- `GAME_INSTANCE`, `LOCAL_PLAYERS`, `PLAYER_CONTROLLER`, `ACTOR_CONTAINER`, and
  `ACTORS_ARRAY` are Native Offsets produced by Runtime Semantic Discovery.
  They are accepted only as parts of complete paths.

Ghidra and Cheat Engine may explain code and inspect one invocation, but the
normative policy explicitly prevents a value obtained from either research
instrument from becoming production authority by itself
([policy](../CONTEXT.md#L66)).

## How `UWORLD` is found

### Candidate generation

The Pattern Catalog entry `tslgame-gworld-direct-store-v1` describes a direct-
store instruction family and a closed `g_world_direct_store_v1` decoder. It has
no accepted RVA or match index
([catalog](../../pattern-catalog.yaml#L64)). Production enumerates every decoded
RIP-relative storage target. It does not select the first AOB match and does not
fall back to an unrestricted writable-image scan
([selector](../../src/gworld.rs#L231)).

### Semantic selection

The selector first constructs the retained set of exact
`/Script/Engine.World` instances from the captured GObjects snapshot
([membership](../../src/gworld.rs#L58)). For every decoded storage target it:

1. reads the storage qword;
2. records the Raw and current-invocation Xe-decoded forms;
3. requires Raw **not** to be an exact World identity;
4. requires the Xe-decoded form to be one exact retained World identity; and
5. accepts only if exactly one `(storage RVA, pointer recipe, World identity)`
   survives.

The raw-World case is explicitly rejected because production `UWORLD` requires
an unambiguous Xe transition; multiple viable storages are ambiguous rather
than ranked ([selection predicates](../../src/gworld.rs#L298)). The returned
`GWorldDiscovery` contains both the durable `storage_rva` and the
invocation-only `world_address`, making their lifetimes impossible to confuse
at the interface ([type](../../src/gworld.rs#L17)).

### Current accepted evidence

The current report records 16 decoded targets, one viable target, and one
accepted target. That storage's Xe-decoded value was an exact member of a
14-instance retained World cohort
([GWorld accounting](../../output/2607.1.2.3/selected-offsets-discovery-report.json#L165)).
The published result is therefore `UWORLD = 0x11EBE2A8`; no absolute World
address is serialized
([generated constant](../../output/2607.1.2.3/selected-offsets.rs#L259)).

## How `LocalPlayers` is found

`LocalPlayers` is discovered as part of one indivisible forward ownership
chain:

```text
exact UWorld
  -> exact UGameInstance
  -> bounded LocalPlayers TArray
  -> element zero, exact ULocalPlayer
  -> exact APlayerController-derived object
```

This matters because an isolated plausible pointer at `UGameInstance + X` is
not enough to establish the semantic role.

### Bounded candidate windows

For each role, the detector first asks the captured SDK for a correctly shaped
exact Engine declaration:

- `World::OwningGameInstance` or `World::GameInstance`, an eight-byte
  `UObjectReference` to `GameInstance`;
- `GameInstance::LocalPlayers`, a 16-byte Array of `LocalPlayer`; and
- `LocalPlayer::PlayerController`, an eight-byte `UObjectReference` to
  `PlayerController`.

If a declaration is absent, it does not scan an arbitrary object range. It
derives aligned qword windows only from the exact aggregate's reflected gaps;
occupied reflected fields, inherited space, invalid aggregate sizes, and
unbounded regions are excluded
([nomination](../../src/runtime_offsets.rs#L3821),
[`unreflected_qword_offsets`](../../src/runtime_offsets.rs#L1786)). The current
SDK illustrates why this fallback is necessary: `UGameInstance + 0x58` is
rendered as padding, while `ULocalPlayer` inherits a `UPlayer` region with
unreflected slots
([GameInstance SDK](../../output/2607.1.2.3/DUMP/Engine_classes.h#L4273),
[`UPlayer`](../../output/2607.1.2.3/DUMP/Engine_classes.h#L7550)).

### Complete-chain validation

Within those windows the detector tries Raw and current-invocation Xe pointer
recipes and requires all of the following:

1. The selected root is already an exact retained World with an acyclic outer
   chain.
2. The World member decodes to an exact retained `GameInstance` with an
   acyclic outer chain.
3. A candidate `TArray` layout is bounded to a 16–64 byte grammar. Data must be
   canonical, `count >= 1`, `count <= capacity`, and capacity must not exceed
   `1,048,576`.
4. Only `LocalPlayers[0]` is read for selection. Later elements cannot rank,
   rescue, or make the index-zero contract ambiguous.
5. Element zero decodes to an exact retained `LocalPlayer` with an acyclic
   outer chain.
6. One LocalPlayer member then decodes to an exact retained
   `PlayerController`-derived instance with an acyclic outer chain.
7. Exactly one complete field/layout/pointer-recipe chain survives. Partial
   chains and equal-valued alternatives are not independently selected.

The nested enumeration and index-zero rule are implemented in
[`discover_world_ownership_in_windows`](../../src/runtime_offsets.rs#L4008),
and the result is split into three typed records only after the whole chain is
unique ([publication records](../../src/runtime_offsets.rs#L4461)).

### Current accepted evidence

The current Player Controller target examined 12 terminal candidates, found
one viable chain, and accepted one. The selected LocalPlayers count was one;
all four selected roles—World, GameInstance, LocalPlayer, and
PlayerController—passed canonical-pointer, exact-class, and acyclic-outer-chain
validation
([target evidence](../../output/2607.1.2.3/selected-offsets-discovery-report.json#L463)).

The detached recipe records:

- `UWorld + 0x3E8`, Xe -> GameInstance;
- `UGameInstance + 0x58`, Raw `TArray` header;
- header geometry Data `+0x0`, Count `+0x8`, Capacity `+0xC`;
- `LocalPlayers[0]`, Xe -> LocalPlayer; and
- `ULocalPlayer + 0x38`, Xe -> PlayerController
  ([generated recipe](../../output/2607.1.2.3/selected-offsets.rs#L418)).

The absolute GameInstance, LocalPlayer, and PlayerController addresses were
used only during that invocation and are not publication values.

## How Actors is found

Actors is a traversal plus array geometry, not one offset. The accepted path
has three independent member coordinates and three pointer-decoding decisions.

### 1. Resolve the active Level from reflection

The detector requests the exact reflected declarations
`Engine::World::CurrentLevel` and `Engine::World::PersistentLevel`. Each present
declaration must be unique. Raw and Xe forms are tested against captured exact
`Engine.Level` identities; aliases are normalized only when they resolve to one
distinct `(offset, live Level)` candidate with one pointer recipe
([ActorLevel selection](../../src/runtime_offsets.rs#L276)). If neither exact
declaration exists, if neither reaches an exact Level, or if multiple distinct
Level candidates survive, Actor discovery fails closed.

For the current capture, the exact reflected declaration is
`CurrentLevel = 0x750`; the generated SDK identifies its type as
`TEncryptedObjectPtr<ULevel>`
([SDK declaration](../../output/2607.1.2.3/DUMP/Engine_classes.h#L9498)). The
runtime recipe proves that the stored pointer uses the current Xe transition.

### 2. Find the actor container

From the exact Level, the detector explores two bounded shapes:

1. declaration-backed UObject container members whose captured aggregate has a
   reflected 16-byte Array of Actor-derived objects; and
2. a native heap container reached through either a pointer-shaped reflected
   field or an aligned qword proven to lie outside every reflected field in the
   exact `Engine.Level` aggregate.

The second shape is an SDK-gap nomination, not a guessed semantic name. The
candidate must decode to a canonical address and then independently close the
Actor array predicates. The current SDK shows `ULevel + 0x50` as reflected
padding, so the current accepted path is the native-container branch
([Level SDK](../../output/2607.1.2.3/DUMP/Engine_classes.h#L5403),
[`native_container_fields`](../../src/runtime_offsets.rs#L656)).

### 3. Discover and validate the array header

At a bounded candidate container, the detector enumerates possible Data,
Count, and Capacity placements within a 16–64 byte, eight-byte-aligned layout.
It rejects noncanonical data pointers, zero count, `count > capacity`, and
capacity above `1,048,576`. It then reads exactly `count * 8` bytes and tries
one Raw/Xe recipe for the whole element cohort
([header enumeration](../../src/runtime_offsets.rs#L5046)).

Every non-null element must resolve through the retained GObjects walk to an
exact Actor-derived class identity. Tombstones and duplicate Actor pointers are
allowed only as explicit accounting: at least one non-null Actor must remain,
and tombstones may occupy no more than three quarters of the bounded array.
Finally, the primary Level actor array must begin with an exact
`Engine.WorldSettings` instance whose Outer is the current Level, and every
retained Actor must be directly owned by that Level
([primary-array predicate](../../src/runtime_offsets.rs#L1750),
[final selection](../../src/runtime_offsets.rs#L825)).

Exactly one complete World -> Level -> container -> Actor Array traversal must
survive. Multiple perfectly valid actor-shaped arrays remain ambiguity; they
are not broken by field order, historical values, or the largest count.

### Current accepted evidence

The current Actor List target examined 117 candidates, found one viable path,
and accepted one. The selected header had count 129, comprising 128 exact
Actor identities, one bounded tombstone, and no duplicate non-null entries.
Element zero was an exact WorldSettings and all 128 retained Actors were
directly owned by the current Level
([Actor accounting](../../output/2607.1.2.3/selected-offsets-discovery-report.json#L375)).

The detached result is:

- World `+0x750`, Xe -> Level;
- Level `+0x50`, Xe -> native Actor container;
- native container `+0x0`, Raw Array header;
- Data `+0x0`, Count `+0x8`, Capacity `+0xC`; and
- Raw Actor elements
  ([generated recipe](../../output/2607.1.2.3/selected-offsets.rs#L363)).

`ActorsForGC` is a separate semantic array and cannot substitute for Actors.
In this same capture its two-epoch detector examined 30 candidates and accepted
none, while the primary Actor List remained unique
([separate outcome](../../output/2607.1.2.3/selected-offsets-discovery-report.json#L441)).

## Read-only Ghidra and Cheat Engine corroboration

These observations were collected read-only and are diagnostic evidence only:

- Cheat Engine was attached to `TslGame.exe` PID `35564`, module base
  `0x7FF7D39E0000`, image size `0x19E44000`.
- The current accepted storage address was therefore
  `0x7FF7D39E0000 + 0x11EBE2A8 = 0x7FF7E589E2A8`. Its current bytes were
  `04 8C 75 77 4D C8 00 0C`, or raw qword
  `0x0C00C84D77758C04`, which is not a canonical user pointer. This is
  consistent with encrypted storage but does not by itself identify World.
- Ghidra's exact current program is
  `/current-6A6366E0/TslGame_dump.exe`, image base `0x7FF61BF60000`.
  The same RVA maps to static address `0x7FF62DE1E2A8`.
- Ghidra reports many reads and a write to that storage. The writer
  `FUN_7ff6284b3c9c` stores an initialized value into
  `DAT_7ff62de1e2a8`, corroborating that the published number is a global
  storage coordinate rather than a `UWorld` member offset.

The changing raw storage value across captures further demonstrates why a live
qword or absolute address must not be copied into the manifest. Production
acceptance remains the exact retained World membership test and exactly-one
candidate accounting in `src/gworld.rs`.

## External consumer audit

The current `../external/src/game/address.rs` contains:

| External symbol | External value | Current Dumper result | Verdict |
|---|---:|---|---|
| `UWORLD` | `0x11EBE2A8` | `UWORLD StorageRva = 0x11EBE2A8` | Numeric match; keep storage semantics and Xe decode. |
| `CURRENT_LEVEL` | `0x7D8` | exact reflected `CURRENT_LEVEL = 0x750` | **Stale mismatch for build v2607.1.2.3.** |
| `GAME_INSTANCE` | `0x3E8` | `GAME_INSTANCE = 0x3E8`, Xe edge | Numeric match. |
| `LOCAL_PLAYER` | `0x58` | `LOCAL_PLAYERS = 0x58`, Raw `TArray` field | Numeric match, semantic rename required. |
| `ACTORS_ARRAY` | `0x50` | `ACTOR_CONTAINER = 0x50`, then `ACTORS_ARRAY = 0x0` | Flattened compatibility value, not the canonical Actors-array field. |

The constants are visible in
[`address.rs`](../../../external/src/game/address.rs#L3). The consumer correctly
reads and Xe-decodes GWorld storage
([consumer](../../../external/src/game/mod.rs#L1462)), and its LocalPlayer code
reads the qword at `GameInstance + LOCAL_PLAYER` as a data pointer before
reading element zero ([consumer](../../../external/src/game/mod.rs#L1625)).
That behavior consumes a `TArray` even though the singular name hides the
contract; it should also validate Count and Capacity.

The actor code reads and Xe-decodes the qword at
`CurrentLevel + ACTORS_ARRAY`, then treats the decoded target itself as the
TArray header ([consumer](../../../external/src/game/mod.rs#L2580)). Operationally,
its `0x50` is therefore `ACTOR_CONTAINER`, and the implicit array field is
`+0x0`. Renaming/splitting the constants avoids accidentally applying `0x50`
as an offset inside the decoded container or losing the pointer recipe.

Most urgently, the consumer's `CURRENT_LEVEL = 0x7D8` disagrees with exact
current-build reflection and the accepted actor path. For build
`v2607.1.2.3`, it should consume `0x750` from the generated catalog rather than
maintain `0x7D8` manually. A non-null or decryptable read at `+0x7D8` would not
repair that authority mismatch.

The manifest already expresses these compatibility boundaries numerically
free: legacy `LOCAL_PLAYER` maps to `LOCAL_PLAYERS` plus the Player Controller
recipe, and legacy flattened `ACTORS_ARRAY` maps to the Actor List recipe,
`ACTOR_CONTAINER`, and `ACTORS_ARRAY`
([coverage contract](../../offset-selections.yaml#L918),
[generated coverage result](../../output/2607.1.2.3/selected-offsets-discovery-report.json#L1057)).

## Rediscovery playbook after a game update

### 1. Start from a fresh current-invocation capture

Do not use the build-pinned route for these three results: pinned authority can
publish exact reflected properties, but it cannot authorize GWorld or native
runtime paths ([README](../../README.md#L105)). Start TslGame, build the current
dumper, and use a fresh output directory:

```powershell
cargo build --release --bin dumper

sudo --inline pwsh -NoProfile -Command "& '.\target\release\dumper.exe' run --memory-transport process --semantic-discovery --pattern-catalog '.\pattern-catalog.yaml' --selections '.\offset-selections.yaml' --generate --debug-discovery --output '.\output\uworld-path-refresh-YYYYMMDD-HHMMSS'"
```

`--debug-discovery` preserves per-candidate rejection predicates and ephemeral
diagnostics in that research output. Use a new directory rather than
`--force-output` while investigating, so a failed or ambiguous new capture
cannot obscure the previous accepted artifacts. The supported CLI contract is
documented in [`README.md`](../../README.md#L20).

A lobby is sufficient only when it supplies a valid UWorld, a resolvable Level,
a nonempty primary Actor Array, `LocalPlayers[0]`, and a PlayerController.
Movement and an active match are not required, but empty/transitional state
cannot prove the missing invariant ([runtime requirement](../CONTEXT.md#L1018)).

### 2. Verify the capture identity and bootstrap before inspecting numbers

Require one build/capture identity across the SDK index, provenance, and
discovery report. Confirm GNames, GObjects, UObject layout, reflection layout,
and the complete walks are accepted before interpreting any World path. If the
new build invalidates the Pattern Catalog or reflection decoder, repair that
bootstrap family first; LocalPlayers and Actors cannot be established from
pointer plausibility without the retained exact class sets.

### 3. Inspect GWorld candidate accounting

Require `runtime::GWorld.status == unique` and accounting
`viable == 1 && accepted == 1`. Confirm the accepted evidence includes:

- the `tslgame-gworld-direct-store-v1` pattern family (or a newly reviewed
  closed decoder family);
- exact `/Script/Engine.World` membership; and
- one explicit current-invocation Xe pointer transition.

If the AOB no longer decodes, use Ghidra to characterize the changed store
instruction grammar and Cheat Engine to read proposed storages. Add a new
reviewed catalog decoder and tests if the instruction shape changed. Never add
the discovered RVA, choose a match index, raise cardinality until one happens
to work, or accept a Raw World pointer as a fallback.

### 4. Inspect the complete LocalPlayers ownership chain

Require the Player Controller target to be unique, with one complete path and
all three component records (`game_instance`, `local_players`,
`player_controller`) accepted under the same build/capture. Check the emitted
path—not only the scalar constants—for:

- World -> GameInstance pointer recipe;
- LocalPlayers field offset and Data/Count/Capacity geometry;
- the explicit element index `0` and element pointer recipe; and
- LocalPlayer -> PlayerController pointer recipe.

If reflection exposes one of the exact declarations after the update, the
detector should narrow to it automatically. If declarations remain absent, the
accepted candidate must still come from bounded current SDK gaps and close the
entire exact-class chain. Empty LocalPlayers, invalid Count/Capacity, multiple
complete chains, or a missing exact class set require a new capture or detector
research—not an old offset.

### 5. Inspect the complete Actor List path

Require `actor_list.status == unique`, with one viable and one accepted path.
Verify each edge and array geometry separately:

- exact `CurrentLevel`/`PersistentLevel` reflected declaration and its pointer
  recipe;
- Level -> UObject/native container offset and pointer recipe;
- container-relative Array field offset;
- Data, Count, Capacity, data-pointer, and element-pointer recipes; and
- exact Actor membership, WorldSettings at element zero, and direct Level
  ownership.

Do not substitute `ActorsForGC`, a streamed Level's array, a `UWorld::Levels`
array, or an actor-shaped array with no direct Level ownership. If more than one
candidate survives, preserve every candidate and rejection record and improve
the semantic invariant; do not pick the historical offset or largest array.

### 6. Validate detached publication and migrate the consumer

After capture, verify:

```powershell
$report = Get-Content '.\output\uworld-path-refresh-YYYYMMDD-HHMMSS\selected-offsets-discovery-report.json' -Raw | ConvertFrom-Json
$report.core_complete
$report.core_detectors | Where-Object discovery -eq 'runtime::GWorld'
$report.target_outcomes | Where-Object target -in @('player_controller', 'actor_list')
```

Then inspect `selected-offsets.rs`, `selected-offsets-provenance.json`, and
`selected-offsets-runtime-sdk.h`. Require the same build/capture identity, typed
coordinate kinds, pointer recipes, array geometry, and symbol/provenance
bijection. Migrate `../external` from generated typed artifacts or generated
bindings. Do not copy a flattened table by hand: specifically preserve the
LocalPlayers Array contract and the separate Actor Container/Actor Array
coordinates.

Finally, re-read GWorld before publishing a dependent snapshot. If it changes
or becomes unavailable during traversal, discard all World-dependent state and
retry from the root; live object addresses are not stable across travel.

## Failure-mode matrix

| Observation | Correct result | Forbidden response |
|---|---|---|
| No catalog GWorld target decodes | `unsupported`/`missing`; refresh the closed pattern decoder. | Reuse the old `UWORLD` RVA or writable-scan first non-null qword. |
| Zero viable GWorld storages | `missing`. | Choose a retained World object directly from GObjects. |
| More than one viable GWorld storage | `ambiguous`. | Use first match, catalog order, or historical RVA. |
| Raw storage value is an exact World | Reject production GWorld candidate unless the authority contract is intentionally redesigned. | Silently change Xe to Raw. |
| World changes or decodes null during traversal | Invalidate Level/GameInstance/player/actor state and recapture/retry. | Keep the last good graph. |
| `CurrentLevel` and `PersistentLevel` produce distinct valid Levels | Actor List `ambiguous`. | Prefer the name `CurrentLevel` or the older offset. |
| Exact ActorLevel declaration is absent | Actor List `unsupported`. | Scan all UWorld qwords and call any Level-shaped pointer authoritative. |
| LocalPlayers count is zero or invalid | Ownership chain `missing`. | Read element zero anyway or use a later element. |
| Multiple complete ownership chains survive | `ambiguous`. | Publish component offsets independently. |
| Actor array has a non-Actor non-null element | Reject that candidate. | Accept because most entries look like Actors. |
| Tombstones exceed the bounded three-quarter rule | Reject that candidate. | Ignore nulls until a plausible subset remains. |
| Candidate is Actor-shaped but not headed by exact WorldSettings/directly owned by Level | Reject that candidate. | Substitute it for the primary Actors array. |
| `ActorsForGC` is unique while primary Actors is not | Primary Actor List remains unresolved. | Alias `ActorsForGC` to `ACTORS_ARRAY`. |
| External number disagrees with accepted current build | Treat external source as stale consumer state. | Feed the external number back into discovery. |

## Evidence ledger

| Claim | Primary evidence | Confidence |
|---|---|---|
| `UWORLD` is module storage, not a `UWorld *` | [`docs/CONTEXT.md`](../CONTEXT.md#L426), [`src/gworld.rs`](../../src/gworld.rs#L17), generated `StorageRva` | High |
| Current `UWORLD` is `0x11EBE2A8` with 16/1/1 accounting | [current discovery report](../../output/2607.1.2.3/selected-offsets-discovery-report.json#L165) | High, build-specific |
| LocalPlayers must be proved through one World -> GameInstance -> LocalPlayers[0] -> PlayerController chain | [`src/runtime_offsets.rs`](../../src/runtime_offsets.rs#L3990), current target report | High |
| Current LocalPlayers field is `0x58`, Raw header/Data, Xe element zero | [generated recipe](../../output/2607.1.2.3/selected-offsets.rs#L435) | High, build-specific |
| Actors is a Level -> native container -> Array path, not one number | [`src/runtime_offsets.rs`](../../src/runtime_offsets.rs#L276), [runtime SDK](../../output/2607.1.2.3/selected-offsets-runtime-sdk.h#L19) | High |
| Current Actor path is `0x750` Xe -> `0x50` Xe -> `0x0` Raw header with standard geometry | [generated recipe](../../output/2607.1.2.3/selected-offsets.rs#L363) | High, build-specific |
| Current Actor cohort passed exact membership, WorldSettings-head, and direct-Level ownership | [current target report](../../output/2607.1.2.3/selected-offsets-discovery-report.json#L375) | High, build-specific |
| External `CURRENT_LEVEL = 0x7D8` is stale for this capture | [`address.rs`](../../../external/src/game/address.rs#L12), exact reflected/generated `0x750` | High, build-specific |
| External `ACTORS_ARRAY = 0x50` names the Actor Container edge | External consumption at [`mod.rs`](../../../external/src/game/mod.rs#L2612), generated split recipe | High |
| Engine semantics associate World, GameInstance/LocalPlayers, Level, and Actors | Epic `UWorld`, `UGameInstance`, and `ULevel` API documentation linked above | High for semantics; no TslGame numeric authority |
| Live/static observations support encrypted module storage | Read-only CE PID 35564 session and Ghidra `/current-6A6366E0` xrefs/decompile | Corroborative only |
