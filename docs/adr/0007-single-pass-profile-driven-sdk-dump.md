# Single-pass, profile-driven SDK dump

**Status:** Superseded in part by ADR 0008, ADR 0009, and ADR 0013. The
single-pass traversal and explicit memory-transport decisions remain accepted.
ADR 0013 supersedes the one-attachment runtime boundary with an SDK-first
detach/reattach seam. ADR 0009 supersedes exact manually maintained Bootstrap
Profiles, numeric current-build layouts, and all other static production
authority; bootstrap must instead be proved by current-invocation semantic
evidence. The historical text below is not current authority where it conflicts
with ADR 0009 or
`docs/CONTEXT.md`.

**Date:** 2026-07-17

## Accepted operational baseline

This ADR is the **Operational SDK Baseline** for Dumper: a capture performs one
complete GNames Walk and one complete GObjects Walk, retains both results for
reflection and rendering, uses an explicit Memory Transport, and produces
deterministic TslDumper-compatible SDK artifacts without rescanning either
registry. This behavioral contract remains accepted.

The baseline is not permission to restore this ADR's historical Bootstrap
Profiles or to treat TslDumper patterns, known layouts, keys, RVAs, prior SDK
indexes, or generated values as production authority. ADR 0009, ADR 0010,
ADR 0011, ADR 0012, and `docs/CONTEXT.md` govern how current-invocation evidence
must discover and validate every value consumed by the baseline.

The historical operational boundary was one deep `LiveCapture` module. Its
public interface accepted an attached Memory Reader, captured module, validated
Pattern Catalog, and Capture Request, and returned one detached Capture Result.
The caller could not sequence bootstrap, registry, reflection, or runtime stages
independently. `LiveCapture` owned their ordering and retained handoffs, which
made the one-walk contract enforceable instead of conventional. Attachment,
catalog parsing, and artifact writes remained outside this module as adapters.

Historically, `LiveCapture` also owned live GWorld resolution and bounded
World/Level/Actor and component traversal for Runtime Semantic Discovery. ADR
0013 moves those operations into `LiveRuntimeCapture` after the durable SDK
boundary. The detached Offset Generator still performs no process attachment.
It derives Property Offsets from the SDK and consumes captured Runtime Discovery
records for Native Offsets, failing when a required record is absent.

Each production capture attempts every supported runtime detector once. Optional
missing or ambiguous discoveries are retained as typed omissions and do not
discard a valid SDK Snapshot. Full offset generation is stricter: every result
required by its selection manifest must be accepted, or no complete generated
catalog is emitted.

## Context

The normal SDK Dump path has grown into an automatic recovery and validation
system. A run can enumerate a Cartesian product of GNames and GObjects layout
candidates, perform complete walks for finalists, capture an SDK Snapshot more
than once, and then repeat parts of that work during fresh-live validation and
rendering.

In an observed driver-backed run, the repeated log entries for changing GNames
chunk-size candidates made normal operation appear stuck. The work was not a
deadlock: it was exhaustive runtime-layout recovery executing in the critical
path. This behavior has moved the Dumper away from the reference
`../reference/TslDumper` workflow and makes the common operation expensive and
difficult to reason about.

The primary objective is a simple C++ SDK dump. Build-specific discovery is a
different concern and will be designed as a separate Offset Generator. The
read-only TslDumper implementation is the behavioral reference for SDK output,
but its old build-specific constants are not evidence that those values are
correct for the current game build.

## Decision

### 1. Normal runtime is one linear pipeline

`run` executes this pipeline exactly once per invocation:

```text
attach
  -> load the exact SDK Bootstrap Profile
  -> initialize engine globals
  -> dump GNames once
  -> walk GObjects once
  -> render packages
```

`sdk-dump` is an alias for `run`; it does not own a second capture path.

"Once" has the following concrete meaning:

- every reported GNames ID is visited once and its result is retained in the
  name cache used by the rest of the run;
- every reported GObjects slot is visited once and contributes at most one
  entry to a reusable, compact object snapshot and package grouping;
- rendering consumes those retained results and cannot rescan either global
  registry, rebuild the object snapshot, or invoke a validation capture;
- rendering may perform targeted reflection-field reads from objects already
  found by the GObjects Walk when their full data was not retained.

The normal path has no candidate enumeration, automatic recovery, finalist
selection, profile promotion, fresh-live validation, capture epoch retry, or
post-capture validation stage.

### 2. Profiles are exact and manually maintained

Build-specific prerequisites live in a compact, versioned profile under:

```text
engine-profiles/<game-version>.toml
```

An explicit profile override is supported. A profile contains only the facts
needed to initialize and render the SDK:

- profile schema and game version;
- expected PE timestamp and image size;
- GNames and GObjects RVAs and runtime layouts;
- the XeDecrypt extraction and execution recipe;
- encrypted UObject field transforms and UObject layout;
- the UE reflection layout used by the renderer.

The target module's PE timestamp and image size are checked without requiring
a PE Dump. A missing, incomplete, malformed, or mismatched profile fails before
traversal with an actionable error. The Dumper does not guess missing values,
fall back to historical references, start Signature Scanning, or automatically
switch to another profile.

Initialization may perform bounded fail-fast checks needed to establish that
configured addresses, counts, and pointers are readable and structurally
usable. These checks are not a candidate search or a separate validation
stage.

The initial v2607 profile may contain only the fields verified from current
evidence. Unknown current UObject and reflection-layout fields remain
explicitly incomplete, and a live SDK Dump is expected to refuse to start
until an operator fills them in. Old TslDumper layout values must not be
silently labeled as current values.

