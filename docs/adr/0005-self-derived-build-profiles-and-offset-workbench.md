# Self-derived build profiles and Offset Workbench

**Status:** Superseded by ADR 0007, ADR 0008, and ADR 0009. Automatic profile
recovery, promotion, validation, and Offset Workbench are retired. ADR 0009
also supersedes fingerprint-selected resolved profiles, production AOB/native
signature authority, and persisted resolved bootstrap values; only
current-invocation semantic bootstrap, exact reflection, and runtime semantic
discovery may emit values. The historical text below is not current authority
where it conflicts with ADR 0009 or `docs/CONTEXT.md`.

**Date:** 2026-07-16

## Context

The Dumper can already capture an SDK Snapshot through a GObjects Walk and
render the C++ SDK, but several prerequisites and downstream consumer offsets
still depend on version-specific values, historical references, or assumptions
that are difficult to verify after a game update.

The intended workflow is that a new PE Dump and a live game process are enough
to recover the required globals, transformations, layouts, SDK-backed offsets,
and Rust consumer artifacts. An operator must not have to supply a new numeric
offset or a hand-authored AOB for every build.

The existing DecryptCIndex model also assumes two compile-time alternatives and
selects one through `active_variant`. Reverse-engineered examples contradict
that model: both bit-mixing formulas execute in the same routine, read adjacent
32-bit words, and are combined into a 64-bit value. Their semantic meaning
cannot be established from the isolated pseudocode alone.

The `external` project is a downstream consumer and a compatibility reference.
It is outside the write scope of this work. All implementation, configuration,
work queues, generated previews, and documentation remain inside the Dumper
workspace.

## Decision

### 1. Scope and output boundary

The Dumper owns discovery, validation, SDK traversal, offset resolution, and
artifact generation. It never edits the downstream `external` directory.

ADR 0004 remains in force: normal `run` and `sdk-dump` workflows automatically
produce the C++ SDK and machine-readable SDK index. Offset Workbench Rust
artifacts are a separate explicit workflow and do not restore the deprecated
`--gen-rust` or `--gen-toml` behavior to normal SDK capture.

Generated consumer artifacts are first written as previews under a
build-fingerprinted Dumper output directory:

- `address.rs`
- `decrypt.rs`
- `provenance.json`

Installing or copying those artifacts into another project is an explicit
operator action. The Dumper does not generate a large `traversal.rs` accessor
surface.

### 2. Self-derived build profiles

Discovery produces an immutable profile identified by the PE/module
fingerprint and game version. A profile contains the resolved build-specific
facts needed by the capabilities it supports, including:

- GNames and its runtime layout;
- GObjects globals and item layout;
- XeDecrypt location, key data, and validated execution recipe;
- encrypted UObject field transformations;
- UE internal layouts required for a GObjects Walk and SDK Snapshot capture;
- optional GWorld discovery;
- optional DecryptCIndex export recipes;
- provenance, validation evidence, and structural fingerprints.

Normal operation first tries an exact fingerprinted profile. An unseen build,
or a profile that fails validation, automatically enters recovery. Recovery
derives candidates from the PE Dump, validates them against the live process,
and promotes the complete result atomically. A partial or mixed profile is
never promoted.

The core SDK-capture validation chain is:

```text
XeDecrypt
  -> GNames
  -> GObjects
  -> encrypted UObject fields and UE layouts
  -> GObjects Walk
  -> SDK Snapshot
```

GWorld, Health Decryption, and DecryptCIndex consumer exports are independent
capabilities requested only by outputs that need them. Their absence must not
make an otherwise valid SDK Snapshot or C++ SDK fail.

Offline analysis may generate and rank candidates, but live validation is
required before a recovered profile is promoted for runtime use.

### 3. Signature and AOB policy

AOB matching is a candidate locator, not authority by itself.

The Dumper generates its own build-specific AOBs from decoded instruction
sequences. Generated patterns:

