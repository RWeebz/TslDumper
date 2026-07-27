# Dumper offset-catalog integration evidence

Date: 2026-07-26

## Question

Which claims in the supplied `2607.1.1.101` offset catalog are already
supported by Dumper's current primary evidence, which are missing or
conflicting, and which do not map to the runtime/publication contract?

This note records evidence and schema mapping. The live probe attempts and the
production candidate-generation change are described below; no catalog value
was selected merely from this note or from an oracle.

## Classification

- **already discovered** — the current accepted bootstrap, generated SDK, or
  selected property-alias output contains the same value and meaning.
- **missing** — Dumper can represent the claim, but the current capture has no
  complete accepted value or path recipe.
- **conflicting** — current accepted primary evidence contains a different
  value, recipe, or layout for the same meaning.
- **capture-only** — a bounded read-only capture descriptor, deliberately
  outside runtime-offset publication.
- **unsupported/unmapped** — the public schema has no matching semantic field
  or target, the owner/meaning is not proved, or only an oracle/research bound
  supplies the claim.

For compound claims, the offset and pointer recipe are split when their
classifications differ. A reflected scalar can therefore be already discovered
while its catalog pointer recipe remains unsupported/unmapped.

This audit also records the evidence disposition behind those classifications:

- **SDK exact / selected** — a current exact reflected path is present in the
  selection manifest and generated selected provenance. This proves only the
  scalar/inline offset selected by that path, not an associated pointer recipe.
- **SDK exact / selection-capable** — the current SDK has an exact property
  boundary and type that an explicit, non-reserved exact-path alias can select,
  but the current manifest/output does not select it. An obfuscated property
  name does not by itself prove the catalog's semantic label.
- **live-semantic-needed** — the runtime schema can represent the edge or
  geometry, but a current-invocation live selector must prove it. If the field is
  unreflected, candidate nomination may also need a bounded SDK-gap seam.
- **capture-only/unmapped** — the value is a research bound/descriptor or the
  current publication contract has no semantic slot for it.
- **conflicting** — accepted current evidence disagrees with the catalog at the
  claimed semantic boundary. A coincident interior byte is not an exact field.

## Evidence boundary and build identity

The authoritative current artifacts are two separate invocations:

| Artifact | Build | Module timestamp / image size | Capture |
|---|---|---|---|
| `output-full-pipeline-20260726-134703/offsets-provenance.json:4-8` | `v2607.1.1.103` | `0x6A59CC87` / `0x19CE9000` | `capture-42848-1785048452796351800` |
| `output-selected-runtime-v2/selected-offsets-provenance.json:4-8` | `v2607.1.1.103` | `0x6A59CC87` / `0x19CE9000` | `capture-38304-1785049980762614900` |
| `output-runtime-enrichment-live-admin-4/offsets-provenance.json` | `v2607.1.1.103` | `0x6A59CC87` / `0x19CE9000` | `capture-27932-1785068296885852100` |

They may corroborate a claim, but their selections must not be merged as if
they were one invocation. `BuildIdentity` includes `game_version` as well as
module identity (`src/sdk_snapshot.rs:12-25`), so the catalog's
`2607.1.1.101` string is a real mismatch even though its timestamp and image
size equal the artifacts' values. That mismatch is unresolved; catalog
numbers remain oracle-only.

Current primary evidence used here is limited to current source, these
generated artifacts, the retained captures, and the repository policy/ADRs.
The on-disk `../external` source and `../external/out.txt` are primary records
of that consumer's behavior, but repository policy makes the consumer a
behavioral oracle rather than authority for current numeric values. The
catalog itself is also oracle-only.

`docs/CONTEXT.md:29-60` requires current-invocation provenance and treats
reference-build values as diagnostics. ADR 0017 exposes five selectable
runtime targets and permits arbitrary reflected fields only as property
aliases (`docs/adr/0017-tui-selected-runtime-discovery-targets.md:63-118`,
`:124-140`). The implemented target set is `ActorList`,
`PlayerController`, `LocalPawn`, `CameraManager`, and `RootComponent`
(`src/runtime_selection.rs:16-31`); their aliases and required discoveries
are at `src/runtime_selection.rs:51-83`. The lower-level representable IDs
are the fourteen entries at `src/sdk_snapshot.rs:190-205`.

An explicit property alias is resolved only from a supported exact SDK path and
retains `gobjects_reflection` provenance (`src/selected_publication.rs:403-463`).
Automatic semantic names and `BONE_ARRAY` are reserved against manifest
smuggling (`src/offset_generator.rs:17-47`, `:311-329`). Consequently an exact
SDK field can be selection-capable without being present in the current
selected catalog, and a reserved canonical name still requires its intended
runtime/canonical-selection route. The current selected scalar inventory is
`output-selected-runtime-v2/selected-offsets.rs:27-61`; its target availability
remains unsupported at
`output-selected-runtime-v2/selected-offsets-provenance.json:26-38`.

Path shorthand used below:

- **Full index**:
  `output-full-pipeline-20260726-134703/sdk-index.json`.
- **Selected index**: `output-selected-runtime-v2/sdk-index.json`.
- **Engine header** (`Engine_classes.h` below):
  `output-selected-runtime-v2/DUMP/Engine_classes.h`.
- **TslGame header** (`TslGame_classes.h` below):
  `output-selected-runtime-v2/DUMP/TslGame_classes.h`.
- **TslGame structs** (`TslGame_struct.h` below):
  `output-selected-runtime-v2/DUMP/TslGame_struct.h`.

For the 40 MB indexes, `/...` citations are narrow JSON key/filter paths, not
line numbers.

## Bootstrap and globals

The full artifact publishes `XENUINE_DECRYPT`, `UWORLD`, `GNAMES`, and
`GOBJECTS` at `output-full-pipeline-20260726-134703/offsets.rs:34-40`;
`RUNTIME_ENRICHMENT` is `None` at line 41.

