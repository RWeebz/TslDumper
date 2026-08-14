# Dumper domain context and offset-authority policy

This document is the normative domain and production-authority guide for the
Dumper workspace. ADRs record why the architecture changed; this document states
the rules contributors must apply now. If historical documentation conflicts
with this guide, follow ADR 0009 as scoped by ADRs 0014, 0021, 0022, 0023, 0026,
0027, 0028, and 0031 and this guide.

## Production authority models

Production has two explicit, non-fallback authority models:

1. **Reviewed Build-Pinned SDK Authority** is used only by implicit execution
   and `run` without `--semantic-discovery`. It applies to one source-defined
   current build only after PE timestamp, `SizeOfImage`, and the reviewed
   `.text` name/RVA/size/SHA-256 all match. The runtime image base and full
   reconstructed-image hash are not identity gates because mutable/decrypted
   mapped state varies by invocation.
   It may supply the reviewed XeDecrypt, GNames, GObjects, UObject, and V3
   reflection recipes needed to emit C++ SDK headers, NamesDump, ObjectsDump,
   and a schema-19 SDK index with a distinct pinned authority binding. It
   performs no Runtime Semantic Discovery and stops after transactional SDK
   publication. A later explicit detached Offset Generator session may consume
   the pinned index only for exact reflected-property workflows.
2. **Current-Invocation Semantic Authority** is used by
   `run --semantic-discovery` and the existing research pipeline. It retains the
   closed authority model from ADR 0009 and the Pattern Catalog rules from ADR
   0010. Build-pinned facts never enter, rank, or rescue this route.

There is no automatic fallback between these models. A pinned identity,
locator, sanity, capture, or render failure leaves the prior artifact set
unchanged. A future build requires an intentional definition update or a
separate semantic-discovery investigation.

Every successful SDK-producing operation in either authority model publishes
one managed artifact set containing the unchanged raw SDK, a Canonical Name
Overlay companion SDK, its machine-readable mapping sidecar, and the SDK index.
Canonical
processing is mandatory presentation after capture: it cannot generate, rank,
select, validate, or repair an address, decoder, pointer recipe, reflection
layout, declaration identity, relationship, or provenance. A missing,
malformed, contradictory, or build-incompatible required Canonical Name Catalog
fails publication and preserves the preceding complete artifact set.

### Current-invocation semantic invariant

> In the semantic-discovery route, a production value may be emitted only from
> evidence obtained from the target by one capture invocation. Persisted
> numbers, an undecoded byte-pattern match by itself, manually verified values,
> and historical similarity are never semantic authority. The narrow
> pattern-assisted bootstrap exception in ADR 0010 still requires decoded
> candidates plus exactly-one live semantic validation.

The only authorities in the semantic-discovery route are:

1. **Bootstrap Semantic Discovery** from current-invocation evidence independent
   of GObjects reflection.
2. **GObjects Reflection** using exact declarations captured in that invocation.
3. **Runtime Semantic Discovery** using current-invocation live object state
   after the required registries have been captured.

A deterministic composition of values from those authorities, such as adding
exact inline-struct Property Offsets, is a derivation from an allowed authority;
it is not a fourth authority.

In the semantic-discovery route, the following may be recorded as validation or
diagnostic metadata but may not generate, rank, select, disambiguate, or fill a
candidate:

- a persisted RVA, address, layout, key, transform, or resolved offset;
- an AOB/signature match location, match order, or persisted match index by itself;
- a numeric current-build layout embedded in source or configuration;
- a manual, accepted, reviewed, or build-verified number;
- a historical profile, old SDK index, previous generated output, reference
  project value, or another build's discovery result;
- proximity or equality to a known value;
- a canonical pointer or matching build identity by itself;
- a value obtained from Cheat Engine, Ghidra, or another research instrument.

No further static exception may be introduced through a comment, manifest,
profile, fixture copied into production, fallback branch, or `src/engine.rs`.
Build-Pinned SDK Authority exists only behind ADR 0014's complete identity gate,
fixed sanity suite, authority-gated output capabilities, and transactional
publication boundary.
Renaming a number as evidence, a default, or a bootstrap definition does not
extend that authority.

## Canonical terms

### Role and Output Casing

Mixed-case `GNames`, `GObjects`, `GWorld`, and `UWorld` name domain roles or an
engine type; uppercase `GNAMES`, `GOBJECTS`, and `UWORLD` name generated Core
Offset Catalog symbols. This casing is semantic and must be preserved.

_Avoid_: Gnames, Gobjects, Gworld, Uworld, mixed-case generated symbols.

### Unreal Application Startup

The target application's platform/Launch entry enters the `FEngineLoop`
lifecycle, including its `PreInit`, `Init`, and main-loop responsibilities.
This engine-start context is distinct from the Dumper's discovery dependency
order. GNames, GObjects, GWorld, and UWorld are not executable entry points, and
their appearance in startup code does not authorize a production discovery.

_Avoid_: starting the application from GNames, UWorld initialization entry point.

### Dumper Bootstrap

The Dumper's dependency order for obtaining semantic reflection data: validate
GNames, perform one complete GNames Walk, validate GObjects plus the core UObject
tuple, perform one complete GObjects Walk, capture Reflected Declarations into
an SDK Snapshot, and durably verify its SDK index. An interactive run then
detaches, opens the TUI, and may reattach through its opaque capability before
discovering GWorld Storage and UWorld-rooted Runtime Path Recipes. A headless
run performs the same runtime graph eagerly before detachment. This ordering
describes the tool's evidence dependencies, not Unreal application startup.

_Avoid_: Unreal startup sequence, executable initialization order.

### Build-Pinned SDK Capture

The default, one-build production operation authorized by ADR 0014. It verifies
the complete pinned module identity before resolving narrow locators or reading
registries with reviewed layouts, performs one complete GNames Walk and one
complete GObjects Walk, renders only from retained records, transactionally
publishes the SDK/dumps and its authority-discriminated SDK index, and stops. It
is not Bootstrap Semantic Discovery and must never claim semantic provenance.
Its index may later support detached canonical browsing and exact reflected
Property Offset publication under the same reviewed-build binding; it cannot
authorize semantic aliases, native values, GWorld, or runtime paths.

### Operational SDK Baseline

The preserved ADR 0007 behavior: one complete GNames Walk and one complete
GObjects Walk per capture, with retained results feeding reflection, rendering,
and detached artifacts through an explicit Memory Transport. It is an
operational contract, not authority for a profile, pattern match, layout, key,
RVA, or generated offset.

_Avoid_: last good known state, ADR 0007 rollback, profile-driven baseline.

### PE Dump

A captured representation of the target module's PE metadata and available
image sections. A PE Dump is evidence about one image, not authority for an
offset, and writing a reconstructed PE Dump is never required for capture.
Build-Pinned SDK Capture reconstructs the mapped image in memory to parse the PE
and fingerprint the reviewed `.text` section; writing the reconstructed image
remains optional. Runtime-decrypted or writable sections may vary without
changing the reviewed code identity.
Authorized pattern discovery does require its bounded live search regions to be
readable through the chosen Memory Transport. If those bytes or a selected
decrypt target cannot be read, that bootstrap capability is unsupported and
fails closed.

### Module RVA

A location measured from the target module's image base. It may locate code or
storage but never denotes a member location within an object.

_Avoid_: absolute address, member offset, offset.

### Storage RVA

A Module RVA that locates a module-resident storage cell. It identifies the
cell, not the live value, pointee, or callable code stored there.

_Avoid_: pointer RVA, object address, function RVA when naming storage.

### Live Address

An absolute virtual address valid only within one target-process invocation.
It is ephemeral traversal state and never detached authority.

_Avoid_: offset, RVA, persisted pointer.

### Member Offset

A location measured from the base of an object, structure, or native container.
It is a coordinate kind; Property Offset or Native Offset states its authority.

