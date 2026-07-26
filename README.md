# Dumper

Dumper captures the current TslGame process, walks the Unreal name and object
registries, and renders a package-organized C++ SDK. The default route is pinned
to one exactly verified build; the explicit semantic-discovery route also
derives selected consumer offsets from retained capture evidence.
`docs/CONTEXT.md` is the normative authority and glossary; the ADRs under
`docs/adr/` record how the architecture evolved.

## Current target and Unreal Engine lineage

The current live research dump has PE timestamp `0x6A59CC87`, image size
`0x19CE9000`, and SHA-256
`17F13F0B9E100CEC5A02150604FFCC97477C7CBFCDCE606F62BCBD86045D9F20`.
A module-bounded live scan found two `++UE4+Release-4.16` descriptors and no
`++UE4+Release-4.23` descriptor.

The archived `v2607.1.1.101` dump (timestamp `0x6A57791B`, image size
`0x1A61E000`) additionally contains compiled 4.16.0- and 4.16.3-shaped
engine-version records. Its hash-labeled file is preserved beside the current
dump for reproducible comparison.

The defensible description is:

> A customized PUBG Unreal Engine 4.16.3-based fork that may contain later
> backports.

Do not label this target UE 4.23 or UE 4.27, and do not import stock-engine
numeric layouts as production authority. The complete evidence, hash,
disassembly, primary-source citations, and limitations are recorded in
[`docs/research/tslgame-unreal-engine-version.md`](docs/research/tslgame-unreal-engine-version.md).

For this lineage, `GNames` means the observed chunked `TNameEntryArray` of
`FNameEntry` pointers used by the TslDumper reference. Do not assume the later
`FNamePool` representation. `GNames` remains the architecture-level registry
concept so another engine lineage can supply a different validated layout
adapter.

## Operational SDK Baseline

ADR 0007 defines the surviving operational contract:

1. attach through one explicitly selected Memory Transport;
2. verify and bind the bootstrap facts required by the selected authority model;
3. complete one GNames Walk and retain its Name Snapshot;
4. complete one GObjects Walk and retain its Object Snapshot;
5. capture reflection declarations from those retained snapshots;
6. render deterministic TslDumper-compatible SDK artifacts; and
7. derive selected Property Offsets and Runtime Semantic Discovery results
   without rescanning either registry.

Default `dumper run` uses the exact-identity Build-Pinned SDK Capture from ADR
0014. It verifies timestamp, image size, and SHA-256 before applying the one
reviewed definition, performs fixed live sanity checks and one complete walk of
each registry, transactionally publishes `DUMP/`, `NamesDump.txt`, and
`ObjectsDump.txt`, then stops. It needs no Pattern Catalog and emits no semantic
SDK index.

The explicit `dumper run --semantic-discovery` boundary has two deep operations.
`LiveCapture` owns bootstrap,
the one complete walk of each registry, and reflection declarations. The CLI
then writes the SDK and `sdk-index.json`, closes the first attachment, reloads
and verifies the JSON, and reattaches to the same PID. `LiveRuntimeCapture` owns
GWorld and the requested World, Level, Actor, and component Runtime Semantic
Discovery without rescanning either registry.

The detached Offset Generator never needs the ephemeral UWorld address: it
consumes the resulting typed runtime records and derives reflected Property
Offsets from the SDK. A missing runtime record requires a new capture, not an
offline guess. See ADR 0013 for the SDK-first failure and provenance contract.

Every supported runtime detector is attempted once. Optional failures are
recorded as typed omissions so the SDK remains usable. The selected catalog can
still publish independently valid Property Offset Aliases, while native Runtime
Offset Aliases and recipes remain absent when their live target is omitted.
An unresolved reflected selection still fails generation rather than falling
back to a numeric value.

The read-only `../reference/TslDumper` is a behavioral and output-format oracle.
Its patterns can inform narrowly authorized current-invocation candidate
enumeration, but its matches, addresses, keys, layouts, and offsets are not
accepted evidence by themselves.

See
[`docs/adr/0007-single-pass-profile-driven-sdk-dump.md`](docs/adr/0007-single-pass-profile-driven-sdk-dump.md)
and [`docs/CONTEXT.md`](docs/CONTEXT.md).

## Discovery authority

Semantic-discovery values must come from exactly one of the closed authority
classes defined by ADR 0009:

- Bootstrap Semantic Discovery;
- GObjects Reflection; or
- Runtime Semantic Discovery.

ADR 0014 separately permits one reviewed current-build definition only for the
default SDK/dump outputs, behind a complete timestamp/image-size/SHA-256 gate.
That route never emits semantic provenance or runtime offsets and never falls
back to semantic discovery.

ADR 0010 permits the semantic route's pattern families to enumerate candidates
for XeDecrypt, GNames, GObjects, UObject decoder/layout code sites,
reflection-layout access sites, and GWorld. The implementation must decode each
candidate from current instructions and require exactly one live semantic
survivor. Layout offsets, transforms, and keys cannot be supplied by the YAML.