| Catalog claim | Runtime/publication mapping | Classification | Current evidence |
|---|---|---|---|
| UWorld RVA `0x11DFA228`, Xe | bootstrap `UWORLD`; `RuntimeOffsetId::GWorld` | **already discovered** | Exact RVA in `offsets.rs:35`; current snapshot has the GWorld ID. |
| Xe decrypt RVA `0x1047DA28` | bootstrap `XENUINE_DECRYPT` | **already discovered** | Exact RVA in `offsets.rs:34`; unique record at Full index `/bootstrap_discoveries[id=xe_decrypt]`. |
| GNames RVA `0x12082EB0`, Xe | bootstrap `GNAMES.storage_rva` and root operations | **conflicting** | Current accepted storage is `0x12082ED0`, twenty bytes later, with three Xe/dereference stages (Selected index `/bootstrap_discoveries[id=g_names]/evidence/outcome/detail/value`). |
| GObjects array RVA `0x11DBACE0`, Xe | `GOBJECTS.array_storage_rva` / `array_pointer` | **already discovered** | Exact RVA; accepted array-storage pointer recipe is Xe key `1` (`offsets.rs:40`; Full index `/bootstrap_discoveries[id=g_objects]`). |
| GObjects count RVA `0x11DBACE8` | `GOBJECTS.count_storage_rva` | **already discovered** | Exact RVA and `+8` relation in `offsets.rs:40`. |
| FUObjectItem size `0x18` | `GObjectsRegistryRecipe.item_stride` | **already discovered** | Exact stride in `offsets.rs:40`. |
| FUObjectItem object member `+0x0` | `GObjectsRegistryRecipe.item_object_offset` | **already discovered** | Exact member in `offsets.rs:40`. |
| FUObjectItem serial `+0x10` | no `GObjectsValue`/selected-recipe field | **unsupported/unmapped — capture-only/unmapped** | Current public bootstrap value stores array storage, stride, object member, count delta, and array-root Xe data only (`src/sdk_snapshot.rs:332-341`). No current primary record consumes or proves a serial member. |
| FUObjectItem object encoding Xe | no item-object decoder field | **conflicting** | Current array root is Xe, but object slots are read directly from `array + index * stride + item_object_offset` (`src/objects.rs:234-243`, `:648-662`). The catalog moves Xe to a different boundary. |
| Maximum objects `4,000,000` | capture/parser safety policy, not publication | **conflicting (capture policy)** | There is no published catalog field, and current object loading rejects counts above `1,000,000` (`src/objects.rs:461-464`). `4,000,000` cannot describe current production behavior. |
| Name chunks `+0x0` | `GNamesRootRecipe.chunks_member_offset` | **already discovered** | Exact value in `offsets.rs:38`. |
| Name chunk count `+0x8` | `chunk_count_member_offset` | **already discovered** | Exact value in `offsets.rs:38`. |
| Name element count `+0x10` | `element_count_member_offset` | **already discovered** | Exact value in `offsets.rs:38`. |
| Name elements/chunk `0x41C8` | generated `CHUNK_SIZE` | **already discovered** | `offsets.rs:39`; decimal `16840` at Full index `/bootstrap_discoveries[id=g_names]/outcome`. |
| Name-entry string `+0x10` | operational parser only; no root-recipe field | **already discovered operationally; publication unsupported/unmapped** | Current parser consumes the string at byte 16 (`src/names.rs:671-704`, `:823-829`). `GNamesValue` has root/count/entry-Xe fields but no string-member displacement (`src/sdk_snapshot.rs:321-330`), so the number is current behavior but not a publishable root-recipe item. |

## UObject and reflection layout

The current accepted narrow index records are Full index
`/bootstrap_discoveries[id=u_object_layout]` and
`/bootstrap_discoveries[id=reflection_layout]`. The identity-gated pinned program uses
reflection setup RVA `0x00644CF0`, selector displacement `0x78`, and
property-offset storage `0x88` (`src/pinned_sdk.rs:232-244`, `:415-424`).

| Catalog claim | Runtime/publication mapping | Classification | Current evidence |
|---|---|---|---|
| UObject flags `+0x08` | pinned capture input; no `UObjectLayoutValue` field | **already discovered operationally; publication unsupported/unmapped** | The current identity-gated pinned definition uses `+8` (`src/pinned_sdk.rs:232-244`), but the semantic snapshot layout cannot carry it (`src/sdk_snapshot.rs:428-446`). |
| UObject class `+0x10` | `UObjectLayoutValue.class` | **already discovered** | Exact current layout value. |
| UObject outer `+0x18` | `UObjectLayoutValue.outer` | **already discovered** | Exact current layout value. |
| Internal index `+0x20` | `UObjectLayoutValue.internal_index` | **already discovered** | Exact current layout value. |
| Name index `+0x24` | `UObjectLayoutValue.name_index` | **already discovered** | Exact current layout value. |
| Name number `+0x28` | `UObjectLayoutValue.name_number` | **already discovered** | Exact current layout value. |
| UObject header `0x30` | `UObjectLayoutValue.size` | **already discovered** | Exact current layout size. |
| UField next `+0x30` | `ReflectionLayoutValue.ufield_next` | **already discovered** | Exact current value. |
| UStruct super `+0x38` | `ustruct_super` | **already discovered** | Exact current value. |
| UStruct properties size `+0x50` | `ustruct_properties_size` | **already discovered** | Exact current value. |
| UStruct children `+0x58` | `ustruct_children` | **conflicting** | Current accepted children and child-properties offsets are both `0x70`. The legacy UObject-backed ABI deliberately follows this chain (`src/reflection_layout.rs:2024-2046`). |
| UStruct property link `+0x70` | no separately consumed/public property-link semantic | **unsupported/unmapped — capture-only/unmapped** | `0x70` is currently the accepted children/child-properties chain; equating it to a distinct PropertyLink would change semantics. `ReflectionLayoutValue` has no PropertyLink member (`src/sdk_snapshot.rs:477-500`). |
| UProperty flags `+0x48` | `uproperty_flags` | **already discovered** | Exact current value. |
| UProperty encrypted offset `+0x78` | `uproperty_offset` plus decoder program | **conflicting** | Current accepted storage is `0x88`; `0x78` is the selector displacement, not the storage member. |
| UProperty element size `+0x64` | `uproperty_element_size` | **already discovered** | Exact current value. |
| UProperty array dim `+0x38` | `uproperty_array_dim` | **already discovered** | Exact current value. |
| UProperty metadata `+0x90` | semantically vague; no exact publication mapping | **unsupported/unmapped — capture-only/unmapped** | The number coincides with current `uproperty_type_data`, but the catalog does not establish that “metadata” means that field. Numeric coincidence cannot rename an accepted reflection role. |
| UFunction native `+0x108` | no `ReflectionLayoutValue` field | **unsupported/unmapped — capture-only/unmapped** | The public reflection layout (`src/sdk_snapshot.rs:477-500`) has no native-function member and no current primary record proves this displacement. |
| UFunction flags `+0xE8` | `ufunction_flags` | **conflicting** | Current accepted value is `0x124`. |
| UEnum names `+0x48` | `uenum_names` | **already discovered** | Exact current value. |
| Complete catalog bit-decode constants | bootstrap decoder values, but exact catalog constants absent from the handoff | **unsupported/unmapped — capture-only/unmapped** | Current accepted artifacts already contain current-invocation decoders. The initiating message, not retained here, is the only catalog source; absent constants cannot be audited or copied from the handoff. |
| Property decoder block `0x28410B..0x284970`, selector LEA `0x284111`, displacement `0x78`, result `R8d` | code-site oracle data, not a publication field | **conflicting (site/storage); selector component corroborated** | The identity-gated current setup site is `0x00644CF0`, accepted storage is `0x88`, and only selector displacement `0x78` agrees (`src/pinned_sdk.rs:232-242`, `:406-424`). The mismatched catalog block cannot replace dynamic discovery. |

## World, player, and actor paths

The compound publication mappings are:

- actor list: `CURRENT_LEVEL`, `ACTOR_CONTAINER`, `ACTORS_ARRAY`;
- player controller: `GAME_INSTANCE`, `LOCAL_PLAYERS`, `PLAYER_CONTROLLER`;
- local pawn: `LOCAL_PAWN` / `CONTROLLER_PAWN`;
- camera manager: `PLAYER_CAMERA_MANAGER`;
- root component: `ROOT_COMPONENT`.

The pre-change retained discovery reports ActorList **missing** with seven
examined and zero viable candidates (Selected index
`/runtime_discoveries[id=actors_array]` and
`/runtime_target_outcomes[target=actor_list]`;
`output-full-pipeline-20260726-134703/offsets-discovery-report.json:313-331`).
That retained diagnostic is declaration-only and predates the current
SDK-gap nomination seam. It remains useful historical evidence, but the
current source and the self-contained replay now close both enrichment
branches. The selected live capture also leaves
RootComponent dependency-blocked by ActorList
(`output-selected-runtime-v2/selected-offsets-discovery-report.json:83-106`).