- start and end on instruction boundaries;
- wildcard changing immediates, addresses, and displacements;
- expand by complete instructions until sufficiently discriminating;
- are rescanned against the complete `.text` section;
- retain every candidate and its evidence.

No bootstrap fact is selected by a persisted match index. If an AOB has
multiple matches, semantic decoding and live probes must identify the valid
candidate. Cross-version replay is quality evidence for a structural locator,
not permission to reuse an old resolved value.

Cheat Engine and Ghidra are research instruments for understanding and
developing extractors. They are not production dependencies of SDK capture,
profile recovery, Offset Workbench resolution, or artifact generation.

### 4. Atomic live probing

Runtime probing is mandatory for bootstrap recovery and for pointer or
decryption steps in consumer traversal recipes.

Validation uses multiple samples and checks relationships rather than isolated
non-zero values. Examples include:

- XeDecrypt output must yield canonical and usable pointers;
- GNames candidates must resolve plausible stable names;
- GObjects count, storage, and object pointers must agree;
- UObject class, outer, and name transformations must support coherent object
  relationships;
- the recovered layout must complete Reflection Walking and SDK Snapshot
  capture.

A candidate that passes one local check but fails the joint chain remains
unresolved. Structural similarity to an older build is repair evidence only
and never an automatic replacement.

### 5. Persistent configuration and resolved state

The target architecture uses a root `config.json` as the persistent Offset
Workbench manifest. It stores:

- schema version and stable entry IDs;
- output aliases and groups;
- exact SDK selectors;
- typed traversal recipes;
- per-step dereference and decryption operations;
- validation policies and sample requirements;
- required versus optional output rules;
- output-template settings;
- migration metadata.

`config.json` does not store per-build resolved numeric values. Resolved values
and validation evidence belong to immutable fingerprinted profiles and
generated provenance.

`pipeline.toml` is reduced to generic bootstrap structure and policy. Numeric
UE layout values that vary by build move into the resolved build profile.

`reference.toml` is not a production resolution authority or fallback. It may
remain as historical test and comparison evidence while migration is in
progress, but a new build must not require adding values to it.

Configuration loading is versioned and validates:

- stable-ID uniqueness;
- alias uniqueness;
- selector and path shapes;
- dependency cycles;
- incompatible traversal operations;
- supported schema migrations.

### 6. Offset Workbench TUI

The existing audit workflow evolves into one Offset Workbench with two closely
related views:

- Catalog Audit for curated aliases and resolution status;
- SDK Explorer for searching and traversing the complete SDK Snapshot.

SDK Explorer searches by package, declaring owner, property or aggregate name,
type, size, and offset. Navigation behaves like traversing a class or struct:

- inline structs accumulate offsets;
- pointer, UObject, TArray, and indexed transitions create explicit boundaries;
- inheritance is visible for navigation;
- the saved SDK selector records the directly declaring owner;
- ambiguous names are never silently resolved by fuzzy owner matching.

Imported C++ or Rust constants are evidence and search input, not authority.
The operator can paste a reference live in the TUI, inspect SDK candidates,
probe the running game, and stage a change. No edit is written immediately.

The TUI is used for onboarding, ambiguity, and repair. Normal generation is
automatic when all recipes resolve. Work is persisted in:

```text
output/offset-workbench/vVERSION-onboarding.json
output/offset-workbench/vVERSION-ambiguity.json
output/offset-workbench/vVERSION-repair.json
```

These files are fingerprint- and revision-bound resumable work queues. They
store evidence and staged decisions, not resolved authority. Only an explicit
review-and-apply action updates `config.json`.

An apply operation requires:

- a unique SDK resolution for SDK-backed steps;
- successful live probes for pointer and decrypt steps;
- explicit old-versus-new review;
- a matching build fingerprint and configuration revision.

A purely inline SDK path may be applied without a live probe when every offset
is authoritative in the verified SDK Snapshot.

### 7. Typed traversal recipes

Traversal paths are stored as typed operations rather than printable strings.
Supported step semantics include:

- inline offset accumulation;
- plain pointer dereference;
- XeDecrypt pointer dereference;
- TArray or indexed access;
- computed offset composition.

