# Runtime semantic authority for bootstrap and generated offsets

**Status:** Accepted; runtime ordering and the one-attachment boundary are
superseded by ADR 0013. The closed authority model remains accepted.

**Date:** 2026-07-19

## Context

ADR 0008 restored a small TslDumper-shaped product, one complete GNames Walk,
one complete GObjects Walk, exact SDK selectors, deterministic package output,
and atomic fail-closed generation. It also authorized a one-build-at-a-time
engine definition, production AOB locators for XeDecrypt, GNames, and GObjects,
build-bound bootstrap values in an SDK index, accepted numeric offsets in the
selection manifest, and emission of verified static provenance.

That static authority does not survive address movement, encrypted or unreadable
module code, or layout changes. A unique byte-pattern match proves only that a
pattern matched. A build identity proves only which image was observed. A
manually verified or previously accepted number proves neither its present
meaning nor the semantic identity of the field at that number.

Most generated Property Offsets already have a stronger authority: exact live
GObjects reflection. GWorld is already found from post-walk semantics. Other
consumer offsets and core bootstrap/layout facts still mix AOB, manual,
current-build source definitions, and historical values with those stronger
sources.

There is also an unavoidable circular dependency. A valid GObjects Walk requires
XeDecrypt, GNames, GObjects storage, FName/core UObject layout, and reflection
layout facts that cannot be learned from the reflection graph before the walk
exists. Calling those facts “reflection-derived” would conceal rather than solve
the bootstrap problem.

The architecture therefore needs a closed authority model that separates an
independent bootstrap from exact reflection and post-walk runtime discovery,
records why every value was selected, and emits nothing when present semantics
do not identify one value.

## Decision

### 1. Production authority is closed

A production capture or generated constant may derive only from:

1. **current-invocation Bootstrap Semantic Discovery**;
2. **exact current-invocation GObjects Reflection**; or
3. **current-invocation Runtime Semantic Discovery**.

Checked arithmetic composition of values from these sources remains a derivation
from those sources. It does not create another authority class.

The following are validation or diagnostic metadata at most and may not
generate, rank, select, disambiguate, or fill a candidate:

- persisted RVAs, addresses, layouts, keys, transforms, and resolved offsets;
- AOB/signature patterns, match locations, uniqueness, or match ordering;
- numeric current-build layouts embedded in Rust or configuration;
- manual, accepted, reviewed, or build-verified offsets;
- exact build identity without semantic discovery evidence;
- historical profiles, reference values, old SDK indexes, old generated output,
  or another build's result;
- proximity or equality to a known current value;
- results supplied by Cheat Engine, Ghidra, or another research instrument.

There is no silent or operator-enabled production fallback to any prohibited
source. Comments, manifests, profiles, and `src/engine.rs` cannot create a static
exception by relabeling a number as evidence, a default, or a definition.

### 2. Bootstrap is independent semantic discovery