| Catalog claim | Runtime/publication mapping | Classification | Current evidence |
|---|---|---|---|
| UWorld -> GameInstance `+0xA70`, Xe | `RuntimeOffsetId::GameInstance`; PlayerController target | **production live-published** | Selected SDK renders `0xA68..0xA8F` as padding (`output-selected-runtime-v2/DUMP/Engine_classes.h:9502-9504`). Research and CE/DBK independently revalidated the path. Fresh production capture `capture-27932-1785068296885852100` selected exactly one SDK-gap path and published this Xe edge in `output-runtime-enrichment-live-admin-4/offsets.rs`. |
| UWorld -> GameState `+0x3E0`, Xe | no runtime ID or selectable target | **unsupported/unmapped — capture-only/unmapped** | `+0x3E0` lies inside current `UWorld` padding `0x378..0x40F` (`Engine_classes.h:9479-9481`); there is no `RuntimeOffsetId` or selected target for this edge (`src/sdk_snapshot.rs:190-205`, `src/runtime_selection.rs:16-31`). |
| GameInstance -> LocalPlayers `+0x50`; Raw TArray data, Xe elements | `RuntimeOffsetId::LocalPlayers`; PlayerController target | **production live-published** | Selected SDK renders `UGameInstance +0x50..+0xFF` as padding (`Engine_classes.h:4267-4272`). The fresh production capture uniquely retained direct geometry data `+0`, count `+8`, capacity `+0xC`, Raw data, and Xe elements in `RUNTIME_ENRICHMENT`. |
| LocalPlayer -> PlayerController `+0x38`, Xe | `RuntimeOffsetId::PlayerController`; PlayerController target | **production live-published** | `+0x38` lies in inherited `UPlayer` padding `0x30..0x3F` (`Engine_classes.h:7543-7549`, `:5614-5619`). Fresh production gap nomination uniquely closed the Xe edge to the exact retained PlayerController class family and published it without importing the catalog value. |
| PlayerController AcknowledgedPawn scalar `+0x4C8` | exact reflected property alias `ACKNOWLEDGED_PAWN` | **already discovered — SDK exact / selected** | Current SDK has the encrypted pawn storage at `Engine_classes.h:1450-1454`; the explicit exact selector is at `offset-selections-v5.toml:351-361`, selected output is `0x4C8` at `selected-offsets.rs:28`, and `gobjects_reflection` provenance is retained at `selected-offsets-provenance.json:64-81`. |
| Live PlayerController -> AcknowledgedPawn Xe edge | `RuntimeOffsetId::AcknowledgedPawn`; LocalPawn target | **missing — live-semantic-needed** | The scalar alias carries no recipe. The selected runtime record is dependency-blocked by PlayerController and remains `unsupported`, `0/0/0` (Selected index `/runtime_discoveries[id=acknowledged_pawn]`). |
| Controller::Pawn scalar `+0x420` | exact reflected property; canonical `CONTROLLER_PAWN` | **already discovered — SDK exact / selected** | Current SDK names encrypted `AController::Pawn` at `Engine_classes.h:450-453`. SDK normalization now derives the exact target carried by `TEncryptedObjectPtr<T>` during capture and current-schema load; detached regeneration publishes `CONTROLLER_PAWN = 0x420` with `gobjects_reflection` authority. This scalar still claims no live Xe recipe. |
| Live Controller -> Pawn Xe path | `RuntimeOffsetId::ControllerPawn`; LocalPawn target | **missing — live-semantic-needed** | The selected record is dependency-blocked by PlayerController and is `unsupported`, `0/0/0` (Selected index `/runtime_discoveries[id=controller_pawn]`). |
| PlayerCameraManager scalar `+0x4F0` | exact reflected property alias | **already discovered** | Named at Engine header `:1457` and selected as `PLAYER_CAMERA_MANAGER` at `selected-offsets.rs:47`. |
| Live Controller -> CameraManager Raw path | `RuntimeOffsetId::PlayerCameraManager`; CameraManager target | **missing — live-semantic-needed** | `PLAYER_CAMERA_MANAGER = 0x4F0` is only a scalar alias; the selected runtime record is dependency-blocked by PlayerController and is `unsupported`, `0/0/0` (Selected index `/runtime_discoveries[id=player_camera_manager]`). |
| CurrentLevel scalar `+0x228` | exact reflected property / `CURRENT_LEVEL` alias | **already discovered — SDK exact / selected** | Current SDK names encrypted `CurrentLevel` at Engine header `:9468`; detached regeneration now publishes `CURRENT_LEVEL = 0x228` after exact encrypted-wrapper target normalization. |
| Live UWorld -> ULevel Xe edge | ActorList `CURRENT_LEVEL` path edge | **missing — live-semantic-needed** | The scalar declaration alone cannot publish the missing compound ActorList recipe. |
| ULevel actor field `+0x160`, Xe wrapper | ActorList `ACTOR_CONTAINER` edge | **production live-published** | Fresh production rediscovery scanned the SDK gap, admitted one of 115 actor candidates, and published the Xe native-container edge. Selection used primary-Level actor invariants and did not consume `+0x160` as an oracle. |
| Actor header data `+0`, count `+8`, capacity `+0xC` | ActorList `ArrayGeometry` | **production live-published** | Production uniquely retained the direct 16-byte header geometry after validating the current actor cohort. |
| Actor header data pointer Raw | ActorList `data_pointer` | **production live-published** | Fresh machine-readable provenance records Raw data decoding for the accepted actor array. |
| Actor elements Raw | ActorList `element_pointer` | **production live-published** | Fresh machine-readable provenance records Raw element decoding after every non-null entry closed through retained Actor-class identity, including generated asset-package subclasses. |
| Actor count bound `20,000` | bounded read-only capture policy | **capture-only** | Current production detector instead uses `MAX_RUNTIME_ARRAY_ELEMENTS = 1,048,576` and `count <= capacity` (`src/runtime_offsets.rs:14`, `:4248-4273`); the catalog bound must not publish. |
| Actor capacity bound `40,000` | bounded read-only capture policy | **capture-only** | Same policy mismatch; no per-target publication field exists. |
| RootComponent scalar `+0x358` | exact reflected property alias | **already discovered — SDK exact / selected** | Current SDK names the encrypted field at Engine header `:84`; detached regeneration now publishes `ROOT_COMPONENT = 0x358` with property-only authority and no implied pointer recipe. |
| Live Actor -> RootComponent Xe path | `RuntimeOffsetId::RootComponent`; RootComponent target | **missing — live-semantic-needed** | ActorList blocks the required cohort-based live path selection; the selected target and record are `unsupported`, `0/0/0` (`selected-offsets-discovery-report.json:82-106`; Selected index `/runtime_discoveries[id=root_component]`). |
| SceneComponent RelativeLocation `+0x340` | `RuntimeOffsetId::RootComponentTranslation` / property alias | **already discovered** | Current SDK names the exact field (`Engine_classes.h:8227-8233`). |
| SceneComponent ComponentToWorld `+0x350` | `RuntimeOffsetId::ComponentToWorld` | **missing — live-semantic-needed** | `+0x350` is inside current padding after `Mobility` (`Engine_classes.h:8227-8233`). A unique runtime record can be emitted as `COMPONENT_TO_WORLD` by the full generator (`src/offset_generator.rs:869-877`), but the five-target selected contract has no ComponentToWorld target and the selected index contains no such record. Live native-layout proof is required; selected-publication support would additionally need a contract decision. |
| Pawn PlayerState `+0x438` | reflected scalar alias `PLAYER_STATE` | **already discovered — SDK exact / selected** | Current SDK names encrypted `APawn::PlayerState` at `Engine_classes.h:1288`; explicit selector/provenance is retained at `offset-selections-v5.toml:363-373`, `selected-offsets.rs:49`, and `selected-offsets-provenance.json:554-574`. |
| Pawn PlayerState Xe recipe | no property-alias recipe field | **unsupported/unmapped — capture-only/unmapped** | Scalar property publication cannot encode its pointer decoder. |
| Character Mesh `+0x480` | selected property alias `MESH` | **already discovered** | Named SDK field (`Engine_classes.h:357`) and selected alias (`selected-offsets.rs:45`). |
| Mesh Raw recipe | no property-alias recipe field | **unsupported/unmapped — capture-only/unmapped** | The runtime target contract does not expose a Mesh path; the selected `MESH` item is scalar-only. |
| CharacterMovement `+0x4A0` | reflected property alias candidate | **already discovered** | Current SDK names an encrypted `CharacterMovement` field (`Engine_classes.h:369`). |
| CharacterMovement Xe recipe | no runtime target or property-alias recipe field | **unsupported/unmapped — capture-only/unmapped** | The scalar is known; its pointer decoder is not publishable through the alias. |
| Actor components TArray `+0x1D8` | no runtime ID/target | **conflicting** | Current `AActor::Tags` is a `TArray<FName>` beginning at `+0x1D0` and spanning through `+0x1DF`; `+0x1D8` is its interior, not an actor-component array boundary (Selected index `/packages/Engine/classes[cpp_name=AActor]/properties[name=Tags]`). No publication slot exists. |
| Actor-components Raw data/elements | no runtime ID/target | **unsupported/unmapped — capture-only/unmapped** | No matching array-recipe publication. |
| Actor-components count/cap bounds `32` / `128` | bounded read-only capture policy | **capture-only** | No matching publication fields. |

