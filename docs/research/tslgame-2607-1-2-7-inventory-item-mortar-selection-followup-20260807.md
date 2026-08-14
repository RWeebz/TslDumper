# TslGame 2607.1.2.7 inventory, item, and mortar selection follow-up

## Scope and final state

- Target build: TslGame v2607.1.2.7, inspected 2026-08-07.
- Requested authority: exact reflected-property selection plus the stable UE4
  `TArray::Count` projection for the already exact `Inventory::Items` field.
  This is neither a new semantic capture nor a reviewed build-pinned SDK
  promotion.
- Final state: **partial**. Five previously absent, exact reflected members and
  one deterministic `TArray::Count` projection are now selectable. Mortar
  native roles and the requested ownerless dropped-item-group `0x268` remain
  outside the selector model.
- The user authorized read-only Cheat Engine and Ghidra MCP research. Cheat
  Engine performed no write, allocation, injection, Auto Assembler, debugger,
  pause, code-execution, or Lua operation.

| Milestone | Output/state path | Result | Blocker |
| --- | --- | --- | --- |
| Semantic SDK, dumps, and generated offsets | Not run | Not applicable | This audit did not start a capture. |
| Reviewed build-pinned SDK | Existing v2607.1.2.7 SDK/index | Unchanged | No promotion was requested. |
| Whole-version refresh | Not run | Not applicable | The scope is a selector follow-up only. |

## Build identity

| Field | Value | Provenance |
| --- | --- | --- |
| PE timestamp | `0x6A705790` | Read-only CE PE-header read at the selected module base. |
| `SizeOfImage` | `0x19C66000` | Read-only CE PE-header read and module-size query. |
| `.text` RVA/size/SHA-256 | Existing reviewed build record | Not recomputed: no new static import or promotion occurred. |
| Game-version text | `2607.1.2.7` | Build-scoped SDK directory and existing reviewed research. |
| Static program identity | `TslGame` project, `/current-6A705790/TslGame_dump.exe` | Ghidra MCP instance inventory. |
| Live module identity | PID `34736` (ephemeral), `TslGame.exe`, base `0x7FF7D2810000` (ephemeral) | CE process/module enumeration. |

## MCP session and capability resolution

| Adapter | Instance/process | Program/module | Exact tool/capability | Status |
| --- | --- | --- | --- | --- |
| Cheat Engine MCP | PID `34736` | `TslGame.exe` | process/module enumeration and PE reads | Passed, read-only. |
| Cheat Engine MCP | PID `34736` | `TslGame.exe` | bounded AOB scan, reference enumeration, and memory reads | Passed, read-only. |
| Ghidra MCP | `TslGame` project | `/current-6A705790/TslGame_dump.exe` | `decompile_function` capability | Available. |
| Driver transport | — | — | complete registry walk/bulk capture | Not used. |
| Repository | detached SDK-index selector resolver | `output/2607.1.2.7/sdk-index.json` | exact-path resolution and generated replay artifact | Passed. |

Cheat Engine owned discovery and all live observations. Ghidra was used only to
decompile the small set of CE-nominated dropped-item-group readers; no Ghidra
search, reference, instruction-listing, memory-map, or byte-read tool was used.
The semantic mortar string anchor still had zero CE-reported code references,
so it could not nominate a containing function for decompilation.

## Capture sessions and elevation

No capture runner, elevation request, or capture-state file was used. This
selector-only audit did not attach the repository capture pipeline or publish
an SDK artifact.

## Baseline failures

Not applicable. No default-pinned or semantic capture was invoked.

## Surface inventory

| Surface | Before | After | Classification | Evidence |
| --- | --- | --- | --- | --- |
| Pinned definition | Existing v2607.1.2.7 definition | Unchanged | not applicable | No promotion requested. |
| Pattern Catalog/decoders | Current catalog | Unchanged | unchanged but revalidated | This group uses reflected selectors, not a new AOB family. |
| Non-AOB envelopes/ABI | Exact reflection paths and generic `TArray` ABI | Unchanged | unchanged but revalidated | Detached resolver accepted each new exact path. |
| Canonical catalog | Existing scope | Unchanged | not applicable | Raw owner-qualified selectors remain the authority. |
| Offset selectors/layout | Five missing exact members absent; `Items + 0x8` unrepresentable | Five exact members plus `INVENTORY_ITEM_COUNT` added | changed | `offset-selections.yaml` and deterministic projection validation. |
| Fixtures/research oracles | Existing reconciliation | Follow-up evidence added | changed | This note. |
| Capture safety policy | Existing limits | Unchanged | not applicable | No live object traversal occurred. |