_Avoid_: Module RVA, Live Address, authoritative offset.

### Pointer Decoding

The proved rule that converts a value read from storage into a live pointer,
including Raw and target-specific decoded forms. It is not a location or an
offset authority.

_Avoid_: pointer offset, encrypted offset, implicit decryption.

### Pointer Transition

A typed runtime relationship combining a location, Pointer Decoding, and the
live role reached from that location. A Property Offset alone does not prove a
Pointer Transition.

_Avoid_: pointer member, offset chain, reflected pointer.

### Signature Scanning

Searching bytes for an AOB or wildcard pattern. For reflected properties and
ordinary runtime/native offsets, Signature Scanning and match locations remain
research/test tools only. A narrow exception permits current-invocation pattern
families to enumerate XeDecrypt, GNames, GObjects, UObject decoder/layout code
sites, reflection-layout access sites, and GWorld storage candidates. For layout
targets, the match identifies code to decode; the YAML never supplies the
resulting offset, transform, or layout. A match is never authority by itself:
instruction decoding must derive the candidate, and bounded live registry/object
semantics must select exactly one candidate. Match order and historical RVAs are
never tie-breakers.

Build-Pinned SDK Capture has a separate, narrower use: after the complete module
identity matches, three fixed bounded locators may extract XeDecrypt, GNames,
and GObjects storage and one fixed site may reach the reviewed V3 offset program.
Zero, out-of-range, unreadable, or multiple distinct results are fatal. This is
not candidate ranking or Semantic Discovery.

### Pattern Catalog

The schema-versioned YAML configuration loaded by the semantic-discovery route
to define the narrowly authorized Signature Scanning families and their bounded
instruction-decoding grammars. It may describe how to enumerate and decode
candidates; it may not contain an accepted address, RVA, key, engine layout,
resolved offset, build-specific tie-breaker, or fallback value. Catalog contents
are discovery policy, not discovery evidence. Live semantic validation remains
the authority for every decoded candidate.

Each target kind may have multiple pattern alternatives. Production evaluates
all applicable alternatives, decodes all matches, and canonicalizes equivalent
decoded candidates across sites and pattern families before semantic
validation. Catalog order, first-match selection, and family priority never
rank or select a candidate.

Each catalog entry uses a closed declarative interface: a unique stable ID, an
authorized target kind, an AOB, and a typed decoder kind. Decoder kinds are
implemented and tested in Rust using instruction semantics. The YAML does not
contain executable scripts, arbitrary expressions, or raw byte-displacement
extraction recipes. A new instruction shape requires a new reviewed decoder
kind and tests.

Instruction decoding returns a target-specific candidate, never an untyped
address. The closed candidate kinds are XeDecrypt, GNames, GObjects,
UObjectLayout, ReflectionLayout, and GWorld, each carrying only the decoded
target, recipe, transform, or layout facts needed by its corresponding
validator. Every kind has distinct semantic invariants and typed evidence;
values cannot be reinterpreted across kinds or accepted by a generic pointer
validator.

The Pattern Catalog is distinct from the Offset Manifest. The former describes
how bootstrap/GWorld candidates may be enumerated; the latter describes which
semantic outputs consumers want generated.

### XeDecrypt

The target's pointer-decryption family. Its routines, storage locations, key
sources, calling behavior, and usable extent must be discovered and validated
from current-invocation semantic evidence before they can participate in
bootstrap. A known prologue, RVA, key, or copied routine is only a test/debug
oracle.

### XeDecrypt RVA

The single module-relative routine-pointer storage RVA emitted for a uniquely
accepted XeDecrypt family after equivalent aliases have been canonicalized.
Consumers read a `u64` at `module_base + XENUINE_DECRYPT` to obtain the current
callable routine pointer; the constant is not the callable code-entry RVA.
Match order and the other contributing aliases remain evidence, not consumer
outputs.

_Avoid_: primary match, first XeDecrypt, last XeDecrypt.

### GNames

The target's live Name Registry used to resolve `FName` identities. `GNames`
names this semantic role and does not imply a particular Name Registry Layout.

_Avoid_: FNamePool as a synonym for GNames, name table.

### Name Registry Layout

The concrete storage grammar used by GNames, including how indices address
entries and how the registry represents its bounds. Each layout requires its
own semantic invariants.

_Avoid_: GNames implementation, name-array format.

### Chunked Name Entry Array

A Name Registry Layout whose indices select a chunk and then an `FNameEntry`
pointer within that chunk. It is the accepted layout family for the current
TslGame lineage.

_Avoid_: FNamePool, pooled names.

### FNamePool

A Name Registry Layout whose indices select entries from allocated pool blocks
rather than from a chunked array of `FNameEntry` pointers. Use this term only
when the pool grammar has been proved for the target.

_Avoid_: GNames, Chunked Name Entry Array.

### GNames Root Recipe

The detached ordered traversal from module storage to the accepted live GNames
registry, including each Raw or Xe transformation and dereference. Its roles are
ordered outer storage, zero or more intermediate storage links, inner storage,
then the ephemeral live root; an intermediate module cell or pointer is not by
itself the GNames Root Recipe. The Core Offset Catalog publishes this typed
recipe directly as `GNAMES` and also exposes two explicitly derived
compatibility projections: `GNAMES_INNER_STORAGE` (the validated
module-resident checkpoint) and `GNAMES_PTR_READ` (the GNames root's
chunks-pointer member offset). Neither is independent authority or a
replacement for the complete recipe. Absolute live roots remain ephemeral and
are never generated.

_Avoid_: GNames offset, GNames pointer.

### GNames Count Read Width

The narrowest supported read width that reconstructs each encoded element or
chunk count and closes the Name Registry Layout invariants. A wider read that
decodes the same value does not prove a wider field because its high bytes may
be adjacent padding. This width belongs to live registry metadata after the
GNames Root Recipe resolves; it does not control `inner_storage_rva` or its
resume operation.

_Avoid_: count slot size, GNames inner-storage padding.

### Name Registry Probe

A bounded partial read used to test a GNames candidate or Name Registry Layout.
It does not count as the complete GNames Walk.

_Avoid_: partial GNames Walk, sample walk.

### GNames Walk

The single complete, accounted traversal of every reported GNames entry using
the accepted Name Registry Layout. Name Registry Probes are not a GNames Walk.

_Avoid_: name probe, partial name walk.

### GObjects

The target's live Object Registry used to enumerate and identify UObjects.
`GObjects` names this semantic role and does not imply a concrete Object
Registry Layout or Unreal container type.

_Avoid_: GUObjectArray as a synonym for GObjects, object array.

### Object Registry Layout

The concrete storage grammar used by GObjects, including its slot organization,
bounds, and per-item representation. Each layout requires its own semantic
invariants.

_Avoid_: GObjects implementation, object-array format.

### GUObjectArray

An Unreal global object-array instance that may fulfill the GObjects role for a
target. Use this term only when that exact engine concept has been proved.

_Avoid_: GObjects, GObjects Registry Recipe.

### FUObjectArray

A concrete Unreal Object Registry Layout associated with GUObjectArray. It is
not the layout-neutral GObjects role or its complete detached recipe.

_Avoid_: GObjects, GObjects Registry Recipe.

### FUObjectItem

A concrete Unreal per-slot structure within an Object Registry Layout. Its name
does not establish the target's item stride, member locations, or pointer rules.

_Avoid_: GObjects Item Layout, GObjects Registry Recipe.

### GObjects Registry Recipe

The detached facts required to locate and walk GObjects, including storage,
root-pointer decoding, count relation, and a complete GObjects Item Layout. The
decoding applied to the registry root and the decoding applied to an item's
UObject pointer are separate roles and must be recorded separately even when
they happen to use the same transform. A GObjects storage RVA alone is not a
complete registry recipe. The Core Offset Catalog publishes this typed recipe
directly as `GOBJECTS`.