### Live proof for `ULevel + 0x160` and the remaining production gate

The selected schema-9 `ULevel` has size `0x350`, super size `0x30`, a
property at `+0x158` of size 8, and its next property at `+0x1A8` (Selected
index `/packages/Engine/classes[cpp_name=ULevel]`). It therefore proves
`0x160..<0x1A8` as a qword-aligned unreflected SDK gap, not as an actor field
or recipe.

Current production code now nominates qwords from SDK-proved gaps without
using a numeric oracle (`src/runtime_offsets.rs:679`, `:997`). Native candidates
are evaluated only at the direct 16-byte header (`src/runtime_offsets.rs:713`),
then must begin with an exact retained `Engine.WorldSettings` instance and have
every retained Actor directly owned by the current Level
(`src/runtime_offsets.rs:751`, `:950`). The relocation/alias/decoy regressions
exercise those rules (`src/runtime_offsets.rs:6161-6421`). The retained older
ActorsArray result remains seven examined, zero viable, and missing; it predates
this seam and is not rewritten as accepted evidence.

The generated `ULevel` also has a reflected `ActorCluster` pointer at
`+0x1E0` (`Engine_classes.h:5425`), but the current capture did not establish
that cluster as the active current-level enumeration path. The current
external consumer uses `ACTORS_ARRAY = 0x160`
(`../external/src/game/address.rs:17`). Its loop Xe-decodes the Level field,
then reads the wrapper data/count and accepts actor elements
(`../external/src/game/mod.rs:1818-1913`, `:1978-2015`).
`../external/out.txt:3614` and `:7150` record two successful 1,706-actor
passes. The log does not record the numeric Level field, module build
identity, wrapper address, or selected data/element recipes. Source and log can
therefore demonstrate consumer behavior but cannot prove that the logged run
used the current source value or current `v2607.1.1.103` module. The handoff's
stale `+0xF0` candidate is explicitly excluded and supplies no current primary
evidence.

The read-only prototype first enforced the production v2 driver gate. Two
attempts against PID 40948 stopped before candidate reads because the loaded
driver answered with the historical v1 handshake. After recovering that exact
protocol from the local historical driver source, the prototype added a
bounded, read-only v1 adapter for research only; production remains v2-only.
The resulting `actor-path-probe-result.json` binds the observation to PE
timestamp `0x6A59CC87`, image size `0x19CE9000`, and SDK version
`v2607.1.1.103` (`actor-path-probe-result.json:10-23`). It proves:

- `UWorld` at `0x000002A08E45E020`, Xe `CurrentLevel +0x228` at
  `0x000002A107DAA500`, and `ULevel +0x160` Xe to the non-GObject container
  `0x000002A11C0AA3A0` (`actor-path-probe-result.json:24-35`, `:112-120`);
- a direct header with Raw data `0x000002A08E8C0DC0`, count 129, capacity 204,
  and Raw elements (`actor-path-probe-result.json:134-145`);
- all 128 non-null elements close through current live GObjects identity,
  current SDK Actor inheritance, and `Outer == current Level`, with no duplicate
  pointers; element zero is `Engine.WorldSettings`
  (`actor-path-probe-result.json:146-158`); and
- exactly one primary viable field, `+0x160`
  (`actor-path-probe-result.json:296-298`).

The extended one-shot capture in `runtime-enrichment-probe-result.json` asks a
second question without feeding any ownership offset into selection. It scans
only qword positions proved unreflected by the selected SDK and requires each
forward reference to close through the retained GObjects walk, exact captured
class inheritance, and an independently acyclic outer chain. Exactly one
complete path survives:

- `UWorld +0xA70` with Xe -> `TslGame.TslGameInstance`;
- `UGameInstance +0x50` direct array layout data `+0`, count `+8`, capacity
  `+0xC`; Raw data, count 1, capacity 4;
- element zero with Xe -> `TslGame.TslLocalPlayer`; and
- inherited `UPlayer +0x38` with Xe ->
  `TslGame.TslEntryPlayerController`.

Only after uniqueness is established does the prototype compare the selected
locations with the supplied catalog, and all three match. Cheat Engine CR3
reads independently reproduce the encrypted qwords and the direct array
header. Ghidra contains multiple compiled qword reads at object `+0xA70`; that
static observation is corroboration only and does not name or select the role.

Production now falls back from absent exact ownership declarations to
contiguous SDK-proved gap windows for `Engine.World`, `Engine.GameInstance`,
and the inherited `Engine.Player` portion of LocalPlayer. The same complete
chain validator runs across those disjoint windows. Public-boundary tests cover
relocation, wrong-class decoys, and two complete paths remaining ambiguous.
The self-contained current-schema replay deliberately omits all three
ownership declarations, crosses SDK JSON serialization and runtime reattach,
then asserts `RUNTIME_ENRICHMENT = Some(...)` during detached generation.

Cheat Engine independently read the same current process/module identity,
Level pointer, Xe wrapper, Raw direct header, and initial actor elements. It
also distinguished the stale `+0xF0` wrapper as a different, duplicate-bearing
collection headed by `DefaultPhysicsVolume`. The broad research scan exposed
interior aliases through `+0x68` and `+0xF0`; this is why production accepts
only a direct header headed by the Level-owned WorldSettings. The Ghidra import
of the current executable dump completed, but its partial analysis produced no
useful static references for this native field, so no static claim is derived
from it.

