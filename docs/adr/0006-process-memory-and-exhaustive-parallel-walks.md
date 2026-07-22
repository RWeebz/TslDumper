# Process memory and exhaustive parallel GNames/GObjects walks

**Status:** Superseded in part by ADR 0007, ADR 0008, and ADR 0009. Process
memory remains the default, the driver remains explicit, complete accounted
registry traversal and fail-closed ambiguity remain, and reusable absolute
pointers remain prohibited. ADR 0009 supersedes any reading of persisted build
profiles or previously resolved GNames/GObjects values as production authority
outside the current invocation. The historical text below is not current
authority where it conflicts with ADR 0009 or `docs/CONTEXT.md`.

**Date:** 2026-07-17

## Context

Runtime-layout recovery currently performs a flat Cartesian search across
GObjects item layouts, UObject name decoders, GNames inputs, chunk-table
offsets, and chunk sizes. The observed run evaluated 3,522,852 candidates over
roughly 24 minutes and issued about 11.88 million high-volume kernel-driver
requests. It then correctly rejected the result because 194,314 distinct
candidates shared the best live score of eight.

The progress percentage in that loop describes candidate enumeration only. It
does not describe a GObjects Walk or successful profile recovery. The current
pipeline also reports `Pipeline stage exited without completion` when the
ambiguity error returns without marking the stage failed. Together, these
messages make an exhaustive but rejected search look like a pipeline that
stopped unexpectedly near completion.

The search has two deeper limitations:

- it samples at most the first 512 candidate GObjects slots, reads at most 16
  UObject samples per item layout, and scores at most eight decoded names;
- it performs repeated live reads inside the candidate loop, even when many
  candidates share the same addresses and decoded inputs.

Parallelizing the current loop would not address its dominant cost. Every
clone of `DriverClient` shares one `Arc<Mutex<TcpStream>>`, so kernel-driver
requests remain serialized. It would also score candidates against memory
captured at different times and preserve the weak evidence that produced the
large tie.

For this Dumper, the target process can be read through normal Windows process
memory APIs. The reference implementation under `../reference/TslDumper`
uses `ReadProcessMemory`, walks all reported GNames, and visits every GObjects
slot. It is useful as behavioral compatibility evidence, but it hardcodes
build-specific layouts and decrypt operations and is outside this repository's
write boundary.

ADR 0005 requires self-derived build profiles, live joint validation, atomic
promotion, and fail-closed ambiguity handling. This decision retains those
requirements while changing the live-memory transport and the way exhaustive
validation work is organized.

## Decision

### 1. Progress and terminal outcomes are separate

Percentages are scoped to one pipeline stage and its declared units. A stage
may report 100% when all of those units have been visited even if its terminal
outcome is rejection.

Every measured stage reports:

- stage name and status;
- completed and total units;
- percentage;
- elapsed time and throughput;
- a terminal outcome such as `selected`, `completed`, `rejected_ambiguous`,
  `live_registry_changed`, or `failed`.

Pipeline success is a separate terminal event. The Dumper does not synthesize
one weighted percentage across stages whose eventual work sizes are unknown.
The main measured stages are:

1. runtime-layout candidate enumeration;
2. candidate pruning and local scoring;
3. complete GNames Walk;
4. finalist GObjects Walk;
5. Reflection Walking layout recovery;
6. SDK Snapshot capture;
7. artifact generation.

An error path explicitly fails its active `PipelineStage`; it must not rely on
the drop-time `exited without completion` diagnostic for expected rejection.

### 2. Normal process memory is the default Dumper transport

All live Dumper workflows use one shared memory-transport abstraction. The
default implementation attaches with the minimum Windows process rights
needed for querying and reading the target and uses `ReadProcessMemory`.

This applies to:

- `run` and `sdk-dump`;
- PE Dump capture;
- live build-profile acquisition and repair;
- Offset Workbench live recovery and probes;
- live signature evidence.

The kernel-driver TCP transport remains available through an explicit memory
transport selection. It is not an automatic mid-stage fallback. A stage never
mixes bytes from process-memory and kernel-driver transports. If the selected
transport cannot attach or read, that capture fails and the operator may
restart it with another transport.

The generated downstream `decrypt.rs` compatibility API remains driver-facing.
Changing the Dumper's internal transport does not authorize changes to the
downstream consumer or the read-only TslDumper reference.

### 3. Live reads and local checking have a hard boundary

Candidate workers do not perform kernel-driver requests and do not issue
uncontrolled process-memory reads. Live data is captured through bounded read
planning, deduplicated within a capture epoch, and then treated as immutable
input to local checks.

Recovery is staged as follows:

1. normalize and deduplicate semantically equivalent decoder candidates;
2. validate shared GNames roots, chunk tables, and structural facts once;
3. plan and capture each unique required address range;
4. reject structurally impossible candidates without heuristic tie-breaking;
5. score surviving candidates locally in parallel;
6. collapse observationally equivalent candidates into explicit equivalence
   classes;
7. perform exhaustive live validation for every semantically distinct
   finalist;
8. fresh-live-validate a unique winner before profile promotion.