_Avoid_: GObjects offset, object-array pointer, GObjects encoding.

### GObjects Item Layout

The item stride, UObject-pointer member location and decoding, plus any
explicitly consumed slot-identity member such as a serial number. It is nested
inside the GObjects Registry Recipe. A slot-identity member may support
before/after stability checks during a walk, but it is not a generated SDK
offset unless a consumer contract independently requires it.

_Avoid_: FUObjectItem constants, item encoding, serial offset as a top-level
output.

### Object Registry Probe

A bounded partial read used to test a GObjects candidate, Object Registry
Layout, or core UObject relationship. It does not count as the complete
GObjects Walk.

_Avoid_: partial GObjects Walk, sample object walk.

### GObjects Walk

The single complete, accounted traversal of every reported GObjects slot. It
produces a retained Object Snapshot used by later discovery. Object Registry
Probes are not a GObjects Walk, and later modules must not rescan the registry.

### Capture Safety Policy

Source-owned operational limits on untrusted live-memory work, such as maximum
registry cardinality, maximum name payload, checked allocation, batch size, and
link-walk limits. These values bound resource use and corruption exposure; they
are not engine layout, discovery evidence, build identity, or generated
offsets. Raising a policy limit requires resource and failure-path tests, not a
layout-schema change.

_Avoid_: MaximumObjects layout, MaximumNameLength layout, SDK ABI limit.

### GWorld

The runtime role connecting GWorld Storage to the current UWorld object.
Acceptance requires one storage candidate to resolve to one exact retained
UWorld identity.

_Avoid_: UWorld offset, World pointer.

### UWorld

The reflected `/Script/Engine.World` class and its live UObject instances. Use
UWorld class for declarations and UWorld object for a particular live identity.

_Avoid_: GWorld, UWORLD, UWorld offset.

### GWorld Storage

The module-resident storage whose accepted pointer transition resolves to the
current UWorld object. Its live contents are ephemeral runtime state.

_Avoid_: UWorld member, UWorld object, GWorld pointer.

### GWorld Storage RVA

The module-relative location of accepted GWorld Storage. The Core Offset
Catalog publishes this value as `UWORLD`.

_Avoid_: UWorld offset, UWorld address, GWorld address.

### UWorld Property Offset

An exact reflected Property Offset for a member declared by the UWorld class.
It is relative to a UWorld object and is never the `UWORLD` module RVA; an
unreflected location inside UWorld is a Native Offset instead.

_Avoid_: UWORLD, GWorld offset, UWorld offset.

### First-Milestone Runtime Path

The minimal generated live traversal contract from GWorld to the current World
and its actor collection, and from that World through GameInstance, LocalPlayers,
and PlayerController. Component transforms, velocity, skeletal storage, and
trajectory configuration are outside this milestone.

_Avoid_: core offsets, essential offsets, runtime offsets “etc.”

### Actor Container

The live native container reached from a Level and holding one or more Actor
Array headers. It is not assumed to be a UObject or a GObjects member.

_Avoid_: Actors Array, Level Actors.

### Actor Array

A bounded array layout inside an Actor Container whose non-null elements resolve
to exact retained Actor identities. It is distinct from the Level member that
points to the Actor Container.

Runtime enrichment accepts this path only when the array data is non-null and
readable, `0 < count <= capacity` within the configured safety bound, and at
least one non-null element resolves through the retained Object Snapshot to an
`AActor`-derived UObject. Array-shaped memory or an empty array is not sufficient
authority.

_Avoid_: Actor Container, Level Actors.

### LocalPlayers Array

The bounded array on a live GameInstance whose elements resolve to exact
LocalPlayer identities and continue to PlayerController. Its field offset is
not a singular LocalPlayer pointer; the detached path retains its array geometry
and pointer recipes. Runtime enrichment requires `count >= 1`, reads only
element `[0]`, applies its discovered pointer-decoding recipe, and validates the
result as `ULocalPlayer`. It then applies the discovered PlayerController member
recipe and validates a non-null `APlayerController`. Later array elements do not
participate in selection or ambiguity.

Its canonical Property Offset Alias is `LOCAL_PLAYERS`. `LOCAL_PLAYER` may exist
only as an explicitly requested deprecated compatibility alias; it names the
same array field and never represents element `[0]` or a singular pointer.

_Avoid_: LocalPlayer offset, LocalPlayer field.

### Actor GC List

The optional Actor GC List target discovers an inline native `TArray` in the
bounded `ULevel` tail beginning at aligned reflected `PropertiesSize`, or one
qword earlier only when that adjoining slot is independently proved outside
every reflected property. The one-qword overlap permits a 16-byte native header
to straddle the reflected/native boundary without opening earlier reflected
storage to the detector. It is distinct from the primary Actor Array reached
through the native Actor Container. A numeric `ActorsForGC` offset is never
supplied to or ranked by the detector.

Acceptance requires exactly one readable bounded array whose non-null elements
are exact retained Actor identities directly owned by the current Level. The
same field, recipes, geometry, and Actor identity set must survive two separated
observations. Its relationship to the independently accepted primary Actor List
is recorded as evidence but never used for selection or ranking. Two valid tail
arrays are ambiguous even when one is nearer `PropertiesSize`, has a familiar
offset, or more closely resembles the primary cohort.

The selected publisher retains the field in the complete typed Actor GC List
recipe and renders `ActorsForGC` from that recipe in a provenance-bound runtime
SDK companion header. It does not add a selected-Rust compatibility flat alias.
The header is separate from raw and canonical reflected SDK headers because a
field at, beyond, or straddling `PropertiesSize` is not a reflected
`UProperty`.

_Avoid_: reflected ActorsForGC property, primary Actors Array alias, known tail
offset.

### Runtime Path Recipe

A detached typed description of an accepted live traversal. It records each
edge's semantic roles, relative location, Raw or Xe pointer decoding, transition
kind, and complete array geometry without retaining ephemeral object addresses.
Edges are always ordered from the outer durable root toward the inner live
terminal.

In generated JSON, memory-derived addresses, RVAs, offsets, strides, masks, and
geometry are canonical uppercase hexadecimal strings with a `0x` prefix.
Ordinary counters and schema versions remain decimal JSON numbers. Generated
Rust uses hexadecimal integer literals for the same memory-derived values.
Top-level provenance keys use the exact generated Rust symbol names
`XENUINE_DECRYPT`, `UWORLD`, `GNAMES`, `CHUNK_SIZE`, `GOBJECTS`, and
`RUNTIME_ENRICHMENT`; nested recipe fields use `snake_case`.
`RUNTIME_ENRICHMENT` is mandatory in schema 7 and is either the complete typed
tree or explicit `null`, matching Rust's `Some(...)` or `None`. Omitting the key
is invalid; diagnostic reasons for `null` remain in the Discovery Report.

Runtime Enrichment composes these recipes as one rooted tree rather than
repeating the Module-to-UWorld prefix. Its ownership branch is Module to
encrypted GWorld storage to UWorld to GameInstance to LocalPlayers Array to
element `[0]` to LocalPlayer to PlayerController. Its actor branch continues
from the same UWorld through CurrentLevel, Actor Container, and Actor Array.
Each recipe names the live role from which its relative traversal continues.

For this fixed tree, the SDK supplies candidates for reflected CurrentLevel,
GameInstance, LocalPlayers, and PlayerController members, but those ownership
declarations are never publication authority without current live non-null
semantic validation. Reviewed GWorld candidates locate UWorld, while reviewed
pattern/native detectors recover unreflected Actor Container and Actor Array
edges. Every accepted edge records whether its pointer transition proved Raw or
Xe-decoded.

The two nullable Local Pawn member alternatives are the explicit exception.
`PlayerController::AcknowledgedPawn` and `Controller::Pawn` use one exact
reflected UObject-reference declaration as their member-offset authority. Their
Raw or Xe pointer recipe is derived from consistent reflected property-class
and C++ storage metadata, so a lobby with no live Pawn does not make either
coordinate missing. The complete Local Pawn target still requires the accepted
World-to-PlayerController ownership path before the detached alternatives can
be consumed.