The human-readable renderer uses `*` for a dereference and shows XeDecrypt at
the step where it is required, for example:

```text
XeDecrypt(*(Module + GWorld))
*(GWorld + GameInstance)
*(*(GameInstance + LocalPlayers) + 0 * sizeof(pointer))
```

The renderer is explanatory; the typed operations are authoritative.

Every generated offset includes:

- its stable consumer alias;
- package and directly declaring class/struct path when SDK-backed;
- the declaration path used to derive the numeric offset;
- the runtime traversal path when one is declared;
- source, fingerprint, and validation provenance.

Required unresolved offsets fail that explicit consumer export. Optional
unresolved offsets are omitted rather than emitted as `0`, except for the
deliberate `decrypt_c_index_2` compatibility behavior defined below.

### 8. SDK-backed offset generation

Property Offsets are resolved from exact SDK selectors or typed paths through
the verified SDK Snapshot. Inline struct offsets are computed from the
declaration path. Native Offsets require a reviewed native signature and live
probe. Bootstrap values come from the recovered build profile.

The authoritative source set is:

- recovered bootstrap profile;
- exact SDK selector;
- computed SDK path;
- reviewed native signature plus probe.

There is no implicit manual or reference fallback. Resolution fails closed.

Stable output aliases are explicit metadata and do not need to match the
reflected property name. Generated comments always retain the complete
class/struct path so a consumer can see how the value was derived.

### 9. Rust decrypt compatibility

The generated Rust target preserves the downstream-facing names and shape:

```text
StateDecrypt::new
StateDecrypt::decrypt
StateDecrypt::decrypt_c_index
StateDecrypt::decrypt_c_index_2
```

The existing XeDecrypt execution approach remains unchanged for now. The
generator may use a driver-independent internal representation, but the emitted
compatibility facade must preserve the expected consumer API.

The internal encrypted UObject name decoder needed by SDK Snapshot capture is
not emitted as a public FName or GNames helper. It remains bootstrap machinery.

### 10. DecryptCIndex discovery model

DecryptCIndex is an optional external-consumer export and is not required for a
GObjects Walk. SDK capture uses the GObjects slot and the internal UObject name
decoder independently of the generated `decrypt_c_index` functions.

The locator family may begin with an AOB such as:

```text
8B ? ? 8B ? ? 81 F2
8B ? ? 8B ? ? 81 F2 ? ? ? ? 8B ? 8B
```

The AOB only finds candidates. Instruction decoding must recover the source
operands, data flow, constants, rotates, shifts, masks, and final XORs.

The old `active_variant` interpretation is rejected. In the observed
pseudocode, both formulas execute in one routine:

```text
word at base offset
  -> low-word bit-mixing recipe

word at base offset + 4
  -> high-word bit-mixing recipe

low and high results
  -> combined 64-bit value
```

The internal representation is therefore a simultaneous pair:

```rust
struct CIndexPair {
    base_offset: u32,
    low_word: CIndexRecipe,
    high_word: Option<CIndexRecipe>,
}
```

Each recipe records its exact source field offset, complete expression,
instruction evidence, and live-validation result. The words remain named
`low_word` and `high_word` until live evidence establishes their semantic
meaning. They must not be guessed to be a GObjects internal index, a GNames
comparison index, or a pointer merely from the pseudocode or historical
function names.

The generated consumer aliases map explicitly to the validated recipes:

```rust
pub fn decrypt_c_index(value: u32) -> u32;
pub fn decrypt_c_index_2(value: u32) -> u32;
```

Both functions are generated when both recipes are recovered and validated. If
the engine exposes only one validated recipe, the second API remains for
compatibility:

```rust
pub const ENABLE_DECRYPT_C_INDEX_2: bool = false;

pub fn decrypt_c_index_2(_value: u32) -> u32 {
    0
}
```

When the second recipe is valid, the flag is `true` and the actual independent
formula is emitted. The generator never copies the primary recipe, reuses stale
constants, or substitutes the internal UObject name transform.