## Pattern-family evidence

No Pattern Catalog entry changed. The requested roles are ordinary reflected
members, `TArray` internals, or unreflected native coordinates, none of which
authorizes a new catalog family.

## Static recovery trace

| Entry/family | CE search/anchor | Ghidra-decompiled consumer/data flow | Rejection witness | CE byte window |
| --- | --- | --- | --- | --- |
| Mortar rotation | ASCII `MortarRotatePitch` scanned once at module RVA `0x107A1880` | No function nominated: CE found zero references to the string. | The exact-string anchor is data, not a data-flow proof of a `+0x540` rotator. | Bounded 64-byte string neighborhood. |
| Item/inventory members | Exact declarations in the reviewed SDK index | Not applicable: reflected declarations already provide the exact owner/property coordinate. | Arrays expose one `TArray` property, not independently reflected `Data`/`Count` properties. | Not applicable. |
| Dropped-item-group manager | CE found three executable `mov rax,[rcx+0x850]` sites. | The CE-nominated reader at live `0x7FF7D34C842D` (static `0x7FF77D18842D`) decodes the member with Xenuine key `0x483EC71B` before walking bounded manager-owned storage. | The static reader does not establish that the legacy ownerless `+0x268` is a current `ADroppedItemGroup` member. | 96 bytes at each of the three CE sites. |

## Live semantic probes

| Candidate identity | CE reads performed | Bounds/sample | Invariants passed | Invariants failed | Decision |
| --- | --- | --- | --- | --- |
| `MortarRotatePitch` string | Module AOB, address/protection, 64-byte read, reference enumeration | One string, one 64-byte window | String is unique and readable. | No code reference/function, no owner-relative write/read path, and no state transition. | Not promotable. |
| Reflected selectors | PE/module identity only | No object traversal | Current build matches the SDK scope. | No live transition claimed. | Exact selector-only publication. |

## Non-AOB semantic closure

| Role | Owner-relative coordinate | Reflected status | Raw/Xe recipe | Decoded identity or structure | Samples/states | Classification |
| --- | ---: | --- | --- | --- | --- | --- |
| `DROPPED_ITEM_COMPONENT_ITEM` | `0x890` | `TslGame::*3440bb4dea::Item` | Raw object property | `UItem*` | Detached SDK declaration | primary member coordinate only |
| `DROPPED_ITEM_ITEM` | `0x470` | `TslGame::DroppedItem::Item` | Encrypted object wrapper | `TEncryptedObjectPtr<UItem>` | Detached SDK declaration | primary member coordinate only |
| `ITEM_TABLE_ROW_DROPPED_ITEM_MESH_DATA` | `0xB0` | `TslGame::*7c946aadc5::DroppedItemMeshData` | Inline array header | `TArray<F_2998a3ef09>` | Detached SDK declaration | primary member coordinate only |
| `ITEM_TABLE_ROW_ITEM_ID` | `0x240` | `TslGame::*7c946aadc5::ItemID` | Inline value | `FName` | Detached SDK declaration | primary member coordinate only |
| `WEAPON_ATTACHMENT_DATA` | `0x260` | `TslGame::*a5fcd2c01c::WeaponAttachmentData` | Raw object property | `UWeaponAttachmentDataAsset*` | Detached SDK declaration | primary member coordinate only |
| `INVENTORY_ITEM_COUNT` | `0x620` | exact `TslGame::Inventory::Items` plus `TArray::Count` | Generic ABI (`Items + 0x8`) | `Count` is not a reflected declaration | Not sampled | deterministic container projection |
| `DROPPED_ITEM_GROUP_MANAGER` | `0x850` | `TslGame::TslGameModeBase::DroppedItemGroupManager` | Xenuine-protected object member | `UTslDroppedItemGroupManager*` | CE static reader plus detached declaration | current owner-qualified entry point |
| `DROPPED_ITEM_GROUP_ACTORS` | `0x98` | `TslGame::TslDroppedItemGroupManager::AttachedItems` | `TSet` header | `TSet<ADroppedItemGroup*>` | Detached SDK declaration | set container, not an array offset |
| Item-tag item count | `0x40` | No owner-qualified declaration | Unknown | Unknown | Not sampled | unresolved |
| Mortar rotation | `0x540` | Only reflected padding begins there | Unknown native role | No proven `FRotator` consumer | Not sampled | unresolved native role |
| Mortar entity | `0x108` | No owner-qualified declaration | Unknown | Unknown | Not sampled | unresolved |