The World-to-Level role is canonicalized as `ActorLevel`. SDK declarations
named CurrentLevel and PersistentLevel collapse into one candidate only when
they have the same member offset and resolve to the same live `ULevel`; both
source names remain evidence. Different valid live Levels are ambiguous and
neither declaration order nor name preference breaks the tie.

_Avoid_: offset chain, pointer comments, hardcoded traversal.

### Runtime Offset Alias

A stable consumer-facing scalar name for one relative location already carried
by an accepted Runtime Path Recipe. It is a compatibility convenience, not a
complete traversal contract, and never replaces the recipe's pointer decoding,
array geometry, semantic roles, or live validation evidence.

The Actor List target exposes the Level-to-container location as
`ACTOR_CONTAINER` and reserves `ACTORS_ARRAY` for the array header inside that
container. The Actor GC List target retains its accepted inline Level tail in a
separate typed recipe and runtime SDK view rather than adding another flat
selected-Rust alias.

_Avoid_: authoritative flat offset, path replacement.

### Property Offset Alias

A stable consumer-facing scalar name backed by one accepted Property Offset
from the SDK index. It may remain available when an optional live Runtime Path
Recipe for the same field is unavailable, but it carries no implied pointer
decoding or live terminal validation; the missing live recipe remains an
explicit omission.

_Avoid_: runtime-validated alias, complete traversal.

### Runtime Publication Selection

A detached collection of already-attempted Runtime Discovery Targets a consumer
wants published. It names semantic paths rather than numeric locations. An
interactive Runtime Catalog Refresh or a headless eager capture always attempts
the complete supported dependency graph before its outcomes become accepted;
this selection cannot suppress discovery work, trigger an individual live
read, or choose which detector runs.

_Avoid_: Runtime Discovery Request, offset checklist, interactive live traversal.

### Runtime Discovery Target

A consumer-selected terminal role such as Actor List, Actor GC List, Local Pawn,
Camera Manager, Root Component, or Component Transform. Selecting a target
includes every prerequisite edge needed to reach and validate that terminal;
prerequisite offsets are not independent user choices.

Each selected target is independently atomic: it contributes either one
complete accepted recipe or one typed omission. One target's omission does not
suppress successful aliases or recipes from other targets; transactional
publication still prevents a partially written artifact set.

_Avoid_: individual offset checkbox, pipeline step.

### Runtime Path Alternative

One of multiple independently discovered and validated paths to the same
Runtime Discovery Target. Alternatives may have an explicit consumption order,
but success or numeric equality on one path is never evidence for another.

For the Local Pawn target, `PlayerController::AcknowledgedPawn` is preferred and
`Controller::Pawn` is the fallback only when both paths have their own accepted,
reflection-bound recipes. A null preferred terminal may select the fallback at
consumption time; it does not weaken either reflected member coordinate.

_Avoid_: discovery fallback, copied alias.

### Discovery Report

The per-invocation diagnostic artifact containing every attempted discovery and
typed omission, including dependency failures. It may be written when Offset
Catalog generation fails, but it never presents an incomplete value set as
current authority.

By default it contains candidate counts, selected evidence, dependency status,
validation predicates, and aggregated rejection reasons. `--debug-discovery`
additionally records every candidate's raw and Xe-decoded values, rejection
predicates, dependency failures, and ephemeral live addresses using canonical
`0x...` strings. Those debug fields are diagnostic only and never enter the
authoritative provenance artifact.

The selected Discovery Report also contains a **Live Runtime Capture Catalog**.
Its attempted-target inventory exactly matches the capture request and records each
target outcome, its dependency-closed publication-selection state, and the
status of every required Runtime Discovery ID. Absence from this inventory
means the discovery is not part of the accepted live capture epoch; it must not be inferred
from an unrelated reflected item or external-coverage placeholder.

For the full production pipeline, `--output <directory>` is the single artifact
destination. That directory contains the SDK tree and fixed files
`NamesDump.txt`, `ObjectsDump.txt`, `sdk-index.json`, `offsets.rs`,
`offsets-provenance.json`, and `offsets-discovery-report.json`. The Rust and
provenance files are the authoritative transactional pair; the report is always
diagnostic.

By default the output directory must be new or empty; a non-empty destination
fails before attachment with guidance to choose another directory or pass
`--force-output`. That explicit flag replaces only Dumper-managed artifacts,
including the complete `DUMP/` tree, through a staged promotion. It preserves
unrelated user files and never clears the output directory wholesale.

_Avoid_: partial Offset Catalog, best-effort offsets, current offsets.

### External Behavioral Reference

A known-good consumer used to establish expected traversal behavior and capture
comparison evidence after discovery. Its stored constants, successful reads,
and failure locations never generate, rank, or select production values.

_Avoid_: diagnostic harness, source of numeric truth.

### Reflected Declaration

A declaration whose exact identity and metadata exist in an admissible SDK
Snapshot captured from the target's reflection graph. Stock engine source,
external SDKs, familiar names, and reconstructed padding do not qualify.

_Avoid_: expected UPROPERTY, stock reflected field, reconstructed declaration.

### Reflection Walking

Discovery and traversal of the live UE reflection graph after the GObjects Walk.
The reflection layout needed to read that graph is a bootstrap fact and must be
proved independently; the resulting declarations are GObjects Reflection
evidence.

### Reflection Layout Role

A member meaning consumed while traversing or rendering reflection, accepted by
invariants specific to that meaning. Equal or nearby numeric offsets never make
roles interchangeable: `UStruct.Children` and `UStruct.PropertyLink`, or
`UFunction.FunctionFlags` and an unrelated small integer field, remain distinct
facts. A code site may nominate a role candidate only when its instruction
semantics are relevant to that role; bounded live validation must still accept
exactly one candidate in the semantic-discovery route.

_Avoid_: reflection metadata offset, closest known field, numerically plausible
role.

### Generated Type Completeness

The SDK contains every retained aggregate whose reflection metaclass derives
from `UClass` or `UScriptStruct`, while preserving exact package identity and
the aggregate's reflection-derived C++ presentation. It does not infer or
replace obfuscated reflected identifiers with semantic names.

_Avoid_: functional completeness, filter widening, semantic deobfuscation.

### Canonical Name Catalog

A closed, versioned, engine- and build-scoped presentation input containing
reviewed alias proposals, exact raw declaration selectors, structural
predicates, and human-readable presentation evidence. Catalog resolution has
typed unique, missing, ambiguous, and conflicting outcomes; only a unique
structural match may receive an alias. The catalog contains no accepted runtime
address, RVA, decoder, pointer recipe, reflection offset, candidate priority, or
fallback and is never capture or discovery authority.

The retained SDK index stores member, function, parameter, and enum-variant
spellings exactly as reflected and stores each property's reflection class as a
separate structural fact from its rendered C++ type. Identifier sanitization
and C++ keyword handling occur only after catalog resolution while rendering.

_Avoid_: deobfuscation database, known-layout authority, offset-name source.

### Canonical Name Overlay

The mandatory, non-authoritative companion projection of a retained raw SDK
Snapshot through one validated Canonical Name Catalog. It applies aliases only
to display symbols after exact raw identities and relationships have been
resolved, uses one symbol table for declarations and references, and records
every catalog outcome in a capture-bound sidecar. Applied aliases retain the raw
reflected spelling in deterministic comments. Each record includes its exact
typed selector so the structural evidence is machine-readable. Missing,
ambiguous, conflicting, or colliding aliases fall back to the raw sanitized
symbol.

