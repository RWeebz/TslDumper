# Dumper domain context and offset-authority policy

This document is the normative domain and production-authority guide for the
Dumper workspace. ADRs record why the architecture changed; this document states
the rules contributors must apply now. If historical documentation conflicts
with this guide, follow ADR 0009 as scoped by ADR 0014 and this guide.

## Production authority models

Production has two explicit, non-fallback authority models:

1. **Reviewed Build-Pinned SDK Authority** is used only by implicit execution
   and `run` without `--semantic-discovery`. It applies to one source-defined
   current build only after PE timestamp, `SizeOfImage`, and SHA-256 all match.
   It may supply the reviewed XeDecrypt, GNames, GObjects, UObject, and V3
   reflection recipes needed to emit C++ SDK headers, NamesDump, and ObjectsDump.
   It emits no semantic SDK index, performs no Runtime Semantic Discovery, and
   stops after transactional SDK publication.
2. **Current-Invocation Semantic Authority** is used by
   `run --semantic-discovery` and the existing research pipeline. It retains the
   closed authority model from ADR 0009 and the Pattern Catalog rules from ADR
   0010. Build-pinned facts never enter, rank, or rescue this route.

There is no automatic fallback between these models. A pinned identity,
locator, sanity, capture, or render failure leaves the prior artifact set
unchanged. A future build requires an intentional definition update or a
separate semantic-discovery investigation.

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
fixed sanity suite, limited outputs, and transactional publication boundary.
Renaming a number as evidence, a default, or a bootstrap definition does not
extend that authority.

## Canonical terms

### Build-Pinned SDK Capture

The default, one-build production operation authorized by ADR 0014. It verifies
the complete pinned module identity before resolving narrow locators or reading
registries with reviewed layouts, performs one complete GNames Walk and one
complete GObjects Walk, renders only from retained records, transactionally publishes
the SDK/dumps, and stops. It is not Bootstrap Semantic Discovery and must never
claim semantic provenance.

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
Build-Pinned SDK Capture does reconstruct the mapped image in memory because
its SHA-256 is one mandatory identity field; writing those bytes remains
optional.
Authorized pattern discovery does require its bounded live search regions to be
readable through the chosen Memory Transport. If those bytes or a selected
decrypt target cannot be read, that bootstrap capability is unsupported and
fails closed.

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

### GNames

The target's live name registry. Bootstrap must discover enough of its storage,
layout, pointer recipes, counts, and chunk behavior to prove strong name
semantics before the one complete GNames Walk. `GNames` is the domain concept,
not a promise of one engine layout. The current UE4.16.3-based TslGame lineage
and the TslDumper behavioral reference use a chunked `TNameEntryArray` of
`FNameEntry` pointers; do not label that observed shape `FNamePool`. A future
target with a true pool layout requires a separate registry-layout adapter and
its own live invariants.

### GObjects

The target's live object registry. Bootstrap must discover its storage and item
layout together with the core UObject layout needed to prove slot/index
agreement, FName resolution, class closure, and valid outer chains before the
one complete GObjects Walk.

### GObjects Walk

The single complete, accounted traversal of every reported GObjects slot. It
produces a retained Object Snapshot used by later discovery. Candidate probes
are not a GObjects Walk, and later modules must not rescan the registry.

### GWorld

The current-invocation discovery of storage that resolves to the unique live
World identified through the retained Object Snapshot. GWorld discovery is
Runtime Semantic Discovery. The selected absolute World pointer is ephemeral;
only an admissible storage-relative result and typed evidence may enter detached
artifacts.

### Reflection Walking

Discovery and traversal of the live UE reflection graph after the GObjects Walk.
The reflection layout needed to read that graph is a bootstrap fact and must be
proved independently; the resulting declarations are GObjects Reflection
evidence.

### Property Offset

A member offset obtained from one exact reflected declaration in the current
capture. Exact identity includes package, directly declaring owner kind and
name, and reflected property name. Inheritance is not an implicit fallback.
Duplicate matching declarations are ambiguity, not permission to choose one.

A controlled Semantic Alias may use typed structural predicates and a live
runtime validator when obfuscation or renaming prevents an exact textual
selector. It must still resolve exactly once. The manifest persists the
semantic selector, never the resulting number.

### Native Offset

An offset not established by an exact reflected declaration. It requires
Runtime Semantic Discovery over bounded live state, exact captured class
identity, multiple independent objects or epochs where the invariant requires
them, and exactly-one-candidate acceptance. Numeric equality with a reflected or
historical value does not reclassify it as a Property Offset.

### Offset Manifest

The version-controlled collection of semantic reflection selectors and stable
consumer aliases. It may describe what to discover, but it must not contain an
accepted number, resolved value, AOB, production RVA, profile fallback, or
manual authority.

### SDK index

