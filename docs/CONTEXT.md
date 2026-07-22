# Dumper domain context and offset-authority policy

This document is the normative domain and production-authority guide for the
Dumper workspace. ADRs record why the architecture changed; this document states
the rules contributors must apply now. If historical documentation conflicts
with this guide, follow ADR 0009 and this guide.

## The no-static invariant

> A production value may be emitted only from evidence obtained from the target
> by one capture invocation. Persisted numbers, an undecoded byte-pattern match
> by itself, manually verified values, and historical similarity are never
> production authority. The narrow pattern-assisted bootstrap exception in ADR
> 0010 still requires decoded candidates plus exactly-one live semantic
> validation.

The only production authorities are:

1. **Bootstrap Semantic Discovery** from current-invocation evidence independent
   of GObjects reflection.
2. **GObjects Reflection** using exact declarations captured in that invocation.
3. **Runtime Semantic Discovery** using current-invocation live object state
   after the required registries have been captured.

A deterministic composition of values from those authorities, such as adding
exact inline-struct Property Offsets, is a derivation from an allowed authority;
it is not a fourth authority.

The following may be recorded as validation or diagnostic metadata but may not
generate, rank, select, disambiguate, or fill a candidate:

- a persisted RVA, address, layout, key, transform, or resolved offset;
- an AOB/signature match location, match order, or persisted match index by itself;
- a numeric current-build layout embedded in source or configuration;
- a manual, accepted, reviewed, or build-verified number;
- a historical profile, old SDK index, previous generated output, reference
  project value, or another build's discovery result;
- proximity or equality to a known value;
- a canonical pointer or matching build identity by itself;
- a value obtained from Cheat Engine, Ghidra, or another research instrument.

No new static exception may be introduced through a comment, manifest, profile,
fixture copied into production, fallback branch, or `src/engine.rs`. Renaming a
number as evidence, a default, or a bootstrap definition does not change its
authority.

## Canonical terms

### PE Dump

A captured representation of the target module's PE metadata and available
image sections. A PE Dump is evidence about one image, not authority for an
offset. Production discovery must not require the module's executable `.text`
section to be captured. If a selected decrypt target itself cannot be read by
the chosen Memory Transport, that bootstrap capability is unsupported and
fails closed.

### Signature Scanning

Searching bytes for an AOB or wildcard pattern. For reflected properties and
ordinary runtime/native offsets, Signature Scanning and match locations remain
research/test tools only. A narrow exception permits current-invocation pattern
families to enumerate XeDecrypt, GObjects, and GWorld storage candidates only.
GNames, UObject decoder/layout, and reflection-bootstrap candidates must come
from bounded live semantic enumeration without a static AOB family. A match is
never authority by itself:
instruction decoding must derive the candidate, and bounded live registry/object
semantics must select exactly one candidate. Match order and historical RVAs are
never tie-breakers.

### XeDecrypt

The target's pointer-decryption family. Its routines, storage locations, key
sources, calling behavior, and usable extent must be discovered and validated
from current-invocation semantic evidence before they can participate in
bootstrap. A known prologue, RVA, key, or copied routine is only a test/debug
oracle.

### GNames

The target's live name registry. Bootstrap must discover enough of its storage,
layout, pointer recipes, counts, and chunk behavior to prove strong name
semantics before the one complete GNames Walk.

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

## Discovery stages and dependencies

The production capture is one deep live-capture module. Callers request a
capture; the implementation owns the dependency ordering, bounded probes,
accounting, and evidence construction.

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
bootstrap/GWorld exception; decoded targets still require exactly-one live
semantic validation.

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

Runtime probes are bounded and share the retained snapshots. They do not rescan
GNames or GObjects. Fields such as historical `OBJECT_ID` aliases that describe
core UObject/FName layout remain bootstrap facts; they are not ordinary runtime
offsets merely because consumers expose them.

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
  -> GWorld discovery
  -> reflection-layout discovery and declaration capture
  -> bounded runtime-offset discovery
  -> detached SDK index and generated artifacts
```

Some stages constrain one another and may use bounded candidate probes, but a
candidate is accepted only by current-invocation evidence with explicit
dependencies. If an encryption recipe, keyed argument, layout, or transport
capability cannot be established independently, the result is unsupported. The
Dumper must not pretend that a later reflection result bootstrapped its own walk
or silently call a static engine definition.

## Fail-closed outcomes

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
- multi-artifact generation validates everything before atomic replacement, so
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
this policy. Their observations may help design invariants and may verify a
completed discovery, but production capture cannot consume their values.

A temporary legacy implementation used during migration is not an exception.
It must not be a production fallback or release feature and must ultimately be
confined to structurally test-only code.

## Required tests

Every production detector and emitted authority-bearing field requires tests at
the module interface.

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

Fixtures make captured module `.text` encrypted or unreadable while preserving
writable semantic roots and any separately readable selected decrypt target.
Consumer discovery must not depend on Signature Scanning. If all required
decrypt targets are unreadable, bootstrap reports unsupported rather than using
an RVA or copied routine.

### Single-pass handoff and provenance

Tests prove one complete GNames Walk and one complete GObjects Walk, deny later
registry access, verify release-mode terminal accounting, reject build/capture
mismatches, and enforce the generated constant/provenance bijection.

Architecture-policy tests inspect production structure and configuration rather
than banning words repository-wide. Historical ADR text, diagnostics, and
explicitly test-only oracle fixtures remain legal.

## Contributor checklist

Before adding or changing an emitted constant, answer all of the following:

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
