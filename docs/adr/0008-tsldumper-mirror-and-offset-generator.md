# TslDumper-mirrored SDK Dump and SDK Offset Generator

**Status:** Accepted in part; production-static authority superseded by ADR 0009

**Date:** 2026-07-17

> **Supersession note (2026-07-19):** ADR 0009 supersedes this ADR's
> production executable-section AOB locators, one-build numeric engine
> definition, build-matched static/verified bootstrap provenance, accepted
> numeric offsets, and any manual or silent numeric fallback. ADR 0009 preserves
> the three-command surface, TslDumper-compatible output, exact reflection
> selectors and inline-only paths, one complete GNames and GObjects traversal,
> retained SDK-index handoff, stable aliases, deterministic output, explicit
> memory transport, and atomic fail-closed artifact replacement. The historical
> text below records the earlier decision and is not current authority where it
> conflicts with ADR 0009 or `docs/CONTEXT.md`.

## Context

ADR 0002 established a Rust-native GObjects Walk and successfully generated a
C++ SDK. Later decisions coupled that working path to canonical SDK indexes,
exact build profiles, automatic recovery, validation, Offset Workbench queues,
consumer-artifact generation, and signature research tools. ADR 0007 restored
one GNames Walk and one GObjects Walk, but it still required a manually
maintained exact SDK Bootstrap Profile and deliberately left offset generation
undecided.

The desired product is a small MVP shaped like the read-only
`../reference/TslDumper`:

- locate the minimum engine bootstrap roots with current-build signatures;
- initialize the engine once;
- dump names and objects once;
- render package-organized C++ headers in the reference format; and
- let an operator select SDK-visible Property Offsets in a focused TUI.

The reference is a behavioral and output-format oracle. Its old addresses,
decrypt constants, layouts, and signatures are not authority for the current
game build.

## Decision

### 1. Product and command surface

The compiled application exposes only three subcommands:

```text
run
sdk-dump
offset-generator
```

Invoking `dumper` without a subcommand selects `run`.

`sdk-dump` performs SDK generation only. `offset-generator` opens the TUI over
an existing SDK index. `run` performs the SDK Dump, writes the SDK index needed
by offset generation, and then chooses between automatic Rust generation and
interactive review as described below.

The `offset-workbench`, `sig-maker`, and `sig-review` commands are retired.
Their recovery queues, configuration migrations, signature onboarding, and
consumer-artifact generators are not hidden behind compatibility flags.

The public traversal-tuning flags are also retired. Read concurrency, compute
concurrency, and walk-window sizes use bounded implementation defaults.

### 2. Reference-style bootstrap scanning

Normal live SDK generation reads the target module's executable sections into
local memory once and applies three current-build locator definitions:

- XeDecrypt;
- GNames; and
- GObjects.

Each locator is a readable wildcard signature plus one explicit RIP-relative
or displacement extraction rule. A locator must have exactly one valid match.
Zero matches or multiple matches stop initialization with the locator name,
pattern, and match count. There is no ranking, historical fallback, candidate
recovery, profile promotion, or retry with another transport.

The three locators, the current UObject transforms, the GNames/GObjects
layouts, and the UE reflection layout live together in one Rust engine
definition module. The MVP supports one current TslGame build at a time. A game
update requires editing that module and rebuilding.

Exact SDK Bootstrap Profiles, `engine-profiles/`, `--profile`, and `--version`
selection are removed from normal SDK generation. The live version is still
detected and recorded as artifact metadata.

The signature behavior mirrors TslDumper's initialization boundary, but the
implementation uses explicit `??` wildcards, scans executable sections only,
requires uniqueness, and uses current-build evidence rather than copying the
reference's stale constants.

### 3. Memory and traversal

Normal process memory remains the default transport. The existing kernel
driver remains available through `--memory-transport driver`. A command never
switches transports automatically, and both transports feed the same bootstrap
and traversal pipeline.

After bootstrap, the command performs one linear pipeline:

```text
attach
  -> capture executable sections
  -> resolve XeDecrypt, GNames, and GObjects
  -> initialize engine globals
  -> walk every reported GNames ID once
  -> walk every reported GObjects slot once
  -> retain the SDK model
  -> render packages
```

Null, unreadable, invalid, or undecodable individual entries are skipped and
counted. Bootstrap or registry-initialization failures stop the command.
Rendering cannot rescan either global registry.

`--dump-pe` remains available as an explicit optional artifact. It does not
change bootstrap authority or enable another analysis pipeline.

### 4. TslDumper-compatible SDK output

The default SDK output is limited to the reference file set:

```text
<output>/
  NamesDump.txt
  ObjectsDump.txt
  DUMP/
    <Package>_classes.h
    <Package>_struct.h
```