The overlay performs no live-memory reads and cannot mutate NamesDump,
ObjectsDump, the raw SDK tree, the raw SDK index, numeric layout, provenance, or
candidate accounting. The primary raw SDK continues to satisfy Generated Type
Completeness; the overlay is an additional presentation product, not a fourth
authority model and not the sole SDK output.

For a pinned Offset Generator session, the overlay is located beside the SDK
index and must match its schema-supported catalog version, build provenance,
and capture ID. Canonical aliases are primary TUI labels and search terms only;
details and persisted selectors retain raw reflected spelling. A missing,
malformed, mismatched, or colliding overlay blocks pinned TUI construction or
falls back exactly as recorded by the validated resolver; it never repairs a
selector.

_Avoid_: canonical capture, corrected SDK, semantic SDK authority, optional
pretty-name output.

### SDK Declaration Tree

A navigational projection of exact SDK packages, aggregates, declarations, and
their SDK Declaration Relationships. An Inherited Declaration remains bound to
its exact directly declaring owner; the tree is not Selected Offset Layout or
publication intent. Enum declarations and variants are browse-only facts. An
exact enum-typed property may navigate to its referenced enum without becoming
a composable offset path or changing the property's saved identity.

_Avoid_: flattened property list, offset tree, generated layout.

### Package Path Tree

The structural package portion of the SDK Declaration Tree. Slash-separated
raw package names become nested path segments. Native and `/Script/` packages
use the visible `Package -> Script -> Package` form, while malformed raw names
remain reachable beneath `Unparsed Packages`. A displayed path segment retains
its exact raw package identity or identities and may be both package-bearing
and the parent of deeper segments without becoming duplicate selectable rows.

_Avoid_: display-name package identity, flattened package list, inferred package
authority.

### Declaration Kind Filter

An optional presentation scope limiting SDK Declaration Tree browsing and
search to selected declaration kinds without removing declarations from the
verified SDK index or changing exact saved identities. The complete unfiltered
tree remains the default. The scope may be seeded before browsing and changed
interactively without restarting the browsing session. It is a multi-selection:
the `f` popup uses Space to toggle Class, Struct, Enum, Property, and Function,
Enter to apply, and Escape to cancel. A repeatable `--kind` startup option seeds
the same selection; omitting it selects every kind.

_Avoid_: required performance flag, single-choice kind filter, SDK index filter,
authority filter.

### Enum Reference Navigation

A read-only link from an exact enum-typed property, including an enum element
inside an array or set, to its exact enum declaration and variants. Navigation
does not cross the property's composition boundary, add to its Property Offset,
or make enum variant values selectable for generation. New SDK indexes retain
the exact enum identity. An older detached index may derive that target only
when exactly one enum matches; missing or multiple matches leave navigation
unavailable rather than selecting by order.

_Avoid_: enum offset traversal, composable enum path, generated enum value.

### Declaration Search Result

A search projection containing each matching exact SDK declaration or enum once
with the package, directly declaring owner, and navigation context needed to
reveal it in the SDK Declaration Tree. Search does not expand unrelated
subtrees or duplicate an Inherited Declaration under every descendant.

_Avoid_: search-expanded tree, matching aggregate subtree, inherited duplicate.

### Declaration Search Input

The modal draft query used to produce a Declaration Search Result. Editing the
draft does not rebuild the SDK Declaration Tree per keystroke: the current draft
is applied after 100 milliseconds without input, while Enter applies it
immediately. Escape closes the modal and discards only edits that have not yet
been applied by the debounce.

_Avoid_: per-keystroke tree rebuild, hidden search prompt, blocking-only search.

### SDK Declaration Relationship

An evidence-backed typed edge between exact SDK declaration identities.
`extends` identifies an aggregate's immediate super, `implements` identifies a
captured interface, and `overrides` identifies a function-level relationship
only when current capture evidence proves it; the reflection metaclass remains
a separate fact.

_Avoid_: polymorph, super string, inferred inheritance.

### Inherited Declaration

An exact declaration presented while browsing a descendant of its directly
declaring aggregate. Its inheritance distance and ancestor chain are navigation
context only; its directly declaring owner remains part of exact Property Offset
identity and authority.

_Avoid_: inherited offset, child-owned declaration, implicit selector fallback.

### SDK Offset

A noncanonical phrase that conflates registry recipes, module-relative global
locators, Property Offsets, and Native Offsets. Name the exact value kind and
its authority instead.

_Avoid_: SDK offset, SDK member offset, SDK global offset.

### Property Offset

A member offset obtained from one exact reflected declaration in an admissible
SDK Snapshot. Under Current-Invocation Semantic Authority it is GObjects
Reflection from that invocation. Under Reviewed Build-Pinned SDK Authority it
is restricted to the exact retained declaration structurally validated for the
accepted reviewed build and carries distinct pinned provenance. Exact identity
includes package, directly declaring owner kind and name, and reflected
property name. Inheritance is not an implicit fallback. Duplicate matching
declarations are ambiguity, not permission to choose one.

A controlled Semantic Alias may use typed structural predicates and a live
runtime validator under Current-Invocation Semantic Authority when obfuscation
or renaming prevents an exact textual selector. It must still resolve exactly
once. Reviewed Build-Pinned SDK Authority cannot resolve or publish Semantic
Aliases. The manifest persists the semantic selector, never the resulting
number.

### Native Offset

An offset not established by an exact reflected declaration. It requires
Runtime Semantic Discovery over bounded live state, exact captured class
identity, multiple independent objects or epochs where the invariant requires
them, and exactly-one-candidate acceptance. Its containing class does not change
its authority, and numeric equality with a reflected or historical value does
not reclassify it as a Property Offset.

### Offset Manifest

The version-controlled collection of semantic reflection selectors, Runtime
Discovery Targets, stable consumer aliases, explicit compatibility options,
the Selected Offset Layout and its per-row publication settings, and optional
External Consumer Coverage Contract.
It may describe what to discover and how to
present it, but it must not contain an accepted number, resolved value, AOB,
production RVA, profile fallback, or manual authority.

An Offset Manifest is authority-independent intent. Loading it under a weaker
authority never deletes or converts unsupported semantic selectors, Runtime
Discovery Targets, compatibility options, or layout entries. Those records
remain visible and save losslessly, while capability checks block publication.

### External Consumer Coverage Contract

The optional, versioned, numeric-free portion of detached publication intent
that inventories the reviewed external-consumer symbol set. Each entry is
classified as Core, Core Supporting, GObjects Reflection, Runtime Semantic
Discovery, deterministic composition, an explicit compatibility mapping, a
typed unresolved requirement, or a suspicious candidate. It may name canonical
catalog items, target recipes, projections, and missing Runtime Discovery IDs;
it may not contain an offset, RVA, address, pointer recipe, accepted value,
historical value, or fallback.

When present, the contract is complete and closed. Unknown, missing, duplicate,
or semantically changed mappings block publication. Accepted entries must map
to the authority-bearing item or typed recipe/projection in the same Combined
Selected Offset Catalog. Deferred entries remain visible in the Discovery
Report with the missing authority and a non-unique status, while receiving no
Rust or C++ placeholder. Legacy names do not rename canonical authority:
`LOCAL_PLAYER` maps to the `LOCAL_PLAYERS` array contract, the flattened legacy
Actors entry maps to the separate Actor Container and Actor Array roles, and
legacy `MESH_3P` maps to canonical `MESH_3P_WEAPON`.

A suspicious candidate pairs one independently authorized canonical item with
an unresolved external requirement for research presentation. It never aliases,
renames, or transfers authority between them. The canonical item may emit with
its own exact provenance; the unresolved external name receives no constant and
retains its non-unique discovery status and missing-authority diagnostic.

_Avoid_: external values manifest, compatibility fallback table, accepted
address inventory.

### Selected Offset Layout