A missing primary recipe marks only the Rust decrypt export incomplete. It
does not fail SDK Snapshot capture or C++ SDK generation.

Live classification samples candidate UObjects and checks possible semantics,
including agreement with GObjects slot positions, valid GNames resolution, or
canonical pointer structure. Promotion requires consistent results across
multiple samples.

### 11. Provenance and repair

`provenance.json` records, for every emitted value and decrypt recipe:

- build and configuration fingerprints;
- source and selector or instruction path;
- decoded formula;
- field offset;
- candidate count and rejection reasons;
- live-probe samples and results;
- alias mapping;
- declaration and runtime paths.

When an old recipe stops resolving, structural fingerprints can populate the
repair queue with ranked evidence. They cannot silently update the manifest or
promote a new profile.

## Considered options

- **Require operator-supplied offsets and AOBs for every update** — rejected
  because it keeps the foundation version-dependent and prevents automatic
  recovery.
- **Use Cheat Engine or Ghidra in production** — rejected because they are
  valuable research tools but unsuitable runtime dependencies.
- **Select a non-unique AOB by stored match index** — rejected because code
  movement changes match ordering and can silently select the wrong candidate.
- **Keep per-build UE layout values in `pipeline.toml`** — rejected because
  policy and resolved build state have different lifetimes and provenance.
- **Use `reference.toml` as fallback authority** — rejected because a stale
  value can appear successful on a new build.
- **Write offsets immediately from the TUI** — rejected because ambiguous and
  live-entered evidence requires staging and explicit review.
- **Generate a traversal accessor for every path** — rejected because the
  output would grow without bound and couple consumers to one access layer.
- **Treat the two DecryptCIndex formulas as compile-time variants** — rejected
  because both are present and executed together in the supplied pseudocode.
- **Classify DecryptCIndex words from shape alone** — rejected because two
  adjacent encrypted words can represent several semantic field types.
- **Make DecryptCIndex discovery block SDK generation** — rejected because the
  GObjects Walk and internal UObject name resolution do not require the
  external consumer functions.
- **Modify the downstream `external` project automatically** — rejected
  because generation and installation are separate authority boundaries.

## Consequences

- A new build can be recovered from a PE Dump plus live validation without
  operator-supplied numeric bootstrap values.
- Profiles are reproducible, fingerprinted, and fail closed.
- SDK capture remains automatic and independent from optional external
  consumer exports.
- Offset resolution becomes path- and provenance-oriented instead of a list of
  unexplained numbers.
- The Offset Workbench handles only unresolved human decisions; known builds
  continue automatically.
- Rust compatibility is preserved without allowing stale secondary
  DecryptCIndex formulas.
- The scanner, configuration, recovery, workbench, and output modules now
  enforce this decision; historical reference data remains research evidence
  only.

## Supersedes and compatibility

- Supersedes ADR 0001 where it allows bootstrap acceptance through a persisted
  non-unique match index or writes new reference values as part of onboarding.
  Signature Review remains useful as a research interface for bootstrap and
  proven Native Offsets.
- Supersedes ADR 0002 and ADR 0003 where build-specific UE internal layouts are
  treated as generic `pipeline.toml` values.
- Supersedes ADR 0003 where DecryptCIndex is described as a mandatory
  prerequisite for the GObjects Walk.
- Supersedes the historical
  `decrypt-cindex-both-variants` design's `active_variant` and hardcoded
  alternate-formula fallback.
- Preserves ADR 0003's exact SDK authority for SDK-backed Property Offsets.
- Preserves ADR 0004's C++ SDK and SDK index as the primary automatic outputs.

## Implementation boundary

This ADR records the agreed architecture only. Accepting it does not authorize
changes outside the Dumper workspace and does not itself implement the
migration.

## Implementation status

Implemented in the Dumper workspace. Operational commands, queue/apply flow,
typed traversal controls, output paths, and fail-closed recovery behavior are
documented in `docs/offset-workbench.md`.