Filenames, ordering, declarations, enums, functions, Property Padding,
comments, and text-dump presentation follow TslDumper wherever practical.
`SDK_Basic.h` and `SDK.hpp` are not default outputs.

The Rust implementation remains deterministic for a frozen memory fixture. A
behavioral mirror does not require a line-for-line port of the reference C++.

### 5. SDK index boundary

The Offset Generator consumes a machine-readable SDK index; it never parses
C++ headers and never attaches to the game.

`run` always writes `<output>/sdk-index.json`. `sdk-dump` writes an index only
when `--sdk-index <path>` is supplied. The index records the live game version,
PE timestamp and image size, packages, declaring aggregate kinds and names,
properties, types, offsets, sizes, and the information needed to distinguish
inline values from pointer or collection boundaries.

The index is a structured handoff artifact, not a profile, recovery cache, or
normal SDK completion gate.

The index also carries narrow, verified bootstrap evidence: the resolved
XeDecrypt routine-pointer storage RVA, the encrypted GObjects array-storage
RVA, the encrypted GNames root-storage RVA, the decoded-root chunks-field
offset, and the GNames chunk size together with the same game version, PE
timestamp, and image size. This evidence is build-bound provenance, not a
general Native Offset or pointer-chain catalog.

### 6. Offset Generator scope

The Offset Generator handles only SDK-visible Property Offsets. It supports:

- one exact property selected by package, directly declaring owner kind,
  directly declaring owner name, and property name; and
- a path through inline structs whose offsets can be added safely.

Inheritance is visible for navigation but is never an implicit selector
fallback. Inline paths record every exact declaration step. Pointer, UObject,
TArray, collection, and indexed boundaries cannot be crossed or collapsed into
one numeric offset. Their component properties may be saved as separate
constants.

Native Offsets, arbitrary globals, signatures, decrypt recipes, and runtime
pointer chains are outside the MVP. The three globals already resolved and
semantically exercised by the SDK Dump bootstrap—XeDecrypt, GNames, and
GObjects—are the sole bootstrap-metadata exception; they are emitted without
selection or discovery by the Offset Generator.

### 7. Selection manifest and generated Rust

One version-controlled `offset-selections.toml` is reused across game updates.
Each entry stores:

- a unique user-chosen Rust constant name;
- one or more exact declaration steps;
- the last accepted numeric offset; and
- acceptance metadata for change review.

Names must be unique valid `SCREAMING_SNAKE_CASE` Rust identifiers. The TUI
prefills a name derived from the selected property but never silently renames
or deduplicates it.

The generated artifact is `output/offsets.rs` by default. It contains
deterministically ordered `pub const NAME: u64 = 0x...;` declarations with the
complete SDK declaration path in comments.

Before those Property Offset declarations, it emits the build-matched
`XENUINE_DECRYPT`, `GOBJECTS`, `GNAMES`, `GNAMES_PTR_READ`, `CHUNK_SIZE`, and
explicit `GNAMES_CHUNK_SIZE` constants from verified snapshot provenance.
Missing, zero, stale, or build-mismatched bootstrap evidence blocks generation.

Generation is fail-closed and atomic at the output-file boundary. Every saved
entry must resolve uniquely against the current index and every new or changed
numeric value must be accepted. If any entry is missing, ambiguous, invalid,
or awaiting review, the existing `offsets.rs` is not replaced. Partial Rust
output is never emitted.

The TUI provides separate actions for saving an incomplete manifest and for
the primary save-and-generate operation. No dry-run mode is provided.

### 8. TUI behavior

The MVP TUI has two panes:

- an SDK browser searchable by package, owner, property, type, and numeric
  offset; and
- saved offsets showing alias, exact path, accepted value, current value, and
  status.

The operator can add or retarget a selection, edit its alias, remove it,
accept a numeric change, save only, or save and generate. Inline-struct
navigation uses a breadcrumb and displays the accumulated offset. Pointer and
collection transitions are visible but disabled as path steps.

Loading a new SDK classifies saved selections as new, unchanged, changed,
missing, ambiguous, or invalid. Numeric changes are never accepted silently.
Quitting with unsaved changes requires confirmation.

### 9. Conditional `run` workflow

After `run` completes a full or partial SDK Dump and writes its index:

```text
offset-selections.toml missing or empty
  -> open the TUI for initial selection

all saved selections resolve uniquely and values are unchanged
  -> generate offsets.rs automatically without opening the TUI

any selection is new, changed, missing, ambiguous, or invalid
  -> open the TUI for review and withhold generation
```

If interactive review is required but standard input/output is not an
interactive terminal, `run` fails clearly after preserving the SDK and index.
It leaves the previous `offsets.rs` untouched and instructs the operator to run
`offset-generator` interactively.