An initial non-elevated production process-memory run failed at Windows module
snapshot with `Access Denied`, before semantic discovery. The loaded historical
driver could not be substituted because production correctly requires v2. This
was an environment/privilege gate, not semantic evidence; the later elevated
process-transport acceptance below supersedes it while preserving the failed
attempt as fail-closed transport evidence.

#### Fresh Cheat Engine/Ghidra repeat on a new process

A later read-only repeat attached Cheat Engine to a newly started
`TslGame.exe`, ephemeral PID 32964, after the earlier PID 40948 had exited.
CE's ordinary process reader was denied, but its already-loaded DBK driver
provided an explicit-CR3 read path (`0x74982F000` for this process). No memory
was patched, allocated, injected, or executed. The live module remained based
at `0x7FF61B140000` and its PE header again reported timestamp `0x6A59CC87`,
`SizeOfImage = 0x19CE9000`, and file size 432,967,680. Ghidra's static program
is the corresponding `TslGame_dump.exe`, SHA-256
`17F13F0B9E100CEC5A02150604FFCC97477C7CBFCDCE606F62BCBD86045D9F20`.
PID, CR3, module base, routine addresses, raw qwords, and heap addresses in this
paragraph are ephemeral research evidence only.

The exact repository GWorld AOB matched 16 executable sites in both CE and
Ghidra, at the same RVAs already enumerated in
`tslgame-production-gworld-aob-research.md`. The closed direct-store decode
made both stores at every site agree and produced the same 16 distinct storage
RVAs. Fifteen targets contained raw `0x0000FFE8C07B2B58`, which the freshly
read current Xe routine decoded to zero. The remaining target was the existing
`0x11DFA228` candidate; raw `0x4FE521A2C67B2B58` decoded to live World
`0x0000027F210DD030`. This preserves the required 16 examined / 1 viable / 1
accepted accounting without using match order or the known RVA to choose it.

The exact repository Xe consumer and GObjects AOBs each matched once in CE and
once in Ghidra, at RVAs `0x335454` and `0x39811E` respectively. The live Xe
storage decoded from the consumer still had RVA `0x1047DA28`; its current
bounded routine began at ephemeral `0x7FF48E0E0154`, decoded the encrypted-zero
sample to zero, and decoded the GWorld sample above. The GObjects code site
decoded the adjacent storage/count pair at RVAs `0x11DBACE0`/`0x11DBACE8`.
CE read a count of 226,912 and the current array base
`0x0000027E1B920000`. Static/live pattern bytes and match counts therefore
agree; no AOB or decoder change is justified.

From the newly decoded World, the live runtime tree independently reproduced:

- Xe `World +0x228` -> Level `0x0000027F2F131580`;
- Xe `Level +0x160` -> native container `0x0000027FAD71B320`;
- direct Raw actor data `0x0000027F0F002740`, count 129, capacity 204;
- Xe `World +0xA70` -> GameInstance `0x0000027EEEAD71D0`;
- direct `GameInstance +0x50` array with Raw data, count 1, capacity 4;
- Xe element zero -> LocalPlayer `0x0000027F99938C80`; and
- Xe `LocalPlayer +0x38` -> PlayerController `0x0000027F86947720`.

The retained current-build UObject decoders were used only as post-discovery
research oracles. They closed the live objects back to exact GObjects slots and
the exact retained class slots: World 4688, Level 4523, TslGameInstance 654,
TslLocalPlayer 1573, and TslEntryPlayerController 1752. All three ownership
outer chains were acyclic and terminated. The actor header contained 128
unique non-null entries and one null; all 128 mapped back to their exact
GObjects slots, all 128 class-super chains reached `Engine.Actor` slot 9, and
all 128 had `Outer ==` the current Level. Element zero closed to
`Engine.WorldSettings` class slot 4575. Ghidra independently shows numerous
compiled qword reads at object displacement `+0xA70`; broad `+0x50`, `+0x38`,
and `+0x160` instruction searches are non-semantic and remain corroboration or
rejected navigation evidence.

This repeat was fresh live research acceptance, not production publication.
`docs/CONTEXT.md` expressly prohibits production capture from invoking CE or
Ghidra or consuming their observed addresses/values. It strengthened the
detector/replay evidence, but only the later elevated `LiveRuntimeCapture`
created current machine-readable production provenance.

#### Elevated production acceptance

The production process transport was then run elevated against the same live
PID 32964, without CE/Ghidra as a transport or selection input:

```text
cargo run --quiet -- run --memory-transport process --semantic-discovery \
  --pattern-catalog pattern-catalog.yaml --generate --debug-discovery \
  --output output-runtime-enrichment-live-admin-4
```

Three preserved intermediate outputs demonstrate fail-closed behavior and the
regressions needed to reach acceptance:

1. `output-runtime-enrichment-live-admin/` rejected reflection because
   `UStruct.PropertiesSize` had no closing candidate. The validator had treated
   a process-varying property-cipher byte as raw aggregate state; it now decodes
   the complete instruction-derived offset program and validates the resulting
   owner-relative property offsets.
2. `output-runtime-enrichment-live-admin-2/` passed PropertiesSize, then rejected
   `{+0x48,+0x58}` as ambiguous `UEnum.Names` candidates. The selector had
   accepted one sparse non-empty array while treating the rest of the enum
   cohort as neutral; closure now requires cohort-wide non-`None` name support
   within the bounded semantic outlier allowance.
3. `output-runtime-enrichment-live-admin-3/` completed and published core
   offsets, but correctly left `RUNTIME_ENRICHMENT = None`: ActorsArray was
   `0/115`, while ownership was unique. All actor pointers existed in the
   retained snapshot; generated Blueprint subclasses were excluded because
   `/Game/...` SDK packages were unconditionally prefixed with `/Script/`.
   Package-kind-aware exact identity normalization and an integrated generated
   Actor regression corrected that boundary.

The fourth run produced capture
`capture-27932-1785068296885852100`. It retained 1,145,999 GNames elements in
69 chunks and accounted for all 226,912 GObjects slots. Its discovery report
sets both `core_complete` and `runtime_enrichment_complete` to `true`. Every
required detector is unique: bootstrap accounting is Decrypt `1/1/1`, GNames
`1/1/1`, GObjects `1/96/1`, ReflectionLayout `1/51/1`, UObjectLayout `1/96/1`;
runtime accounting is GWorld `1/16/1`, ActorsArray `1/115/1`, and each ownership
role `1/4/1` (shown as accepted/examined/viable here).

`output-runtime-enrichment-live-admin-4/offsets.rs` publishes
`RUNTIME_ENRICHMENT = Some(...)` with these independently discovered paths:

- Xe module `UWORLD` RVA `0x11DFA228`;
- Xe World `+0x228` -> Level, Xe Level `+0x160` -> native Actor container,
  then a Raw direct TArray at `+0x0` with count/capacity at `+0x8/+0xC` and Raw
  elements; and
- Xe World `+0xA70` -> GameInstance, direct LocalPlayers TArray at `+0x50`
  with Raw data/Xe elements, then Xe LocalPlayer `+0x38` -> PlayerController.

The same values appear in `offsets-provenance.json`, whose runtime records are
all `runtime_semantic`, unique, and tied to that capture ID. The supplied
catalog and CE/Ghidra observations remained post-discovery oracles only.