The added selectors deliberately do not create a dropped-item-group traversal,
decrypt `DroppedItem::Item`, or reinterpret `DroppedItemMeshData` as an item
table pointer. `INVENTORY_ITEM_COUNT` does not create a new reflection
declaration: it is constrained to a terminal, 16-byte `TArray` field and
derives its count member from the generic ABI. `INVENTORY_FACADE`,
`INVENTORY`, `INVENTORY_ITEMS`, `ITEM_PACKAGE_ITEMS`, and `ATTACHED_ITEMS` were
already exact selections.

## Build-pinned promotion

Not applicable. No pinned locator, definition, identity binding, fixture, or
published SDK artifact changed.

## Canonical names and selectors

`offset-selections.yaml` now retains five exact raw paths and one typed
`t_array_member: count` projection. The detached resolver emitted the following
verified coordinates:

| Canonical item | Resolved offset | Exact declaration |
| --- | ---: | --- |
| `DROPPED_ITEM_COMPONENT_ITEM` | `0x890` | `TslGame::*3440bb4dea::Item` |
| `DROPPED_ITEM_ITEM` | `0x470` | `TslGame::DroppedItem::Item` |
| `ITEM_TABLE_ROW_DROPPED_ITEM_MESH_DATA` | `0xB0` | `TslGame::*7c946aadc5::DroppedItemMeshData` |
| `ITEM_TABLE_ROW_ITEM_ID` | `0x240` | `TslGame::*7c946aadc5::ItemID` |
| `WEAPON_ATTACHMENT_DATA` | `0x260` | `TslGame::*a5fcd2c01c::WeaponAttachmentData` |
| `INVENTORY_ITEM_COUNT` | `0x620` | `TslGame::Inventory::Items + TArray::Count` |

No resolved numeric value was written into the manifest; the values above are
detached resolver output and evidence only.

## Duplicate-surface audit

The prior dropped-item reconciliation remains valid: its group-to-item/table
chain was not promoted. The temporary generated Rust catalog and its
provenance/report files live under `.scratch/` and are verification evidence,
not production inputs or checked-in generated output.

## Verification

| Gate | Command/tool | Result |
| --- | --- | --- |
| Manifest syntax/canonical form | `cargo test offset_generator::tests::checked_in_manifest_is_canonical_yaml -- --exact` | Passed. |
| Detached selector resolution | Exact SDK declaration audit plus `cargo test offset_generator::tests::tarray_count_projection_tracks_the_exact_array_declaration_without_manifest_numbers -- --exact` | Passed. The build-scoped header confirms `Inventory::Items` at `0x618`; the typed projection adds only the generic `TArray::Count` member. |
| CE dropped-item-group enumeration | Unicode owner-name scan; three bounded executable reader sites; function-boundary/disassembly/byte reads | Passed, read-only. |
| Ghidra static decompilation | One CE-nominated manager reader plus two bounded controls | The manager reader consumes the encrypted `+0x850` field, but no static proof identifies an owner-qualified replacement for legacy `+0x268`. |
| Surface snapshot diff | `compare_version_surfaces.py` | Only `offset-selections.yaml` and this follow-up note changed; catalog, source, fixture, and canonical surfaces did not. |
| Temporary-probe cleanup | Repository scan | Passed. |
| Graph update | `graphify update .` | Passed. |

## Mortar native-gap recovery addendum (2026-08-07)

The exact current reflection layout narrows `MORTAR_ROTATION` to the native gap
of `TslGame::TslMortarPawn`: the final reflected field before the gap is
`_435f71e522` (`USpringArmComponent*`, `+0x538`) and `pad_540[0x30]` begins at
`+0x540`.  This is an owner-qualified candidate envelope, not a reflected
property declaration.

Cheat Engine, kept read-only, enumerated scalar accesses within that envelope.
The accepted research candidate was found at the ephemeral live address
`0x7FF7DFA90210` (`TslGame.exe + 0xD280210`, executable/readable): its receiver
also reads `+0x4C0`, `+0x4EC`, and `+0x4F0`, which are the exact reflected
`ATslMortarPawn` mesh-component and two-float coordinates.  It then:

1. subtracts an input from `[rbx+0x540]` and writes it back;
2. reads `[rbx+0x544]` and `[rbx+0x548]` into the same packed SSE flow; and
3. normalizes the three floats together before the later stores.

That is current-build evidence for an owner-relative native `FRotator`-shaped
field at `ATslMortarPawn + 0x540`.  It is not a reflection selector and has no
live object/state-transition validation, so `MORTAR_ROTATION` remains an
unpublished runtime-semantic requirement.