A partial-but-completed SDK Dump may enter the TUI. Missing saved declarations
then prevent Rust generation through the normal fail-closed rule.

### 10. Cleanup and repository boundary

Superseded profile, automatic recovery, Offset Workbench, consumer-artifact,
reference catalog, and signature-tool implementations and configuration are
deleted rather than retained as dead product code. The unrelated root C++
driver-client project and its `x64/` build artifacts are also deleted.

Existing ADRs remain as decision history. A new PRD describes the executable
work. Generated user output under `output/` is not part of the cleanup.

All writes remain inside the Dumper workspace. The implementation never
modifies `../reference/TslDumper` or `../external`.

## Considered options

- **Keep exact manually maintained profiles** -- rejected because the MVP
  intentionally mirrors TslDumper's direct three-locator initialization and
  supports one current build at a time.
- **Retain generic automatic recovery behind `run`** -- rejected because it
  recreates the candidate, promotion, and validation system being rolled back.
- **Parse generated C++ headers for offsets** -- rejected because headers are
  presentation artifacts and lose exact structural identity.
- **Keep the old Offset Workbench and simplify its UI** -- rejected because its
  queues, profiles, typed consumer recipes, and multi-artifact configuration
  are outside the SDK-only MVP.
- **Generate Native Offsets and runtime pointer chains in the same TUI** --
  rejected because neither is authoritative in the SDK.
- **Write directly into the downstream consumer** -- rejected because the
  Dumper produces a reviewable artifact and does not own the downstream
  repository.
- **Automatically accept exact-selector changes** -- rejected because a stable
  selector can legitimately move and the operator requested explicit review.
- **Emit valid entries when some selections fail** -- rejected because a
  partial constants file can look complete and silently preserve unsafe state.
- **Remove the kernel-driver transport** -- rejected because it is already a
  proven transport and remains useful where process memory is unavailable.
- **Remove optional PE Dump output** -- rejected because the operator still
  requires that artifact independently of the SDK and Offset Generator.

## Consequences

- Normal bootstrap and SDK generation become small, linear, and close to the
  reference workflow.
- A game update requires a deliberate code update to the single engine
  definition instead of profile recovery.
- The CLI and repository lose substantial unused configuration and research
  tooling.
- SDK-visible offsets become easy to select, name, review, and regenerate
  without coupling them to Native Offsets or downstream code.
- The generated Rust also exposes the narrowly authorized, build-matched
  XeDecrypt, GObjects, and GNames bootstrap metadata already exercised by the
  SDK Dump pipeline.
- First-time and changed-offset review is interactive, while unchanged builds
  regenerate automatically.
- An SDK index remains necessary for offset generation but is not required by
  standalone `sdk-dump` unless requested.

## Supersedes and preserves

- Supersedes ADR 0001 by retiring `sig-review` and `sig-maker` from the product.
- Preserves ADR 0002's Rust-native GObjects Walk and TslDumper-compatible C++
  package rendering while replacing the later shared-pipeline complexity.
- Supersedes ADR 0003's broad SDK-audit/catalog system for this MVP. Exact SDK
  identity remains the selector rule inside the smaller Offset Generator.
- Preserves ADR 0004's C++ SDK primary-output decision and its later optional
  SDK-index rule.
- Supersedes ADR 0005's Offset Workbench, profiles, queues, and consumer
  artifact generation.
- Supersedes ADR 0006's recovery machinery while preserving explicit process
  and driver transports and one complete traversal.
- Supersedes ADR 0007's exact manually maintained profile requirement and its
  deferral of offset generation. It preserves the single-pass SDK pipeline.

## Acceptance criteria

- The compiled CLI exposes only `run`, `sdk-dump`, and `offset-generator`.
- Startup resolves exactly one current-build match for each of XeDecrypt,
  GNames, and GObjects or fails with actionable diagnostics.
- Instrumented fixtures account for one visit per reported GNames ID and one
  visit per reported GObjects slot.
- Default SDK output matches the reference file set and does not contain
  `SDK_Basic.h` or `SDK.hpp`.
- The TUI can add, rename, retarget, remove, and review exact selections and
  inline-only paths.
- Invalid aliases, duplicate aliases, inherited fuzzy matches, and pointer or
  collection path crossings are rejected.
- A changed offset requires explicit acceptance.
- Any invalid or unresolved saved entry prevents replacement of
  `output/offsets.rs`.
- Missing, zero, stale, or build-mismatched verified bootstrap evidence likewise
  prevents replacement of `output/offsets.rs`.
- `run` follows the conditional TUI/automatic-generation workflow and fails
  clearly when review is required without a terminal.
- Process and driver transports produce the same SDK and index for the same
  frozen-memory fixture.
- No command writes outside the Dumper workspace.