The consumer-authored arrangement of Selected Offset Catalog items into ordered
named groups with a stable order inside each group. Each row is keyed by stable
catalog identity and may carry an enabled state plus an emitted output-name
override. Decoder rows emit Rust functions; every other row, including a typed
Runtime Path Recipe, emits a Rust constant. Output naming and omission are
presentation intent, not discovery authority or provenance, and are never
inferred from an SDK owner, numeric value, or provenance kind.

Core and Core Supporting rows keep their canonical output names and are always
enabled. The two FName decoder rows, every dependency-closed selected target
recipe, and every item required by External Consumer Coverage are also always
enabled, although non-Core decoder and recipe output names may be changed.
Other disabled rows remain visible and persisted for review but are omitted
from generated Rust and generated selected provenance. Output names must be
valid for their `fn` or `const` form and unique across the layout.

_Avoid_: provenance group, automatic category, transient sort order.

### Layout Group

One consumer-named ordered section of the Selected Offset Layout. Every planned
stable selected-catalog identity belongs to exactly one Layout Group; the
reserved `Unassigned` group is the review work queue and blocks generation
while nonempty. Disablement does not remove the stable row from this manifest
layout; it affects only the generated projection.

_Avoid_: category, source group, provenance group.

### Offset Source

The allowed authority kind together with the exact declaration path or Runtime
Semantic Discovery location that produced a Selected Offset Catalog item. It is
derived from typed provenance and is not a free-form comment or an inference
from the emitted value.

_Avoid_: source comment, origin guess, external-reference source.

### Selected Offset Catalog

The transactional consumer artifact produced by the selector workflow from one
verified SDK index, one Offset Manifest, and the accepted results of its Runtime
Discovery Request. Under Current-Invocation Semantic Authority it may contain
Property Offset Aliases plus complete accepted Runtime Path Recipes and their
Runtime Offset Aliases, plus the two accepted FName decoder functions derived
from `UObjectLayout` bootstrap evidence. Under Reviewed Build-Pinned SDK
Authority it may contain only exact reflected Property Offset Aliases with a
typed reviewed-definition binding, capture ID, and exact raw selector path; its
request and runtime availability are empty. Mixed unsupported intent blocks the
entire selected publication rather than emitting a subset. The catalog is
separate from the fixed Core Offset Catalog and cannot add fields to or
implicitly replace that production contract.

Under Current-Invocation Semantic Authority, target dependency closure is also
publication closure. Every accepted prerequisite recipe is emitted once as its
own catalog item and dependent recipes retain typed target references instead
of copying prerequisite paths. The runtime SDK companion derives the primary
Actor List view from that single recipe: the Level member is typed as storage
for a Raw/Xe-decoded native-container address, while the Actor Array header and
its data/count/capacity geometry are laid out inside a separate native-container
prefix. Raw and canonical reflected SDK headers continue to show unreflected
Level bytes as padding.

_Avoid_: extended Core Offset Catalog, partial selected offsets.

### Core Offset Catalog

The minimal authoritative generated set containing exactly five top-level
outputs: `XENUINE_DECRYPT`, `UWORLD`, `GNAMES`, `CHUNK_SIZE`, and `GOBJECTS`.
Supporting UObject/FName layout facts, decoder details, pointer-read geometry,
and traversal steps remain nested recipe or provenance evidence; they do not
expand the top-level Core Offset Catalog. Actor ownership and gameplay-field
paths are separate enrichments and do not define this catalog's completeness.
`XENUINE_DECRYPT`, `UWORLD`, and `CHUNK_SIZE` are scalar values; `GNAMES` and
`GOBJECTS` are typed recipes.

The production full pipeline does not consume the Offset Selection Manifest.
It resolves only this fixed core contract and the fixed optional Runtime
Enrichment tree. Other reflected or gameplay offsets remain available through
the SDK and the separate selector/TUI workflow; they cannot expand the
production catalog implicitly.

`CHUNK_SIZE` is the number of `FNameEntry` pointer slots per GNames chunk. It
is neither a byte size nor GObjects geometry, and it is accepted only when the
current live GNames Walk validates the same chunk structure.

Within that catalog, `UWORLD` is specifically the GWorld Storage RVA. Consumers
read the routine pointer stored at `module_base + XENUINE_DECRYPT`, read GWorld
Storage, and apply that routine to obtain the live UWorld object address. That
Live Address is ephemeral validation state and is never generated or serialized.
Core publication requires that traversal to resolve exactly one valid live
`UWorld`. A complete Runtime Enrichment repeats the storage-to-`UWorld`
contract as its first typed path before describing inner ownership paths.

Live acceptance is invariant-based rather than state-name-based. A lobby-only
run qualifies when it supplies the required valid UWorld, ActorLevel, non-empty
Actor Array, `LocalPlayers[0]`, and PlayerController. Movement and an active
match are not requirements. A lobby missing an enrichment invariant may prove
the core layer only.

Core-only generation with `RUNTIME_ENRICHMENT = None` is a valid operational
outcome, but it does not complete delivery of this first Runtime Enrichment
milestone. Milestone acceptance requires one current live run that publishes
`RUNTIME_ENRICHMENT = Some(...)` with the entire rooted tree validated.

_Avoid_: bootstrap offsets, runtime path, essential offsets.

### SDK Snapshot

The capture-bound structured model of retained Reflected Declarations,
relationships, provenance, and typed discovery outcomes. It is not a rendered
header tree or a synonym for a collection of offsets.

_Avoid_: SDK offsets, generated headers, reflection dump.

### SDK Dump

The rendered C++ declaration artifacts produced from an admissible SDK
Snapshot. It presents reflected types and never reclassifies global locators or
Native Offsets as Reflected Declarations.

_Avoid_: SDK Snapshot, SDK index, offsets dump.

### SDK index

The detached, versioned, machine-readable representation of an admissible SDK
Snapshot. Schema 19 has a
required closed `authority_model`: `current_invocation_semantic` carries the
existing complete typed discovery-evidence contract, while
`reviewed_build_pinned` carries a reviewed definition ID/version and the exact
timestamp, `SizeOfImage`, and `.text` name/RVA/size/SHA-256 binding. Pinned
indexes retain declarations and relationships but contain no bootstrap/runtime
records, runtime capture plans, runtime outcomes, or Runtime Refresh ID.

A number loaded from an index is not independently authoritative. Semantic
records must be admissible, internally complete, and bound to the root build
and Capture ID. Every accepted runtime record and typed omission belongs to one
complete runtime epoch identified by the index's distinct Runtime Refresh ID;
a base SDK index without runtime outcomes has no such ID. Schema validation
requires the top-level ID, every Runtime Discovery record, and every Runtime
Discovery Target outcome to agree, so records from two refresh attempts cannot
be composed. Pinned reflected
values must resolve uniquely through their exact raw selector and retain the
root pinned binding and Capture ID. Schema 19 also records registry roles and
layouts, bounded-probe scope, complete-walk accounting, coordinate kinds, and
the two-level capture/refresh identity explicitly. Schema 18 and earlier,
missing-authority, missing-refresh-identity, unknown-authority,
stale-definition, and old-build documents cannot be promoted or relabeled;
they require recapture or regeneration.

### Loot Item Evidence Artifact

`loot-item-evidence.json` is a deterministic, schema-versioned companion to an
SDK capture. It is bound to the same build identity and records each retained
item-table row by stable row name and item ID, together with its source table,
row-struct identity, display and detailed text candidates, item-class
candidates, and equipment-level candidates. Candidate-valued fields use the
closed states `unavailable`, `exact`, and `ambiguous`; ambiguity is preserved
and never resolved by ordering, familiarity, or historical similarity.

The artifact also records the reflection-derived row-member coordinates and
the native container layout needed to reproduce the walk. It never persists
process addresses or numeric GName IDs. It is review evidence for maintaining
a customizable external item catalog, not an Offset Catalog and not authority
to silently certify a semantic identity. Every SDK-producing route stages and
promotes it with the managed SDK artifact set, so a failed capture cannot leave
it out of sync with `sdk-index.json`, `NamesDump.txt`, or `ObjectsDump.txt`.