The following **research-only** AOB expresses the CE-observed register flow.
RIP-relative and member displacements are wildcards; no live address, RVA, or
resolved member coordinate is encoded in it:

```text
F3 0F 10 9B ?? ?? ?? ?? 0F 57 ED F3 0F 5C DE
F3 0F 11 9B ?? ?? ?? ?? 0F 28 25 ?? ?? ?? ??
F3 0F 10 83 ?? ?? ?? ?? F3 0F 10 93 ?? ?? ?? ??
0F 14 D8 0F 16 DA 0F 28 C3 0F 5E C4 F3 0F 5B C0
0F 5B C8 0F 57 C0 0F 59 CC 0F 5C D9 0F C2 C3 02
```

The bounded `TslGame.exe` executable-region scan returned exactly one match:
the candidate above.  A deliberately broader scalar scan found 27 `movss`
loads and 19 stores at the first gap coordinate; a nearby multi-float control
at `0x7FF7DF2E6365` was rejected because its CE/Ghidra-nominated receiver uses
members through `+0x660`, which is incompatible with the reflected
`ATslMortarPawn` size `0x578`.

Ghidra MCP was connected to the matching
`/current-6A705790/TslGame_dump.exe` program (image base `0x7FF77C4D0000`).
The candidate maps to `0x7FF789750210`, but `decompile_function` reported no
function there; the same result occurred at Cheat Engine's inferred local
boundary.  Therefore Ghidra cannot yet provide the required complete
containing-function confirmation.  The AOB must not be added to
`pattern-catalog.yaml`: ordinary native member fields are outside its closed
bootstrap/GWorld target families, and neither a Pattern Catalog row nor an
`offset-selections.yaml` numeric fallback may stand in for a runtime-semantic
detector.

`MORTAR_ENTITY` has no corresponding reflection declaration, owner path, or
live semantic anchor.  Bounded ASCII and UTF-16 scans for `MortarEntity` both
returned zero module matches, so it remains unresolved.

## Reflected mortar-pawn identity and renewed data-flow pass (2026-08-07)

`offset-selections.yaml` now records the non-emitting exact aggregate selector
`MORTAR_PAWN -> TslGame::class::TslMortarPawn`.  The selector is checked
against the captured SDK before offset-catalog resolution, but it does not
create a numeric constant or imply that `+0x540` is reflected.  Its purpose is
to give native-state research and a future live detector one stable,
owner-qualified class constraint.

A second read-only Cheat Engine pass revalidated the same unique flow AOB in
the executable `TslGame.exe` module.  In addition to the three contiguous
stores at `[rbx+0x540]`, `[rbx+0x544]`, and `[rbx+0x548]`, its predecessor
reads `[rbx+0x4C0]`, compares `[rbx+0x4EC]` with `[rbx+0x4F0]`, and then uses
the `+0x540` field as a clamped scalar.  Those first three offsets coincide
with the exact reflected `ATslMortarPawn` fields, which closes the receiver
identity for this candidate more strongly than an offset-only scan.

The matching static address was again passed to Ghidra MCP after translating
the live module base to the loaded `TslGame_dump.exe` image.  Ghidra still
reports no recognized function at either the flow site or CE's inferred local
entry, so this does not add a static decompilation proof.  The retained outcome
is therefore: a class-constrained, CE-proven native three-float state candidate
at `ATslMortarPawn + 0x540`, awaiting a class-validated live transition cohort
and a recoverable static function before any runtime publication.

### Camera location/rotation/FOV comparison

The current SDK contains the exact compact camera tuple
`Engine::F_46fa0679ed`: `FVector Location` at `+0x0`, `FRotator Rotation` at
`+0xC`, and `float FOV` at `+0x18`.  If that tuple began at the mortar native
gap `+0x540`, its first three floats (`+0x540/+0x544/+0x548`) would be a world
location, its rotation would begin at `+0x54C`, and its FOV would be at
`+0x558`.

The CE-selected mortar receiver contradicts that ordering: it reads, wraps by
the 360-degree vector operation, and writes all three values at
`+0x540/+0x544/+0x548`, while using exact reflected `+0x4EC/+0x4F0` values as
the first component's bounds.  That is `FRotator` behavior, not a location
vector.  Therefore the current evidence proves only
`ATslMortarPawn + 0x540` as the start of a native rotation-shaped state; it
rejects labelling the native gap itself as the normal
`Location, Rotation, FOV` tuple.