SDK target normalization also now derives the unique aggregate carried by
object wrappers such as `TEncryptedObjectPtr<ULevel>` and
`TEncryptedObjectPtr<APawn>` during capture and current-schema load. This is
derived declaration metadata only; it does not select Raw/Xe. Detached
regeneration therefore restores `CURRENT_LEVEL`, `CONTROLLER_PAWN`, and
`ROOT_COMPONENT`. Because the current AcknowledgedPawn declaration is
obfuscated, the explicitly selected `ACKNOWLEDGED_PAWN` property authority is
also reused under canonical `LOCAL_PAWN`, preserving the identical exact path
and provenance without inventing a recipe.

## Gameplay and private fields

Arbitrary scalar SDK properties can be selected as aliases, but that does not
create a pointer-recipe path or a new runtime target. Exact selected values
below come from the current SDK index and the explicit selectors in
`offset-selections-v5.toml`; generated constants and per-property provenance
remain in `output-selected-runtime-v2/selected-offsets.rs` and
`selected-offsets-provenance.json`. Conversely, an exact property that is absent
from the manifest and selected output is only selection-capable, not selected;
an obfuscated SDK name does not independently validate a catalog semantic name.

### Player state and vehicles

| Catalog claim | Runtime/publication mapping | Classification | Current evidence |
|---|---|---|---|
| PlayerState team `+0x9A8` | reflected property alias | **already discovered** | `ATslPlayerStateBase::TeamNumber` at `TslGame_classes.h:7883`. |
| Last team `+0x1448` | selected `TEAM_ID` alias | **already discovered** | Obfuscated current SDK field at `TslGame_classes.h:2960`; selected at `selected-offsets.rs:55`. |
| Character/player name `+0x1238` | reflected property alias | **already discovered** | `ATslCharacter::CharacterName` at `TslGame_classes.h:2917`. |
| Gender `+0xB58` | selected `GENDER` alias | **already discovered** | Named field at `TslGame_classes.h:1466`; selected at `selected-offsets.rs:42`. |
| Remote-view-pitch = PlayerState field `+0x14` | no named base field or derivation schema | **unsupported/unmapped — capture-only/unmapped** | Neither the base field nor an additive derived-offset alias is proved in current artifacts. Exact-path aliases resolve property boundaries; they cannot publish an unproved `base + 0x14` formula. |
| Vehicle rider `+0x2110` | selected `VEHICLE_RIDER_COMPONENT` | **already discovered** | Named field at `TslGame_classes.h:3175`; selected at `selected-offsets.rs:58`. |
| Last vehicle pawn `+0x270` | selected `LAST_VEHICLE_PAWN` | **already discovered** | Current vehicle-rider property at `TslGame_classes.h:19107`; selected at `selected-offsets.rs:44`. |
| Seat index `+0x230` | selected `SEAT_INDEX` | **already discovered** | Named field at `TslGame_classes.h:19105`; selected at `selected-offsets.rs:53`. |

### Mesh, bones, and render state

| Catalog claim | Runtime/publication mapping | Classification | Current evidence |
|---|---|---|---|
| Bone array `+0xE18` | `RuntimeOffsetId::BoneArray` alternative | **missing — live-semantic-needed** | `+0xE18` lies in `USkinnedMeshComponent` tail padding `0xC68..0xE1F` (`Engine_classes.h:8591-8595`). `BoneArray` can represent and full-generator-publish one selected offset (`src/sdk_snapshot.rs:190-205`, `src/offset_generator.rs:896-898`), but it is reserved against a property alias and is not one of the five selected targets. A current live semantic selector and a selected-publication contract decision are both pending. |
| Bone array `+0xE68` | `RuntimeOffsetId::BoneArray` alternative | **missing — live-semantic-needed** | `+0xE68` begins a current `USkeletalMeshComponent` padding span (`Engine_classes.h:8370-8378`). It is a mutually exclusive live candidate for the single `BoneArray` ID, not a second publishable array without a schema change. |
| Component-space buffer `+0xAE8` | no runtime ID/target | **unsupported/unmapped — capture-only/unmapped** | `+0xAE8` begins a current `USkinnedMeshComponent` padding span through `+0xB47` (`Engine_classes.h:8544-8549`); there is no named property or publication field. |
| Component-space buffer `+0xAF8` | no runtime ID/target | **unsupported/unmapped — capture-only/unmapped** | It is an interior address in the same unreflected padding span; an exact-path alias cannot select it. |
| Buffer selector `+0xB08` | no runtime ID/target | **unsupported/unmapped — capture-only/unmapped** | It is another interior address in the same padding span and has no publication field. |
| Bone stride `0x10` | no `BoneArray` stride field | **unsupported/unmapped — capture-only/unmapped** | The runtime ID stores one selected offset/path, not element geometry; the stride is at most a bounded capture descriptor without schema expansion. |
| Render submit timestamp `+0x758` | exact `UPrimitiveComponent` property alias candidate | **missing — SDK exact / selection-capable** | Current SDK has an exact obfuscated `float` property at `Engine_classes.h:7739`. An explicit non-reserved exact-path alias can select it, but no such selector/constant exists in `offset-selections-v5.toml` or `selected-offsets.rs:27-61`; the catalog semantic name remains oracle-only until explicitly adopted. |
| Render/on-screen timestamp `+0x75C` | exact `UPrimitiveComponent` property alias candidate | **missing — SDK exact / selection-capable** | Current SDK has the adjacent exact obfuscated `float` at `Engine_classes.h:7740`. It is likewise selection-capable but not currently selected, and the SDK name does not prove “render/on-screen.” |

### Weapons and recoil