_Avoid_: inferred loot label, name-only certification, best-effort item map.

### Runtime Refresh ID

The identity of one complete Runtime Catalog Refresh epoch under a root SDK
Capture ID. It changes for every attempt while the root build, Capture ID,
retained registries, and Reflected Declarations remain fixed. All accepted
Runtime Semantic Discovery outcomes and omissions in one snapshot and its
publication artifacts carry that same identity. It is not a PID, process
handle, timestamp oracle, or serialized refresh capability.

_Avoid_: Capture ID, retry number, process identity.

## Semantic-discovery stages and dependencies

The interactive semantic-discovery pipeline has two deep live operations
separated by a durable SDK checkpoint and detachment. Callers do not invoke
bootstrap typestates, registry walks, reflection traversal, or individual
runtime detectors; each deep module owns its dependency ordering, bounded
probes, accounting, and evidence construction.

`LiveCapture` accepts the first attached Memory Reader, captured module,
validated Pattern Catalog, and Capture Request. It owns bootstrap, the one
complete walk of each registry, and reflection declaration capture, then
returns a Capture Result plus a private same-session runtime handoff. The base
SDK and SDK index are verified, written, and reloaded before the first
attachment and module session are dropped.

The TUI receives only an opaque Runtime Catalog Refresh capability. On
`Attach & Refresh All`, its deep module reattaches to the captured PID,
revalidates process lifetime, module and SDK provenance, retained Object
Snapshot usability, and Pattern Catalog authority, then delegates detector work
to `LiveRuntimeCapture`. That detector layer owns GWorld and attempts every
supported Runtime Discovery Target exactly once in dependency order. The
private handoff retains the initialized XeDecrypt and Object Snapshot, so no
refresh initializes XeDecrypt again, repeats a registry walk, captures
reflection, or renders the SDK.

Semantic progress and typed provisional outcomes remain in a separate overlay.
The refresh validates complete accounting, one root Capture ID, one Runtime
Refresh ID, and all recipes before dropping its module and process attachment.
Only confirmed detachment permits the TUI to accept the complete epoch as an
unsaved in-memory candidate.

The TUI must make this boundary visible: its header reports whether the bounded
refresh is attached or detached and shows the root Capture ID, current Runtime
Refresh ID, and build. Lowercase `s` atomically saves the enriched index and
manifest; uppercase `X` saves first and publishes only after detachment.
Uppercase `R` closes the TUI before a new complete SDK capture and reopens
review only after its new baseline is durable. A standalone detached Offset
Generator has neither refresh nor recapture authority and reports both as
unavailable.

Process attachment stays behind the live Runtime Catalog Refresh adapter; YAML
parsing and final artifact writes stay outside the live detector layer. This
keeps transport, UI, and filesystem adapters replaceable while making the
exactly-once registry operation enforceable at module interfaces.

For Windows production semantic discovery, process selection means resolving
the `UnrealWindow` class with `FindWindowW`, obtaining its PID with
`GetWindowThreadProcessId`, and validating the readable `TslGame.exe` module
and PE identity. That validation creates the initial semantic attachment.
Runtime refresh may later reattach only to that captured PID and verified
process lifetime; process-name enumeration and resident-memory ranking are
never refresh fallbacks. Missing or invalid initial window selection fails
closed.

### 1. Bootstrap Semantic Discovery

Bootstrap occurs before GObjects Reflection and establishes only the facts
needed to reach and interpret the registries and reflection graph. These include
as applicable:

- the XeDecrypt family and current-invocation key arguments;
- GNames storage, pointer recipes, metadata, and chunk behavior;
- GObjects storage, count, item layout, and object-pointer recipe;
- FName and core UObject layouts and transforms;
- the reflection layout and any current-invocation-derived decoder program.

Bootstrap candidates must be accepted by structural and semantic invariants,
not by persisted code locations or a byte-pattern match alone. Reproducible
current-invocation pattern families may enumerate candidates for the narrow
bootstrap/GWorld exception, including code sites whose decoded instructions
propose core UObject and reflection-layout facts; decoded candidates still
require exactly-one live semantic validation.

### 2. GObjects Reflection

After one complete GNames Walk and one complete GObjects Walk, reflection-layout
capture produces exact declarations. Property Offsets and checked inline-struct
composition derive from those declarations. Exact means exactly one declaration
identity, not merely one numeric offset.

### 3. Runtime Semantic Discovery

Post-walk discovery uses retained names, objects, reflected declarations, live
memory, and exact class identities. It covers GWorld and native consumer facts
such as world ownership chains, actor arrays, runtime transforms, temporal
velocity, skeletal storage, and trajectory configuration.

This work runs inside `LiveRuntimeCapture` after the SDK is durable, on the same
still-live attachment. It resolves the current ephemeral UWorld through
the validated GWorld candidate and retained Object Snapshot, traverses the
required live World/Level/Actor and component relationships, and completes every
requested runtime detector before returning. Absolute live object addresses are
traversal state, not generated offsets and not detached authority.

Each production runtime epoch attempts every supported runtime detector once.
For interactive semantic work, that epoch begins only when the operator invokes
`Attach & Refresh All`; for headless semantic work it remains eager. A missing,
ambiguous, unsupported, or read-failed optional detector becomes a typed
omission; it does not invalidate an otherwise complete SDK Snapshot. Detector
failures never substitute an old or default value.

Runtime probes are bounded and share the retained snapshots. They do not rescan
GNames or GObjects. Fields such as historical `OBJECT_ID` aliases that describe
core UObject/FName layout remain bootstrap facts; they are not ordinary runtime
offsets merely because consumers expose them.

A standalone detached Offset Generator does not attach to a process or perform
Runtime Semantic Discovery. The SDK-first interactive semantic TUI is distinct:
it may hold an opaque, invocation-local Runtime Catalog Refresh capability, but
it never receives a Memory Reader, process handle, Live Address, or
individual-read command. Both surfaces resolve Property Offsets from exact SDK
declarations and consume only accepted Runtime Discovery records for Native
Offsets. They may publish any selected accepted subset; unavailable targets
retain typed outcomes and layout positions without emitting stale/default Rust
symbols.

## The bootstrap circular dependency

GObjects cannot discover everything needed to walk itself. Before the first
valid GObjects Walk, the Dumper must already know how to find and interpret
XeDecrypt, GNames, GObjects storage, core UObject identity fields, and enough
reflection layout to capture declarations. GObjects Reflection therefore cannot
be cited as authority for its own prerequisites.

The dependency is resolved by an independent semantic bootstrap chain:

```text
current module and live memory
  -> decrypt discovery
  -> GNames discovery
  -> one complete GNames Walk
  -> GObjects and core UObject discovery
  -> one complete GObjects Walk
  -> reflection-layout discovery and declaration capture
  -> verify and emit the SDK and SDK index
  -> detach the initial attachment
  -> open the interactive TUI with an opaque refresh capability
  -> operator requests Attach & Refresh All
  -> reattach to the captured PID and validate process/module/SDK identity
  -> GWorld discovery from the retained Object Snapshot
  -> attempt every supported runtime target once in dependency order
  -> validate one complete runtime-refresh epoch
  -> detach
  -> accept a coherent unsaved candidate
  -> atomically save the enriched SDK index and Runtime Publication Selection
  -> transactional combined artifacts
```

The headless route keeps the same detector order but performs the runtime epoch
eagerly on its initial attachment before detaching. Neither route repeats the
complete GNames Walk, complete GObjects Walk, reflection capture, or SDK
rendering during runtime work.

Some stages constrain one another and may use bounded candidate probes, but a
candidate is accepted only by current-invocation evidence with explicit
dependencies. If an encryption recipe, keyed argument, layout, or transport
capability cannot be established independently, the result is unsupported. The
Dumper must not pretend that a later reflection result bootstrapped its own walk
or silently call a static engine definition.