There are no live reads in the inner candidate-scoring loop. Pruning must be
semantics-preserving: it may remove duplicates or candidates that violate a
required invariant, but it may not discard candidates merely because they are
unlike historical values.

### 4. GNames validation is a complete walk

The Dumper recovers and validates the GNames root, element count, chunk count,
chunk-table layout, and chunk size without importing TslDumper's hardcoded
values. Each finalist that depends on a distinct GNames interpretation must
complete a GNames Walk across every reported element.

The complete GNames Walk:

- accounts for every reported name ID;
- primes the name cache before parallel GObjects decoding;
- validates chunk boundaries and the recovered chunk size;
- produces a complete `NamesDump.txt` ordered by name ID;
- records empty, invalid, unreadable, undecodable, and accepted entries rather
  than silently dropping them.

### 5. Every finalist receives a complete GObjects Walk

Cheap and cached checks may reduce the candidate set, but they are not the
authority for profile promotion. Every semantically distinct finalist must
visit every reported GObjects slot and pass the complete relationship and SDK
Snapshot validation chain.

"All GObjects walked" means every slot is accounted for:

- a null slot is `visited_empty`;
- an invalid pointer is `invalid_pointer`;
- a failed non-null read is retried once and then recorded as `read_failed`;
- an object that cannot be decoded is `decode_failed`;
- a coherent decoded object is `accepted`.

No slot disappears from the accounting. Individual volatile objects do not by
themselves fail the capture, but final structural-coherence validation remains
mandatory before promotion.

The walk is exhaustive but streamed. It processes bounded windows rather than
retaining a separate raw allocation for every UObject. Each window captures
object bytes, decodes locally in parallel, and retains compact decoded fields.
The default processing window is 4,096 slots and is named
`walk_batch_slots`, avoiding confusion with `GNAMES_CHUNK_SIZE`.

ObjectsDump output remains ordered by GObjects slot, independent of worker
completion order.

### 6. Capture epochs prevent mixed live state

A complete GNames/GObjects capture is one epoch. The Dumper reads the relevant
roots, counts, and chunk-table identity before traversal and reads them again
after traversal.

If registry metadata changes, all work from that epoch is discarded and the
capture is retried once. If the second epoch also changes, recovery terminates
with `live_registry_changed`. Data from different epochs is never merged into
one SDK Snapshot or build profile.

### 7. Parallelism is bounded and deterministic

Read parallelism and compute parallelism have separate budgets:

- `ReadProcessMemory` uses at most
  `min(8, std::thread::available_parallelism())` concurrent reads by default;
- the kernel-driver fallback permits exactly one in-flight request and retains
  the existing 3,800-byte proven-safe batch-response budget;
- local candidate scoring and UObject decoding use Rayon over captured bytes;
- read-worker, compute-worker, and walk-window overrides are validated and
  bounded.

Parallel results are sorted by stable candidate identity, name ID, or GObjects
slot before selection, validation, and emission. Worker count and completion
order must not change the selected profile, diagnostics, or generated files.

### 8. Ambiguity remains fail-closed

If multiple semantically distinct finalists complete coherent GNames and
GObjects Walks, the Dumper rejects profile promotion. It emits an ambiguity
report containing each finalist, equivalence class, validation evidence, and
the unresolved distinctions.

The Dumper never selects a tied candidate by:

- thread completion order;
- candidate index or persisted match index;
- proximity to historical values;
- a TslDumper hardcoded constant;
- the first candidate to complete a walk.

This preserves ADR 0005's authority and atomic-promotion rules.

### 9. GNames layout and runtime addresses are explicit outputs

The immutable build profile and generated provenance record reusable GNames
facts:

- `gnames_global_rva`;
- `gnames_chunks_offset`;
- `gnames_chunk_size`;
- recovered element/chunk counts and their validation evidence.

Runtime diagnostics and provenance additionally record ASLR-bound values:

- `gnames_global_address` (`module_base + gnames_global_rva`);
- `gnames_root_pointer`;
- `gnames_chunks_pointer`.

Generated `address.rs` includes reusable constants and types shaped as:

```rust
pub const G_NAMES: u64 = /* recovered RVA */;
pub const GNAMES_CHUNKS_OFFSET: u64 = /* recovered offset */;
pub const GNAMES_CHUNK_SIZE: u32 = /* recovered size */;

pub const fn gnames_global_address(module_base: u64) -> u64 {
    module_base + G_NAMES
}

pub struct GNamesRuntimeAddresses {
    pub global_address: u64,
    pub root_pointer: u64,
    pub chunks_pointer: u64,
}
```

Absolute pointers are never emitted as reusable constants. They are populated
at runtime and recorded as evidence for the capture that observed them.
`NamesDump.txt` remains compatible with the TslDumper line format.

### 10. TslDumper is a read-only behavioral oracle

The implementation may follow these TslDumper behaviors:

- initialize resolved global structures once per stable capture epoch;
- walk every reported GNames element;
- visit every reported GObjects slot once per finalist walk;
- construct package/type output from that complete traversal;
- preserve compatible NamesDump and ObjectsDump ordering and presentation.