### 3. Memory transport is explicit

Normal Windows process memory is the default transport. The kernel-driver
transport remains available through `--memory-transport driver`. A run never
changes transports automatically, and both transports implement the same
single-pass pipeline.

### 4. PE Dump and machine-readable output are optional

Normal SDK generation does not reconstruct or write a PE Dump. `--dump-pe`
enables that artifact explicitly and does not enable Signature Scanning or
profile recovery.

The default output follows the reference layout:

```text
<output>/
  NamesDump.txt
  ObjectsDump.txt
  DUMP/
    <Package>_classes.h
    <Package>_struct.h
```

Package headers should mimic TslDumper wherever practical, including ordering,
declarations, enums, functions, Property Padding, and text-dump presentation.
A machine-readable `sdk-index.json` is emitted only when explicitly requested;
it is not a completion gate for normal SDK generation.

### 5. Traversal errors are reported without restarting the walk

Failure to attach, load the profile, initialize XeDecrypt, or initialize either
global registry stops the command.

During the GNames and GObjects traversals, null, unreadable, invalid, or
undecodable entries are skipped and counted. A reflection or package metadata
failure warns and omits the affected declaration rather than failing an
otherwise usable SDK. The terminal summary reports these counts so partial
output is visible to the operator. The Dumper does not repeat a complete walk
to validate or repair such entries.

### 6. Discovery tooling is outside normal SDK generation

The exhaustive recovery, finalist, promotion, and validation pipeline is
removed from the compiled application together with its CLI options and tests
that assert the retired behavior. It is not retained as a hidden fallback.

Independent Signature Review and signature-making tools may remain, but normal
`run` does not load or execute their signatures, candidate queues, validation
evidence, `pipeline.toml`, `reference.toml`, or Offset Workbench state.

The Offset Generator is deferred. Its discovery methods, review workflow,
profile-writing authority, and generated consumer offsets require a separate
design discussion and ADR. This decision does not authorize writes to the
downstream `external` project or the read-only TslDumper reference.

## Considered options

- **Keep automatic recovery but optimize or parallelize it** -- rejected
  because normal SDK generation should consume one known profile rather than
  discover a profile.
- **Bypass recovery while keeping the entire pipeline compiled** -- rejected
  because hidden fallbacks and stale CLI surfaces preserve the complexity and
  make the runtime contract ambiguous.
- **Copy TslDumper's hardcoded layouts into the current profile** -- rejected
  because the reference targets an older build and is a behavioral oracle, not
  current numeric authority.
- **Run Signature Scanning when a profile is missing** -- rejected because
  discovery belongs to the future Offset Generator and must be explicit.
- **Repeat registry walks for validation or rendering** -- rejected because it
  violates the single-pass contract and was the source of duplicated work.
- **Always create a PE Dump and SDK index** -- rejected because neither is
  required to render the reference-compatible C++ SDK.

## Consequences

- Normal work is proportional to one GNames traversal, one GObjects traversal,
  and package rendering instead of the number of recovery candidates and
  finalists.
- Runtime behavior and progress become predictable and close to TslDumper's
  SDK-generation shape.
- Each supported game build requires an operator-maintained, exact profile.
  Unknown builds fail clearly instead of attempting automatic recovery.
- The first refactored v2607 build may not complete a live SDK Dump until its
  missing UObject and reflection-layout fields are supplied.
- Volatile or unreadable individual entries may make an SDK incomplete; their
  counts and warnings replace whole-capture retry and validation.
- The C++ SDK and text dumps remain the default product. Persisted SDK indexes,
  PE Dumps, profile discovery evidence, and consumer offset generation are
  optional or separate workflows.

## Supersedes and compatibility

- Supersedes ADR 0003 where it requires a persisted SDK index or validation
  workflow in normal `run`. Exact SDK identity remains useful to explicit
  audit tooling.
- Supersedes ADR 0004 where it makes the machine-readable SDK index a mandatory
  automatic output. Its C++ SDK primary-output decision remains accepted.
- Supersedes ADR 0005's self-derived automatic profile recovery, atomic
  promotion, normal-run validation, and Offset Workbench integration. The
  future Offset Generator is intentionally undecided by this ADR.
- Supersedes ADR 0006's candidate/finalist walks, capture epochs, exhaustive
  validation, ambiguity handling, and recovery benchmarks. It preserves normal
  process memory as the default, the driver as an explicit alternative, and
  complete single GNames and GObjects traversals.
- Preserves ADR 0002's TslDumper-compatible C++ rendering and package-output
  decisions, as modified here to use the one linear capture path.
- Preserves the repository boundary: neither `../external` nor
  `../reference/TslDumper` is modified.

## Acceptance criteria

- Instrumented memory tests prove one visit per reported GNames ID and one
  visit per reported GObjects slot in a successful command.
- Rendering tests prove that package emission does not initiate another global
  traversal or SDK capture.
- Missing and fingerprint-mismatched profiles fail before traversal and list
  the exact corrective action or missing fields.
- Normal `run` performs no Signature Scanning or recovery-candidate work.
- Default output contains the two text dumps and package-organized C++ headers;
  PE Dump and SDK JSON output occur only when explicitly requested.
- Process and driver transports produce the same deterministic artifacts for
  the same frozen-memory fixture.

## Implementation boundary

This ADR records the accepted architecture. Implementation and removal of the
superseded runtime are subsequent code changes.