The detached, versioned, machine-readable result of a capture. It may carry
complete typed discovery evidence into offline rendering or generation. A
number loaded from the index is not independently authoritative: its discovery
record must be admissible, internally complete, and bound to the index's build
identity and capture ID. An old-schema or old-build index cannot be upgraded by
labeling its stored numbers as semantic evidence.

## Semantic-discovery stages and dependencies

The semantic-discovery pipeline has two deep live operations separated by a
durable SDK boundary. Callers do not invoke bootstrap typestates, registry walks,
reflection traversal, or individual runtime detectors; each deep module owns
its dependency ordering, bounded probes, accounting, and evidence construction.

`LiveCapture` accepts the first attached Memory Reader, captured module,
validated Pattern Catalog, and Capture Request. It owns bootstrap, the one
complete walk of each registry, and reflection declaration capture, then
returns a detached Capture Result plus a private current-session runtime
handoff. The SDK and SDK index are verified and written before this attachment
is closed.

`LiveRuntimeCapture` accepts a fresh attachment to the same PID, a freshly
captured matching module, the SDK index reloaded from JSON, the validated
Pattern Catalog, and the private handoff. It owns GWorld and all requested
Runtime Semantic Discovery. The handoff retains the Object Snapshot so this
phase cannot trigger another complete registry walk; its ephemeral addresses
are never serialized as detached authority.

Process attachment, YAML/file parsing, the durable JSON handoff, and final
artifact writes remain outside both deep modules. This keeps transport and
filesystem adapters replaceable while making the exactly-once registry
operation enforceable at their interfaces.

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

This work runs inside `LiveRuntimeCapture` after the SDK is durable and the CLI
has reattached to the same PID. It resolves the current ephemeral UWorld through
the validated GWorld candidate and retained Object Snapshot, traverses the
required live World/Level/Actor and component relationships, and completes every
requested runtime detector before returning. Absolute live object addresses are
traversal state, not generated offsets and not detached authority.

A production capture attempts every supported runtime detector once. A missing,
ambiguous, unsupported, or read-failed optional detector becomes a typed
omission; it does not invalidate an otherwise complete SDK Snapshot. Detector
failures never substitute an old or default value.

Runtime probes are bounded and share the retained snapshots. They do not rescan
GNames or GObjects. Fields such as historical `OBJECT_ID` aliases that describe
core UObject/FName layout remain bootstrap facts; they are not ordinary runtime
offsets merely because consumers expose them.

The detached Offset Generator does not attach to a process or perform Runtime
Semantic Discovery. It resolves Property Offsets from exact SDK declarations and
consumes already accepted Runtime Discovery records for Native Offsets. If a
required detector was not completed by `LiveRuntimeCapture`, generation fails
with a missing result and a new capture is required.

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
  -> detach and reattach to the same PID
  -> GWorld discovery from the retained Object Snapshot
  -> bounded runtime-offset discovery
  -> enriched SDK index and generated artifacts
```

Some stages constrain one another and may use bounded candidate probes, but a
candidate is accepted only by current-invocation evidence with explicit
dependencies. If an encryption recipe, keyed argument, layout, or transport
capability cannot be established independently, the result is unsupported. The
Dumper must not pretend that a later reflection result bootstrapped its own walk
or silently call a static engine definition.

## Fail-closed outcomes

Build-Pinned SDK Capture fails before publication on identity mismatch, locator
failure or ambiguity, unreadable roots, implausible registry metadata, a failed
fixed UObject/reflection sample, registry traversal failure, or render failure.
It never invokes semantic discovery as fallback. The outcome vocabulary below
applies to the semantic-discovery detectors.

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
closed and versioned, rejects unknown fields, and records at least:

- output name and typed value;
- one of `bootstrap_semantic`, `gobjects_reflection`, or `runtime_semantic`;
- root build identity and a capture ID shared by all evidence from the capture;
- discovery status and candidate accounting (`examined`, `viable`, `accepted`);
- semantic anchors used to identify the value;
- validation predicates, sample counts, and results;
- dependencies on earlier discovery records;
- for reflection, the complete exact declaration path or typed Semantic Alias;
- for an omission, its status and diagnostic with no selected value.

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
retained-only rendering, transactional publication, the absence of semantic and
post-SDK work, and byte-identical output across Memory Transports.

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

### Two-attachment handoff and provenance

Tests prove one complete GNames Walk and one complete GObjects Walk, deny later
registry access, cross a JSON serialization/deserialization boundary, verify
the same PID and module/build provenance on reattachment, verify release-mode
terminal accounting, reject build/capture mismatches, and enforce the generated
constant/provenance bijection.

Architecture-policy tests inspect production structure and configuration rather
than banning words repository-wide. Historical ADR text, diagnostics, and
explicitly test-only oracle fixtures remain legal.

## Contributor checklist

Before adding or changing an emitted constant, first identify whether it belongs
to the narrowly scoped Build-Pinned SDK Capture or the semantic-discovery route.
For build-pinned facts, document the exact identity, reviewed evidence, bounded
locator/sanity failure, limited output consumer, and frozen regression fixture.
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