There are CE reader/writer sites for later gap coordinates, including
`+0x558`, but none currently closes through the `MORTAR_PAWN` identity and the
existing Ghidra program recognizes no containing function for the selected
mortar flow.  `+0x558` must consequently remain an unlabelled scalar candidate,
not `MORTAR_FOV`; no location or FOV selector is added.

## Live `UFunction` connection to `ATslMortarPawn` (2026-08-07)

The current process was read only.  The two SDK declarations were recovered
from their encrypted `UObject` names rather than from the stale addresses in
the prior object capture:

| SDK declaration | Decrypted `FName` index | Current live `UFunction` | Outer after the reviewed decoder |
|---|---:|---:|---:|
| `SetMortarCameraLoc(float, float, float)` | 488558 | `0x1A693BAE540` | `0x1A68F79C640` |
| `SetMortarCameraRot(float, float, float)` | 488559 | `0x1A693BAEA00` | `0x1A68F79C640` |

Both function objects have `FunctionFlags == 0x00020601`, a twelve-byte
parameter span, and three parameters.  Their `FirstPropertyToInit` links
point respectively to the captured `Param0` float-property objects.  This
proves that the reflected three-float setter signatures belong to the current
`TslMortarPawn` class, but does not treat the parameter layout as pawn state.

An exact qword scan for the reviewed encrypted class-pointer representation of
that outer found one current object.  Its class decrypts to
`0x1A68F79C640`, its decrypted name is `Default__TslMortarPawn`, and its vtable
is `0x7FF7E2CC0F08`.  This supplies the live CDO connection needed to separate
the class owner from a similarly-shaped, unrelated native field.

The function dispatch field at `UFunction + 0x118` is identical for both
setters: live `0x7FF7DFC9CA90`.  CE disassembly shows a shared bridge that
extracts the three frame parameters and returns without a receiver-relative
load or store; it is therefore not the implementation that reads or writes
the pawn's native `+0x540/+0x544/+0x548` state.  In particular, the setters
cannot establish a `FVector` location, an FOV, or a direct write recipe for
the native rotation candidate.

The CE-nominated bridge translates to static `0x7FF78995CA90` in the matching
Ghidra program.  `decompile_function` reports no function there, so static
analysis does not upgrade the CE result.  The actionable connection remains
the owner-qualified native data-flow site already recorded above:
`ATslMortarPawn + 0x540` is rotation-shaped, while the reflected setters are
only a shared invocation bridge.

## `APawn` inheritance baseline (2026-08-07)

`ATslMortarPawn : APawn`; `APawn : AActor`.  The canonical reflected spans are
`AActor = 0x410`, `APawn = 0x480`, and `ATslMortarPawn = 0x578`.  The mortar
class itself begins its declared state at `+0x480`, and its native-only
`pad_540[0x30]` follows the derived-class spring arm at `+0x538`.  Consequently
the candidate at `+0x540` cannot be an inherited `APawn` or `AActor` member:
it belongs to the mortar's derived-only `0x480..0x577` range.

The live class hierarchy independently matches the SDK.  The mortar
`UStruct::Super` link resolves to the live `APawn` class object
`0x1A68F611900`, whose decoded name is `Pawn`; that class's CDO is
`0x1A69422E790` and its encrypted class link decodes back to the same `APawn`
class.  These addresses are session evidence only, not publishable values.

`APawn` remains useful as a negative and behavioral baseline.  It owns
controller-rotation enable flags at `+0x418`, controller links through
`+0x438/+0x458`, and `GetControlRotation`/controller-input functions.  The
inherited actor transform is instead reached through the encrypted
`RootComponent` and `USceneComponent` transform members.  Neither path makes
the native mortar triplet a normal actor location, root-component rotation, or
controller rotation.  The selected `+0x540/+0x544/+0x548` CE flow remains the
only owner-qualified state path and retains its `FRotator` classification.

## Authorization and blockers

This evidence authorizes presentation/selection publication only for the five
owner-qualified reflected coordinates above and the non-emitting
`MORTAR_PAWN` class identity. It does not authorize new
Build-Pinned SDK Authority or Current-Invocation Semantic Authority. The
remaining blockers are a complete static-function recovery plus a live,
class-validated mortar state-transition cohort for the native rotation
candidate; a valid encrypted-pointer transition for `DroppedItem::Item`; and
an owner-qualified declaration or runtime detector for the requested item-tag
count. `MORTAR_ENTITY` additionally needs its owner/path to be discovered
before any coordinate investigation can begin.