| Catalog claim | Runtime/publication mapping | Classification | Current evidence |
|---|---|---|---|
| WeaponProcessor `+0xA48` | selected `WEAPON_PROCESSOR` alias | **already discovered** | Current scalar at `TslGame_classes.h:3722`; selected at `selected-offsets.rs:60`. |
| WeaponProcessor Raw recipe | no property-alias recipe field | **unsupported/unmapped — capture-only/unmapped** | The selected alias is scalar-only. |
| Equipped list `+0x208` | selected `EQUIPPED_WEAPONS` alias | **already discovered** | Selected at `selected-offsets.rs:38` from the current WeaponProcessor base property. |
| Arm state `+0x318` | exact `UWeaponProcessorComponent` property alias candidate | **missing — SDK exact / selection-capable** | Current SDK has an exact five-byte inline property at `TslGame_classes.h:19305-19310`, next to `OnRep_WeaponArmInfo` functions at `:19316-19317`. Current `CURRENT_WEAPON_INDEX` provenance already retains `0x318` as its first exact path component (`selected-offsets-provenance.json:274-297`), proving selection support. Two adjacent same-type fields prevent the function names from uniquely proving which catalog semantic applies; no independent arm-state alias is selected. |
| Current weapon `+0x338` | exact `UWeaponProcessorComponent` property alias candidate | **missing — SDK exact / selection-capable** | Current SDK has an exact `ATslWeapon*` boundary at `TslGame_classes.h:19312-19314`. It can be explicitly selected under a non-reserved alias, but the property name is obfuscated and the current manifest/output has no such alias. `CURRENT_WEAPON_INDEX = 0x319` is a different nested scalar. |
| Ammo `+0x10D8` (`u16`) | no exact owner/property boundary | **unsupported/unmapped — capture-only/unmapped** | In the surrounding weapon context, plausible owner `ATslWeapon_Gun` renders `+0x108F..+0x1107` as padding (`TslGame_classes.h:10420-10424`); the handoff does not bind the candidate to an exact owner or reflected property, so no exact selector can be authorized. |
| Shot counter `+0xA14` | owner/semantic boundary unproved | **unsupported/unmapped — capture-only/unmapped** | No current named property boundary or owner-specific semantic mapping is supplied. |
| Shot counter `+0xC80` | owner/semantic boundary unproved | **unsupported/unmapped — capture-only/unmapped** | If interpreted as `ATslWeapon_Gun`, it lies inside a reflected `TMap` starting at `+0xC38`; the handoff does not bind the candidate to a different exact owner. |
| Shot counter `+0xD00` | owner/semantic boundary unproved | **unsupported/unmapped — capture-only/unmapped** | No current exact property boundary or owner-specific semantic mapping is supplied. |
| Legacy ammo `+0xFE4` | owner/semantic boundary unproved | **unsupported/unmapped — capture-only/unmapped** | For plausible weapon owner `ATslWeapon_Gun`, `+0xFE4` lies in unreflected padding `0xE28..0x103F` (`TslGame_classes.h:10412-10416`). A private field remains possible, but there is no property alias or runtime semantic ID for it. |
| Recoil state `+0x11C0` | unreflected `ATslWeapon_Trajectory` gap; no runtime ID | **unsupported/unmapped — live-private proof needed** | Current SDK shows padding through `+0x11C7`, before the reflected `TMap` at `+0x11C8` (`TslGame_classes.h:10864-10870`). Padding is not a contradiction, but neither exact-path selection nor the current runtime schema can publish this private candidate without new semantic support. |
| Recoil state `+0x11D8` | no runtime ID/alias | **conflicting** | Falls inside the current `0x11C8..0x1217` reflected `TMap`, not a separate field. |
| Recoil state `+0x11DC` | no runtime ID/alias | **conflicting** | Falls inside the same reflected `TMap`. |
| Recoil state `+0x1210` | no runtime ID/alias | **conflicting** | Falls inside the same reflected `TMap`. |
| Recoil state `+0x1220` | catalog recoil-state scalar versus selected `WEAPON_TRAJECTORY_DATA` pointer | **conflicting** | The same number is already discovered as a named pointer at `TslGame_classes.h:10870` and selected at `selected-offsets.rs:61`, not as the claimed recoil-state scalar. |
| Recoil state `+0x121C` | unreflected `ATslWeapon_Trajectory` gap; no runtime ID | **unsupported/unmapped — live-private proof needed** | It lies in padding `0x1218..0x121F`, immediately before `WeaponTrajectoryData` (`TslGame_classes.h:10868-10870`). `SPECTATED_COUNT = 0x121C` belongs to a different owner and neither proves nor conflicts with this owner-qualified claim. |

### Camera, health, and roster

| Catalog claim | Runtime/publication mapping | Classification | Current evidence |
|---|---|---|---|
| Camera-cache location `+0x1780` | selected `CAMERA_CACHE_LOCATION` | **already discovered** | Selected at `selected-offsets.rs:32` from the current camera-cache aggregate. |
| Camera-cache FOV `+0x1790` | selected `CAMERA_CACHE_FOV` | **already discovered** | Selected at `selected-offsets.rs:31`. |
| Camera-cache rotation `+0x179C` | selected `CAMERA_CACHE_ROTATION` | **already discovered** | Selected at `selected-offsets.rs:33`. |
| View target `+0x440` | camera-manager semantic field | **conflicting** | Current camera manager has an obfuscated aggregate beginning at `+0x440`, while its exact named `ViewTarget` begins at `+0x1070` (`Engine_classes.h:1372-1389`). |
| Health flag `+0x22C` | no owner/runtime ID/alias | **unsupported/unmapped — capture-only/unmapped** | Owner and semantics are absent from current evidence; no exact SDK path can be formed. |
| Health value `+0x964` | no owner/runtime ID/alias | **unsupported/unmapped — capture-only/unmapped** | No authoritative owner or current semantic mapping. |
| Health value `+0x960` | no owner/runtime ID/alias | **unsupported/unmapped — capture-only/unmapped** | No authoritative owner or current semantic mapping. |
| Health value `+0x984` | no owner/runtime ID/alias | **unsupported/unmapped — capture-only/unmapped** | No authoritative owner or current semantic mapping. |
| Health value `+0x970` | no owner/runtime ID/alias | **unsupported/unmapped — capture-only/unmapped** | No authoritative owner or current semantic mapping. |
| Health value `+0x985` | no owner/runtime ID/alias | **unsupported/unmapped — capture-only/unmapped** | No authoritative owner or current semantic mapping. |
| Health value `+0x980` | no owner/runtime ID/alias | **unsupported/unmapped — capture-only/unmapped** | No authoritative owner or current semantic mapping. |
| Groggy/DBNO health `+0x1680` | reflected property alias | **already discovered** | Current SDK names `ATslCharacter::DBNOHealth` at `TslGame_classes.h:2994`. |
| GameState roster TArray `+0x430` | reflected property alias | **already discovered** | Current SDK names `AGameStateBase::PlayerArray` at `Engine_classes.h:815`. |
| PlayerState name `+0x430` | reflected property alias | **already discovered** | Current SDK names `APlayerState::PlayerName` at `Engine_classes.h:1666`. |
| PlayerState status `+0x47C` | no named property/alias | **unsupported/unmapped — capture-only/unmapped** | Current `APlayerState` has padding spanning this location (`Engine_classes.h:1677-1680`); exact-path selection requires a property boundary, and the semantic claim is oracle-only. |
| PlayerState account ID `+0x578` | reflected property alias | **already discovered** | Current SDK names `ATslPlayerStateBase::AccountId` at `TslGame_classes.h:7866`. |
| Character/animation DBNO `+0x931` | exact `UTslAnimInstance::bIsDBNO_CP` alias candidate | **missing — SDK exact / selection-capable, owner-qualified** | The selected SDK has a unique named bool at `TslGame_classes.h:13402-13404`. `MESH = 0x480` and `ANIM_SCRIPT_INSTANCE = 0xE30` are already selected (`selected-offsets.rs:45`, `:29`), so the animation-instance interpretation is structurally coherent. There is no direct `ATslCharacter +0x931` property; if the catalog intended a direct character member, that interpretation is unsupported. No DBNO animation bool alias is currently selected. |
| Character dead `+0x3515` | catalog scalar versus current property interior | **conflicting** | `+0x3515` lies inside the current `TSubclassOf<ATslParticle>` property at `+0x3510..+0x3517` (`TslGame_classes.h:3334-3338`), not at a character-dead scalar boundary. |
| Character visibility `+0xA9` | catalog scalar versus current property interior | **conflicting for direct `ATslCharacter`; otherwise owner-unmapped** | On the direct-character interpretation, `+0xA9` is byte one of inherited `AActor` inline aggregate `_eeda55163c` at `+0xA8..+0xE7` (`Engine_classes.h:22`), whose first nested member is an `AActor*`; it is not an exact visibility-field boundary (Selected index `/packages/Engine/structs[cpp_name=F_6996f67a56]`). Because many unrelated aggregates can contain the same numeric offset, a different intended owner would need to be named and re-audited. |
| Actor ObjID/name `+0xC` | UObject identity/name layout | **conflicting** | Current accepted UObject name index/number are `+0x24/+0x28`; `+0xC` does not match the current UObject identity schema. |
| Exact FName keys/shifts for `+0xC` | decoder program, constants absent from handoff | **unsupported/unmapped — capture-only/unmapped** | The handoff explicitly omits the initiating-message constants; they were not copied into current evidence and cannot override the accepted UObject decoder/layout. |