The semantic route's source for those families is a schema-versioned YAML
Pattern Catalog loaded and validated by the CLI before process attachment. It
contains patterns and bounded decoding grammars, never resolved addresses,
keys, layouts, offsets, or fallback values. An invalid or incomplete catalog
stops the dump before artifacts are generated. All applicable alternatives are
evaluated and equivalent decoded candidates are deduplicated; YAML order never
selects the winner.

Each entry supplies a stable ID, authorized target kind, AOB, and a closed typed
decoder name. Instruction-aware decoding is implemented in Rust; the YAML does
not carry scripts or raw displacement-offset recipes.

Decoders return typed XeDecrypt, GNames, GObjects, UObjectLayout,
ReflectionLayout, or GWorld candidates. Each is accepted only by its
target-specific live semantic validator, never by generic pointer plausibility
or reinterpretation as another target kind.

Ghidra and Cheat Engine are research/test adapters. Their decoded observations
may be turned into reviewed, version-controlled pattern families, decoder
fixtures, and post-selection assertions. Production does not invoke either tool
and never accepts a tool-observed address or value as authority.

## Current implementation status

The self-contained current-schema replay crosses `LiveCapture`, real SDK JSON
serialization/deserialization, `LiveRuntimeCapture`, and detached generation.
The semantic-discovery production path is now live-accepted for
`v2607.1.1.103`. On 2026-07-26, a fresh elevated run through the `process`
Memory Transport produced capture `capture-41116-1785069280837057300` with
`core_complete` and `runtime_enrichment_complete` both true, all ten reported
detectors unique, and `RUNTIME_ENRICHMENT = Some(...)`. The latest evidence is
under `output-runtime-enrichment-live-admin-5/`; the implementation history and
catalog reconciliation are recorded in
[`docs/research/dumper-offset-catalog-integration-20260726.md`](docs/research/dumper-offset-catalog-integration-20260726.md).

The default run remains a separate route and fails closed unless the attached
reconstructed image exactly matches the single reviewed build-pinned
definition.

## Commands

The examples below assume Windows PowerShell at the repository root. Start
`TslGame.exe` first and use an elevated PowerShell when the process-memory
transport requires administrator access.

To open an elevated PowerShell rooted at the current repository:

```powershell
Start-Process powershell.exe -Verb RunAs -ArgumentList `
  '-NoExit', '-Command', "Set-Location -LiteralPath '$($PWD.Path)'"
```

Build the current source:

```powershell
cargo build --release
```

### Generate the original build-pinned SDK

The default route generates only the reviewed exact-build C++ SDK and text
dumps. It does not generate a semantic SDK index or offsets:

```powershell
.\target\release\dumper.exe run `
  --output .\output-pinned-current
```

The output contains `DUMP/`, `NamesDump.txt`, and `ObjectsDump.txt`. Add
`--dump-pe` when the reconstructed PE is also required.

### Generate the fixed Core Offset Catalog

Use semantic discovery with `--generate` for the noninteractive production
pipeline:

```powershell
.\target\release\dumper.exe run `
  --memory-transport process `
  --semantic-discovery `
  --pattern-catalog .\pattern-catalog.yaml `
  --generate `
  --output .\output-full-current
```

This writes the SDK plus `sdk-index.json`, `offsets.rs`,
`offsets-provenance.json`, and `offsets-discovery-report.json`.
`RUNTIME_ENRICHMENT` is `Some(...)` only when its complete live ownership and
actor branches validate; otherwise it is explicitly `None` while the fixed core
remains usable.

A zero exit code is not sufficient evidence that the optional enrichment
completed. Verify the machine-readable result for the chosen output directory:

```powershell
$output = '.\output-full-current'
$report = Get-Content -Raw "$output\offsets-discovery-report.json" |
  ConvertFrom-Json
$nonUnique = @($report.detectors | Where-Object status -ne 'unique')
$hasEnrichment = Select-String -Quiet `
  -Path "$output\offsets.rs" `
  -Pattern 'RUNTIME_ENRICHMENT.*= Some'

if (-not $report.core_complete -or
    -not $report.runtime_enrichment_complete -or
    $nonUnique.Count -ne 0 -or
    -not $hasEnrichment) {
  throw 'Dumper completed without the fully accepted runtime enrichment'
}
```

Use `--debug-discovery` with `--generate` to add ephemeral per-candidate
diagnostics. A destination must normally be new or empty. To intentionally
reuse it, add `--force-output`; only Dumper-managed artifacts are replaced.

### Capture and select offsets in the TUI

Omit `--generate` to enter the live Runtime Discovery selector after the SDK is
captured and the first process attachment is closed:

```powershell
.\target\release\dumper.exe run `
  --memory-transport process `
  --semantic-discovery `
  --pattern-catalog .\pattern-catalog.yaml `
  --selections .\offset-selections-v6.toml `
  --output .\output-selected-runtime-v2
```