It must not copy TslDumper's build-specific object stride, object pointer
offset, GNames chunk size, decrypt constants, signatures, or direct-memory
implementation into recovered authority. Nothing under
`../reference/TslDumper` is modified.

## Acceptance criteria

The implementation is accepted only when:

- there are no live-memory reads in the inner candidate-scoring loop;
- captured address ranges are deduplicated within an epoch;
- complete traversal scales with GNames entries, GObjects slots, and finalists,
  rather than `candidate_count * GObjects`;
- default process-memory mode issues zero kernel-driver requests;
- driver fallback has one in-flight request and bounded batches;
- every GNames ID and GObjects slot is accounted for;
- changing worker counts produces byte-identical deterministic artifacts and
  the same recovery outcome;
- active stages never round an incomplete counter to a misleading terminal
  status, and a 100% stage always emits a separate outcome;
- registry changes cause one whole-epoch retry and never a mixed snapshot;
- ambiguity cannot promote a build profile;
- generated `address.rs`, the build profile, diagnostics, and provenance carry
  the GNames fields defined above;
- the same machine and game build show at least a 10x recovery-time reduction
  from the observed roughly 24-minute baseline.

Regression coverage includes deterministic fake-memory fixtures for complete
GNames and GObjects accounting, equivalence-class handling, ambiguity,
per-stage progress, epoch invalidation, transport selection, parallel worker
counts, and generated artifact fields. A captured live replay or equivalent
operator-run benchmark is required to verify the performance criterion and the
original ambiguity path.

## Considered options

- **Parallelize the current nested loop directly** -- rejected because the
  locked driver stream serializes I/O, repeated reads remain dominant, and
  workers would observe different live states.
- **Walk every GObject for every one of the millions of raw candidates** --
  rejected because exhaustive validation belongs after exact pruning and
  equivalence collapse, not before them.
- **Use bounded sampling as final authority** -- rejected because the required
  contract is a complete GNames Walk and complete GObjects Walk for every
  finalist.
- **Choose one of several coherent finalists deterministically** -- rejected
  because deterministic ordering is not validation authority.
- **Remove the kernel-driver transport** -- rejected because it remains a
  useful explicit fallback and is still part of downstream compatibility.
- **Automatically switch transports during a failed stage** -- rejected
  because it would mix capture semantics and complicate provenance.
- **Embed observed absolute GNames pointers in `address.rs`** -- rejected
  because ASLR and process lifetime make them stale; generated helpers expose
  the runtime shape instead.
- **Copy TslDumper constants and decrypt recipes** -- rejected because this
  violates self-derived profile authority and the read-only reference boundary.

## Consequences

- The dominant candidate-checking work becomes local and parallel instead of
  millions of serialized TCP round trips.
- Complete NamesDump and ObjectsDump outputs follow the reference traversal
  contract while retaining self-derived layouts.
- Exhaustive finalist validation costs more than bounded sampling, but staged
  pruning, process-memory reads, and bounded parallelism make that cost
  deliberate and observable.
- Process-memory attach permissions become a normal startup concern; operators
  retain an explicit driver fallback.
- Snapshot consistency is stronger than the reference implementation because
  mixed epochs are detected and discarded.
- Diagnostics distinguish enumeration completion, rejection, and pipeline
  failure instead of conflating them.
- Build profiles and consumer artifacts gain explicit GNames layout metadata
  without persisting stale live pointers as constants.

## Supersedes and compatibility

- Extends ADR 0005's self-derived, live-validated, fail-closed recovery model;
  it does not weaken profile authority or atomic promotion.
- Refines ADR 0002's GObjects-based reference workflow by requiring complete
  GNames/GObjects accounting and deterministic bounded parallelism.
- Preserves ADR 0003's single canonical SDK Snapshot and ADR 0004's C++ SDK
  primary-output behavior.
- Supersedes the assumption that Dumper live workflows must use the kernel
  driver by default. It does not change the downstream generated driver's
  compatibility facade.
- Preserves the rule that this repository never writes to the downstream
  consumer or `../reference/TslDumper`.

## Implementation status

Implemented in the Dumper workspace on 2026-07-17. Live workflows default to
bounded `ReadProcessMemory`, the driver is an explicit single-flight fallback,
candidate and SDK scoring consume frozen planned reads, and finalist GNames and
GObjects captures are exhaustive, epoch-checked, deterministic, and
fail-closed. GObjects item-layout discovery uses a bounded pointer-only scan
across the reported registry rather than treating the first 512 slots as
authority; class and outer target membership is deferred to each finalist's
complete relationship walk.

Every automatic recovery writes
`build-profiles/<version>-<module-fingerprint>-recovery-benchmark.json`. The
report records elapsed recovery plus fresh-live validation time, the observed
1,440-second baseline, the 144-second 10x threshold, calculated speedup, and a
`meets_required_speedup` result. This repository's deterministic fixtures
exercise the algorithm and byte-identical one/four-worker output; the
machine-and-game-specific performance criterion is verified only by an
operator's automatic-recovery report for that build. No live target was
available during repository-only verification, so no machine-specific timing
result is asserted here.