### Non-actor integration queue

The audit leaves five bounded scalar/inline candidates that need no new runtime
schema and are the most direct next manifest work, provided their catalog
semantic labels are explicitly adopted rather than inferred from obfuscated
names:

| Proposed exact selector | Current SDK evidence | Current selected state |
|---|---|---|
| `Engine.class.PrimitiveComponent._74f72a9ad4` -> render-submit candidate | exact `float` boundary `+0x758` (`Engine_classes.h:7739`) | selection-capable; absent from `selected-offsets.rs:27-61` |
| `Engine.class.PrimitiveComponent._d8b2b697c4` -> render/on-screen candidate | exact `float` boundary `+0x75C` (`Engine_classes.h:7740`) | selection-capable; absent |
| `TslGame.class.WeaponProcessorComponent._1b2cc5427b` -> arm-state candidate | exact inline boundary `+0x318` (`TslGame_classes.h:19305-19310`) | boundary already retained as the first component of `CURRENT_WEAPON_INDEX`; independent semantic alias remains explicit |
| `TslGame.class.WeaponProcessorComponent._d3f6b5a4e7` -> current-weapon candidate | exact `ATslWeapon*` boundary `+0x338` (`TslGame_classes.h:19312-19314`) | selection-capable; absent |
| `TslGame.class.TslAnimInstance.bIsDBNO_CP` -> animation DBNO candidate | exact named `bool` boundary `+0x931` (`TslGame_classes.h:13402-13404`) | selection-capable and strongly named; owner must remain `TslAnimInstance`, reached through selected Mesh/AnimScriptInstance offsets |

The atomic `World -> GameInstance -> LocalPlayers[0] -> PlayerController`
implementation is now complete. All three fields remain unreflected, but the
live probe selects exactly one complete chain from SDK gaps, production uses
the same declaration-first/gap-fallback boundary, and replay covers the
missing-declaration case. The retained selected records remain `unsupported`
because they were captured before this change. The next live runtime work is
the already-selected `ACKNOWLEDGED_PAWN` and `PLAYER_CAMERA_MANAGER` recipe
edges after a supported production attachment is available.

`ComponentToWorld` and `BoneArray` are lower-level runtime IDs that the full
generator can emit, but neither is a selectable target in the current five-target
contract. They therefore need both current live semantic proof and an explicit
decision about selected-publication exposure. Component-space buffers, health
fields without owners, pointer recipes attached only to scalar aliases, and
derived `base + delta` claims remain schema/unmapped work rather than manifest
entries. Conflicting claims should not be integrated without new primary evidence
that overturns the current accepted layout.

### Discovery bounds

These are bounded read-only capture settings, not discovered offsets or
publication values. None has a target-schema field, and no current accepted
capture records them as authoritative limits.

| Bound | Classification |
|---|---|
| PlayerState `0x280..0x600` | **capture-only** |
| Controller back-reference `0x800..0x1200` | **capture-only** |
| Vehicle pawn `0x200..0x340` | **capture-only** |
| World-level arrays `0x0..0x400` | **capture-only** |
| Bones `0x400..0x2400` | **capture-only** |
| Health object `0x800..0x2200` | **capture-only** |
| Health diff `0x900..0x1400` | **capture-only** |

## Standalone capture descriptors

Every item in this section is **capture-only**. None should be emitted as an
overlay/runtime offset. The current generated SDK independently agrees with
the coarse geometry, but not with the omitted full per-field catalog
descriptors.

| Catalog descriptor | Classification | Current structural evidence |
|---|---|---|
| Trajectory data size `0x180` | **capture-only** | `UWeaponTrajectoryData` size at `TslGame_classes.h:19332-19337`. |
| Recoil config `+0x38`, size `0xD0` | **capture-only** | Exact class member and struct size at `TslGame_classes.h:19335` and `TslGame_struct.h:22613-22644`. |
| ROF map `+0x80`, size `0x50` | **capture-only** | Exact `ROFRecoilMap` geometry at `TslGame_struct.h:22643`. |
| Attachment asset size `0x138` | **capture-only** | Exact `UWeaponAttachmentDataAsset` size at `TslGame_classes.h:19248-19251`. |
| Attachment data `+0x38`, size `0x80` | **capture-only** | Exact class member at `TslGame_classes.h:19251`; `FWeaponAttachmentData` is `0x80` (`TslGame_struct.h:9471-9494`). |
| Scope records TArray `+0x70` | **capture-only** | Exact array member at `TslGame_struct.h:9493`. |
| Scope record size `0x268` | **capture-only** | Exact element size at `TslGame_struct.h:23190-23198`. |
| Scope-record maximum `64` | **capture-only** | A bounded research limit only; not a generated layout field. |
| Omitted per-field trajectory/recoil/attachment/scope descriptors | **capture-only** | They remain solely in the initiating user message and cannot be reconstructed or published from this handoff. |

## Conclusion

The current artifacts already establish most bootstrap geometry, core
UObject/reflection layout, and a useful set of reflected gameplay scalars.
They do not establish the catalog's different GNames storage, several
reflection claims, private semantic fields, or any new pointer recipe merely
because an external consumer/catalog lists it.

For the non-actor catalog, `ACKNOWLEDGED_PAWN = 0x4C8` is an exact selected
scalar and also supplies the identical exact property authority for canonical
`LOCAL_PAWN`; only its live Xe edge remains missing. Encrypted object-wrapper
normalization also restores exact `CURRENT_LEVEL`, `CONTROLLER_PAWN`, and
`ROOT_COMPONENT` aliases without claiming pointer recipes. Five further current SDK fields
are exact and manifest-selection-capable but not yet selected: the two
`UPrimitiveComponent` timestamp candidates, the two
`UWeaponProcessorComponent` candidates, and owner-qualified
`UTslAnimInstance::bIsDBNO_CP`. The first four retain obfuscated names, so their
catalog semantics must be an explicit selection decision rather than an
automatic inference. The World ownership chain is now live-proved and
production/replay-integrated without importing its three catalog offsets.
`ComponentToWorld` and
`BoneArray` additionally need a selected-publication contract decision after
live proof. Capture-only/unmapped and conflicting rows are not manifest work.

The ActorList is live-proved and production-published for the current build:
`ULevel +0x160` uses an Xe native-container edge, the array header is direct,
and both its data pointer and actor elements are Raw. Production selection does
not depend on that numeric oracle; it derives unreflected SDK-gap candidates,
applies the primary-level semantic invariants described above, and retains one
of 115 candidates.

The first runtime-enrichment milestone is complete through the supported,
elevated process `MemoryTransport`. Capture
`capture-27932-1785068296885852100` publishes both actor and ownership branches
as `RUNTIME_ENRICHMENT = Some(...)` with current machine-readable provenance.
The failed non-elevated/process and historical-driver attempts remain useful
transport diagnostics, while CE/Ghidra remain research instruments rather
than production transports or authorities.