Bootstrap Semantic Discovery occurs before GObjects Reflection and proves the
facts required to reach and interpret the live registries and reflection graph.
Its dependency order is:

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
```

Bootstrap may enumerate candidates from PE structure, readable writable storage,
memory-region capabilities, decoded control-flow structure, registry metadata,
and live object/name graph invariants. It may not enumerate or choose candidates
from persisted code locations or byte signatures.

The selected decrypt routine itself must be readable through the chosen Memory
Transport. Capturing the module's executable `.text` section is not required. If
no selected target can be read or safely validated, bootstrap is unsupported
and fails closed; an RVA or copied routine is not substituted.

The GNames discovery must prove strong name anchors and coherent metadata before
the complete GNames Walk. The GObjects/core UObject discovery must prove, across
sufficient samples, bounded counts, canonical storage, item layout,
slot/internal-index agreement, valid FName resolution, metaclass closure, and
acyclic outer chains. Reflection-layout discovery must prove graph and property
invariants before declarations are treated as reflection authority.

Any encrypted field transform, decoder program, or keyed invocation argument
must itself have current-invocation derivation and evidence. Moving an existing
numeric recipe to a new module does not satisfy this decision.

### 3. Reflection authority means exact declaration identity

A Property Offset is authoritative only when the current capture contains
exactly one matching declaration by package, directly declaring owner kind and
name, and reflected property name. Inheritance and numeric equality are not
implicit fallbacks. Inline-struct paths may compose offsets only across exact,
value-inline declarations; pointer, UObject, TArray, collection, and indexed
boundaries remain explicit.

Duplicate declaration identities are preserved. More than one exact match is an
ambiguous outcome, even when every match has the same numeric offset.

A closed, typed Semantic Alias may be used for renamed or obfuscated declarations
when it identifies candidates through owner, type, size, flags, neighborhood,
and a current-invocation runtime invariant. It must resolve exactly once. The
Offset Manifest stores the semantic selector, never the resolved number.

Numeric coincidence is not authority. In particular, `GAME_INSTANCE`,
`LOCAL_PLAYER`, and `PLAYER_CONTROLLER` remain Runtime Semantic Discovery unless
a future live capture and controlled Semantic Alias prove a unique reflected
declaration. `COMPONENT_VELOCITY` requires temporal semantics even if an old
number coincides with a reflected vector.

### 4. Native offsets use bounded post-walk semantics

Runtime Semantic Discovery consumes retained GNames/GObjects snapshots, exact
class identities, captured declarations, live memory, and the selected World.
It does not rescan either registry. Each detector uses bounded ranges, multiple
independent objects or epochs where its invariant requires them, and
exactly-one-candidate acceptance.

This discovery class covers native consumer facts including actor arrays,
World/GameInstance/LocalPlayer/PlayerController ownership, component transforms
and translation, temporal velocity, skeletal transform storage, and trajectory
configuration. Their exact detector invariants belong behind the runtime
discovery module's small interface and are exercised through that interface.

`OBJECT_ID`, `OBJECT_ID_2`, and similarly exposed FName/UObject layout facts are
bootstrap facts rather than ordinary runtime offsets. They are emitted only if
accepted bootstrap evidence proves their current semantic meaning.

GWorld is Runtime Semantic Discovery over the retained object snapshot. Its
selected absolute live World pointer remains invocation-only; reusable output
contains only an admissible relative/storage result and typed evidence.

### 5. Discovery is fail-closed and omission is explicit

Every detector reports a typed status equivalent to `unique`, `missing`,
`ambiguous`, `unsupported`, or `read_failed`, with candidate accounting.

An accepted result requires:

- `unique` status;
- exactly one accepted candidate;
- a present value of the variant's allowed type;
- nonempty semantic anchors;
- nonempty validation evidence; and
- build identity and capture ID matching the root capture.

Every non-unique outcome has no selected value. Duplicate numbers, deterministic
ordering, historical agreement, and operator review cannot break an ambiguity.

Bootstrap facts required for registry or reflection capture fail the capture
with actionable diagnostics. Optional runtime discoveries remain typed
omissions and their constants are not emitted. If a downstream-required alias
is omitted, full offset generation fails without replacing the current artifact.
No unresolved value inherits zero, a default, a previous output, or historical
evidence.

A value that is semantically valid at numeric zero is allowed where its typed
variant permits zero. Validation is variant-specific; omission is not a blanket
nonzero rule.

### 6. Every emitted value has machine-readable provenance

The detached SDK index and generated offset catalog use a versioned, closed,
machine-readable evidence schema. Serializable evidence rejects unknown fields.
Every emitted constant records at least:

- output name and typed value;
- discovery kind (`bootstrap_semantic`, `gobjects_reflection`, or
  `runtime_semantic`);
- build identity and capture ID;
- status and examined/viable/accepted candidate counts;
- semantic anchors;
- validation predicates and sample results;
- dependencies on earlier discoveries; and
- an exact declaration path or typed discovery-specific evidence.

Omissions record status and diagnostics without a selected value. Old schemas
that lack semantic evidence cannot be relabeled or silently upgraded. A
persisted index can drive offline generation only when every relied-on record is
admissible and bound to the same root build and capture.

Generated constants and generated provenance have an exact name/value
bijection. Human-readable comments are rendered from the typed kind using only:

- `Bootstrap semantic discovery:`
- `GObjects reflection:`
- `Runtime semantic discovery:`

Free-form comments and evidence strings are not authority. Generated values are
outputs and are never discovery inputs for a later capture.

### 7. Known values are test/debug oracles only

Known RVAs, offsets, layouts, keys, transforms, signatures, and reference-project
values may be retained only in structurally test-only fixtures or debug tooling.
They are compared after semantic selection. They cannot be read before
selection, included in candidate generation, used to rank candidates, resolve a
tie, alter status, or fill an omission.

Cheat Engine and Ghidra remain read-only research and independent verification
tools. Their observations can inform detector design and validate an already
selected result, but production discovery never consumes them.

A legacy static pipeline may exist temporarily while vertical slices are being
developed, but it is not a production fallback or release feature. Final
cutover removes it from production and confines known values to test/debug
oracles.

### 8. Tests prove semantic authority

Each discovery module is tested through its interface with:

- zero, unique, and multiple viable candidates;
- ambiguity producing no value;
- relocation of module bases, global storage, registry layouts, item strides,
  object fields, and native fields while semantic relationships stay intact;
- mutation of known oracle values without changing selection;
- encrypted or unreadable captured `.text` without consumer AOB dependence;
- explicit unsupported behavior when required selected code is unreadable;
- deterministic output across worker counts and candidate ordering;
- exactly one complete GNames Walk and GObjects Walk with later registry access
  denied;
- build/capture mismatch and incomplete-evidence rejection; and
- exact generated constant/provenance bijection.

A structural architecture-policy test rejects prohibited production declarations
and configuration shapes while excluding structurally test-only subtrees. It is
not a repository-wide banned-word scan: this ADR, historical ADR text,
diagnostics, and explicit oracle fixtures must remain readable and legal.

## Supersession and preservation

This ADR supersedes ADR 0008 where ADR 0008 authorizes:

- production executable-section AOB locators or their resolved match locations;
- a one-build numeric engine definition as bootstrap authority;
- narrow “verified bootstrap evidence” whose authority is a matched build plus a
  resolved static/AOB value;
- accepted numeric offsets or acceptance metadata as a generation gate;
- emitting build-matched static bootstrap values through the Offset Generator;
- manual/AOB/build-verified or silently preserved numeric provenance.

This ADR preserves ADR 0008's:

- public `run`, `sdk-dump`, and `offset-generator` command surface;
- one complete GNames Walk and one complete GObjects Walk;
- retained-snapshot handoff and prohibition on registry rescans;
- process-memory default and explicit driver Memory Transport;
- TslDumper-compatible package and text-dump output shape;
- SDK-index handoff rather than parsing C++ headers;
- exact directly declaring reflection selectors and inline-only path rules;
- stable consumer aliases;
- deterministic rendering; and
- fail-closed, atomic artifact replacement.

ADR 0009 also supersedes remaining production-static authority in earlier ADRs,
including ADR 0001's manual/native Signature Review authority; ADR 0003's
persisted verified index, bootstrap/native signature, manual, and reference
fallback authority; ADR 0005's fingerprint-selected recovered profile,
AOB/native-signature, and resolved-profile authority; ADR 0006's reusable
profile values where they can be mistaken for authority independent of their
current invocation; and ADR 0007's exact manually maintained Bootstrap Profile.
Their historical text and other preserved decisions remain decision history.

`docs/CONTEXT.md` is the normative contributor guide for this decision.

## Considered options

- **Keep unique current-build AOBs only for bootstrap** — rejected because a
  unique byte match identifies code shape, not the semantic registry or layout,
  and still fails when executable code moves or cannot be captured.
- **Allow manually verified layouts behind build identity checks** — rejected
  because build matching detects staleness but does not prove present semantics
  or make future-build operation self-derived.
- **Rank semantic candidates by known current values** — rejected because the
  known number becomes disguised selection authority and masks ambiguity.
- **Treat every old consumer number as a reflected field at the same offset** —
  rejected because numeric equality does not establish owner/property identity
  or runtime meaning.
- **Fallback to the prior output when discovery is missing** — rejected because
  preserving a file for filesystem safety is not permission to present stale
  values as current.
- **Require every fact to come from GObjects Reflection** — rejected because the
  registry, decryptor, UObject identity, and reflection layout are prerequisites
  of the walk and create a circular dependency.
- **Ban prohibited words repository-wide** — rejected because historical ADRs,
  diagnostics, and test/debug oracles must describe and test the rejected paths.

## Consequences

- A future build can move globals and object fields without requiring source or
  manifest numeric edits when its semantic structure remains supported.
- Production startup becomes more demanding: decrypt, GNames, GObjects/UObject,
  and reflection-layout discovery must all pass live semantic gates before the
  existing static engine definition can be retired.
- Unsupported encryption, layouts, memory-transport capabilities, or gameplay
  state produce explicit diagnostics and omissions instead of plausible stale
  constants.
- The SDK index and generated artifacts become larger but auditable because they
  carry typed evidence, candidate accounting, and invocation identity.
- Offline schema-2 indexes and current generated values cannot be promoted into
  the new evidence model; a new live semantic capture is required.
- Runtime probes remain local to the deep `LiveRuntimeCapture` operation and
  reuse snapshots retained by `LiveCapture`, preserving the single-pass
  traversal contract across the SDK-first reattachment seam.
- Architecture enforcement cannot pass repository-wide until the legacy
  production path and prohibited manifest fields are removed. This ADR governs
  that migration immediately: new code may not add another static authority or
  fallback while cutover is incomplete.

## Acceptance criteria

The decision is implemented only when:

- production generation recognizes exactly the three allowed authority kinds;
- no production AOB locator, static current-build engine layout, persisted
  profile value, accepted number, or known-value ranking can produce an emitted
  value;
- bootstrap discovers and validates its required facts independently of
  GObjects Reflection;
- runtime discoveries use retained snapshots, bounded probes, exact class
  identity, and exactly-one-candidate acceptance;
- every non-unique result contains no value and cannot inherit an old value;
- every emitted constant has matching typed machine-readable provenance;
- old or mismatched evidence schemas are rejected rather than upgraded;
- relocation and ambiguity fixtures cover every detector and authority-bearing
  field;
- captured module `.text` can be unavailable without reintroducing Signature
  Scanning authority, subject to readable selected decrypt targets;
- known numbers are confined to post-discovery test/debug oracles;
- tests prove exactly one complete GNames and GObjects traversal; and
- a future live build can run without editing source constants, or fails with an
  actionable unsupported-discovery result and no stale output.

## Implementation boundary

This ADR records the approved production contract and governs new work now. The
semantic bootstrap and runtime-discovery implementations, schema migration,
generator changes, generated-artifact migration, and architecture-policy test
are subsequent vertical slices. Until atomic production cutover, existing static
code is legacy implementation debt, not authority endorsed for new behavior.