The schema-6 manifest may be absent on the first run; it is created when the
TUI saves. Schema 6 persists the ordered output groups as well as selectors and
Runtime Discovery Targets. A schema-5 manifest can only be opened by the TUI:
its existing planned symbols enter `Unassigned`, and generation remains blocked
until that review queue is empty. The repository's `offset-selections.toml` is
a schema-4 historical reference and cannot be passed to the current workflow.

Useful TUI keys:

- `Tab`: cycle the SDK tree, catalog/layout, and details panes.
- Arrow keys, `PageUp`/`PageDown`, `Home`/`End`, or the mouse wheel: scroll the
  focused pane independently.
- `/`: search.
- `Enter`: expand/collapse a package, declaration section, or output group;
  navigate an exact `extends`/`implements` target; or descend into an inline
  reflected path. `Backspace` leaves an inline path or relationship focus.
- `a`, `e`, `r`, `d`: add, rename, retarget, or remove a reflected alias.
- `n`: create a Layout Group. `m` opens the filterable destination picker for a
  layout item, including `Unassigned`; Enter commits and Escape cancels.
- `Space`: grab a Layout Group or item. Arrows and `Home`/`End` move it inside
  its valid scope; Enter or Space commits, and Escape restores the prior order.
- `o` / `O`: preview the next sort (name, value, Offset Source, or status) and
  explicitly apply that preview to the selected group. `v` cycles Layout,
  Targets, and Evidence views.
- `t`: toggle the selected runtime target or compatibility option.
- `s`: save only and stop before runtime reattachment.
- `g`: save, reattach to the same PID, run the selected targets, and generate.
- `q`: quit; unsaved changes require confirmation.

The selected workflow writes `selected-offsets.rs`,
`selected-offsets-provenance.json`, and
`selected-offsets-discovery-report.json`. These are intentionally separate from
the fixed pipeline's `offsets.rs`. Generated Rust follows the manifest's group
and item order, labels every group, identifies each item's Offset Source, and
always includes the accepted `DecryptNameIndex` and `DecryptNameNumber`
functions from `UObjectLayout` bootstrap evidence.

### Generate offsets from an existing dump

Offline generation requires the machine-readable `sdk-index.json`; the C++
headers in `DUMP/` are not sufficient. The index must use the current SDK index
schema (currently schema 10), and its captured Runtime Discovery Request must
match the schema-6 manifest. Missing or omitted live evidence cannot be repaired
offline.

Schema 10 stores the aggregate reflection metaclass separately from exact,
typed `extends`, `implements`, and function-level `overrides` evidence. The SDK
Declaration Tree groups declarations under `Declared here` or exact
`Inherited from ...` sections. Schema-9 display-name-only ancestry is rejected
with guidance to perform a new live semantic capture.

Open the TUI against a compatible existing dump without attaching to the game:

```powershell
.\target\release\dumper.exe offset-generator `
  --index .\output-selected-runtime-v2\sdk-index.json `
  --selections .\offset-selections-v6.toml `
  --output .\output-selected-runtime-v2\selected-offsets.rs
```

After reviewing or retargeting selections, press `s` to save or `g` to save and
generate. In the offline TUI, `s` does not close the application; press `q`
after saving when no generation is needed.

Generate immediately from an already reviewed, matching manifest:

```powershell
.\target\release\dumper.exe offset-generator `
  --index .\output-selected-runtime-v2\sdk-index.json `
  --selections .\offset-selections-v6.toml `
  --output .\output-selected-runtime-v2\selected-offsets.rs `
  --generate
```

The historical `output-selected-runtime/sdk-index.json` is schema 7 and must
not be promoted with the current binary. Perform a new live semantic capture
instead. Likewise, an SDK index captured with a different runtime-target request
must be recaptured with the intended manifest before noninteractive generation.

### Other commands

```text
dumper sdk-dump
dumper pe-dump
dumper pattern-catalog init
```

`dumper pe-dump` is the independent research path for reconstructing the current
live module as `output/TslGame_dump.exe`; it does not enter SDK discovery.

`dumper run` (or invoking the binary with no subcommand) produces the pinned C++
SDK and text dumps. Add `--dump-pe` to publish the already identity-checked
reconstructed image with them. Semantic-only options such as
`--pattern-catalog`, runtime sampling, `--selections`, and `--generate` require
the explicit `--semantic-discovery` route.

Initialize a no-overwrite review draft from the repository research with:

```powershell
cargo run --offline -- pattern-catalog init --output pattern-catalog.yaml
```

Add `--probe` to attach read-only and report the current module's raw and decoded
match accounting before the draft is written. A seed with no decodable match
aborts probed initialization. The repository research currently seeds
XeDecrypt, GNames, and GWorld only. The generated file intentionally omits
`g_objects`, `u_object_layout`, and `reflection_layout`; semantic capture remains
fail-closed until reviewed entries for all three are added. The probe does not
turn a pattern match into semantic authority and never writes live addresses
into the catalog.

Use `cargo test --all-targets` for the self-contained suite. Live validation
requires an explicitly available TslGame process and the selected Memory
Transport.