## Fail-closed outcomes

Build-Pinned SDK Capture fails before publication on identity mismatch, locator
failure or ambiguity, unreadable roots, implausible registry metadata, a failed
fixed UObject/reflection sample, registry traversal failure, render failure, or
staged index/overlay validation failure. It never invokes semantic discovery as
fallback. Detached pinned selected publication validates exact selectors and
all capability blockers before replacing Rust, provenance, or report files.
The outcome vocabulary below applies to the semantic-discovery detectors.

Every detector has explicit `unique`, `missing`, `ambiguous`, `unsupported`, or
`read_failed` semantics. Equivalent typed names are acceptable, but their
behavior is fixed:

- `unique` means exactly one accepted candidate with sufficient semantic anchors
  and validation evidence;
- every other outcome contains no selected value;
- bootstrap facts required to capture registries or reflection stop the capture
  with actionable diagnostics;
- optional runtime discoveries are recorded as omissions and their constants are
  not emitted;
- a required downstream alias that is unresolved prevents full offset
  generation;
- generation never substitutes zero, an old value, a default, or an existing
  output file;
- multi-artifact generation validates everything before transactional promotion, so
  a partial catalog is never presented as complete.

A valid semantic value may itself be zero, such as a member at offset zero or a
false capability flag. Validation is variant-specific; fail-closed behavior must
not be implemented as a universal nonzero test.

Preserving an old output after a failed generation is a filesystem safety
behavior only. The preserved file is not evidence for the current capture and
must not be reported as newly generated or current.

## Machine-readable provenance

Every emitted constant must have a typed machine-readable provenance record.
Free-form comments or an evidence string alone are insufficient. The schema is
closed and versioned and rejects unknown fields. In the semantic route it
records at least:

- output name and typed value;
- one of `bootstrap_semantic`, `gobjects_reflection`, or `runtime_semantic`;
- root build identity and a capture ID shared by all evidence from the capture;
- discovery status and candidate accounting (`examined`, `viable`, `accepted`);
- semantic anchors used to identify the value;
- validation predicates, sample counts, and results;
- dependencies on earlier discovery records;
- for reflection, the complete exact declaration path or typed Semantic Alias;
- for an omission, its status and diagnostic with no selected value.

A pinned Selected Offset Catalog uses `reviewed_build_pinned` only for an exact
reflected Property Offset. That record contains the reviewed definition and
module/code binding, root capture ID, exact raw selector path, and component
offsets. It contains no semantic status, anchors, candidate accounting,
bootstrap/runtime record, or GObjects Reflection claim.

An accepted record must have `unique` status, exactly one accepted candidate,
nonempty semantic anchors and validation evidence, an allowed typed value, and
build/capture identities matching the root artifact. Stale, mismatched,
incomplete, ambiguous, or unrecognized evidence is rejected.

Generated constants and generated provenance have an exact name/value bijection.
Human-readable source comments are deterministic labels derived from the typed
kind:

- `Bootstrap semantic discovery:`
- `GObjects reflection:`
- `Runtime semantic discovery:`
- `Reviewed build-pinned SDK authority:`

The generated number is an output of its evidence. It must never be read back as
a future discovery input.

## Known values and research tools

Current and historical RVAs, offsets, keys, layouts, transforms, signatures,
and reference-project values may exist only in explicitly test-only fixtures or
operator debug tooling. They are **oracles after discovery**:

1. run discovery without supplying or reading the known value;
2. complete candidate selection from semantic evidence;
3. compare the selected result to the oracle for a test assertion or diagnostic;
4. never change selection, ranking, status, or emitted output because of that
   comparison.

Cheat Engine and Ghidra are read-only verification and research instruments for
this policy. Their decoded observations may help design invariants, proposed
pattern families, instruction-decoder fixtures, and post-selection assertions.
Those proposals must be reviewed into version-controlled definitions and tests.
Production capture cannot invoke the tools or consume their observed addresses
or values.

A temporary legacy implementation used during migration is not an exception.
It must not be a production fallback or release feature and must ultimately be
confined to structurally test-only code.

## Required tests

Every production detector and emitted authority-bearing field requires tests at
the module interface.

Build-pinned tests additionally cover the complete identity conjunction before
memory reads, bounded locator cardinality/extraction, fixed corruption cases,
one complete walk per registry, the reviewed V3 address-selected decoder,
retained-only rendering, transactional publication of the schema-19 index and
canonical companion set, the absence of semantic and post-SDK work, and
byte-identical output across Memory Transports. Detached tests bind the sibling
overlay, derive TUI capabilities from authority, preserve unsupported manifest
intent, and enforce all-or-nothing pinned reflected publication.

### Candidate accounting and ambiguity

- zero viable candidates produces a missing or unsupported record with no value;
- one semantically valid candidate produces one accepted record;
- two semantically valid candidates produce ambiguity with no value;
- duplicate declarations, equivalent numbers, stable ordering, or worker
  completion order never break a tie;
- missing and ambiguous records cannot be serialized as accepted evidence.

### Relocation

Fixtures relocate module bases, global storage, registry structures, object
fields, item strides, and native fields while preserving the semantic graph.
Discovery and generated results must follow the relocation without source,
manifest, or oracle changes. Mutating a known oracle without changing live
semantics must not change selection.

### Capability and encrypted-code independence

Fixtures make authorized pattern search regions or selected decrypt targets
unreadable and prove bootstrap reports unsupported rather than using an RVA,
copied routine, old output, or static fallback. Property Offset resolution and
ordinary post-walk Runtime Semantic Discovery do not introduce additional
Signature Scanning dependencies.

### SDK-first interactive refresh and headless eager capture

Tests prove the SDK Dump and base index are durable and the initial attachment
is closed before the first interactive input. They prove one XeDecrypt
initialization, one complete GNames Walk, and one complete GObjects Walk across
the logical invocation, regardless of refresh retries. Refresh tests cover the
captured PID and process-lifetime identity, module and SDK provenance, retained
Object Snapshot, Pattern Catalog, one attempt per supported target in
dependency order, blocked-target zero-read behavior, cooperative cancellation,
monotonic events, confirmed detachment, and whole-epoch replacement. The
retained-snapshot check rereads only the bounded already-known World cohort and
compares decoded UObject identity; it performs no registry enumeration. Opt-in
debug tests also prove candidate Live Addresses are visibly diagnostic and are
removed at the deep refresh seam when debug discovery is disabled. Save and
publication tests cover the root Capture ID plus distinct Runtime Refresh ID,
the atomic index/manifest pair, complete Rust/C++/provenance agreement, and
four-file rollback. Separate tests preserve the noninteractive eager route and
prove detached and pinned TUI sessions cannot acquire live capability.

Architecture-policy tests inspect production structure and configuration rather
than banning words repository-wide. Historical ADR text, diagnostics, and
explicitly test-only oracle fixtures remain legal.

## Contributor checklist

Before adding or changing an emitted constant, first identify whether it belongs
to the narrowly scoped Build-Pinned SDK Capture or the semantic-discovery route.
For build-pinned facts, document the exact identity, reviewed evidence, bounded
locator/sanity failure, authority-gated output consumer, and frozen regression
fixture.
For semantic-discovery facts, answer all of the following:

1. Which of the three allowed authorities produces it?
2. What independent semantic anchors identify it without a known number?
3. What bounded validation proves the candidate and why is exactly one required?
4. What are its explicit discovery dependencies?
5. What typed omission is produced for zero and multiple candidates?
6. Where is its machine-readable provenance defined and validated?
7. Which relocation and ambiguity tests prove that the result follows semantics
   rather than a location?
8. Are all known values confined to post-discovery test/debug oracles?
9. Does the implementation preserve one complete walk per registry?
10. Does failure leave no new or stale value presented as current?

If any answer is missing, the value is not ready for production emission.
