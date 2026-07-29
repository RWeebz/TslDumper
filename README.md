# Dumper

Windows SDK and offset dumper for the current supported `TslGame.exe` build.

## Quick start

Requirements:

- Windows PowerShell opened as Administrator.
- A Rust toolchain with `cargo`.
- `TslGame.exe` running before capture starts.
- Run commands from the repository root.

Build the release executable:

```powershell
cargo build --release --bin dumper
```

## Dump the SDK and selected offsets

This is the normal interactive workflow. It uses the reviewed Pattern Catalog
and a reviewed schema-11 `offset-selections.toml` manifest. Existing schema-7/8/10
manifests open in the TUI for explicit migration review; older schemas require
a new reviewed manifest.

```powershell
$output = ".\output-selected-$(Get-Date -Format 'yyyyMMdd-HHmmss')"

.\target\release\dumper.exe run `
  --memory-transport process `
  --semantic-discovery `
  --pattern-catalog .\pattern-catalog.yaml `
  --selections .\offset-selections.toml `
  --output $output
```

The base SDK checkpoint and all supported runtime outcomes are captured through
one attachment, then the attachment is dropped before the Selected Offset
Layout TUI opens. The TUI chooses publication from recorded outcomes and performs
no live reads. Generation is blocked while any item remains in `Unassigned`.

Useful TUI keys (the focused pane has independent vertical and horizontal viewports):

- `Tab` changes panes; `j`/`k` or Up/Down move vertically, while `h`/`l` or
  Left/Right pan horizontally.
- `Ctrl+u`/`Ctrl+d` move by half a page, and `gg`/`G` jump to the first/last row.
- `Enter` expands or opens the selected item.
- Layout rows show `[x]`/`[ ]` and their generated `fn` or `const` form; `e`
  edits the emitted name and `x` toggles optional output. Required Core,
  decoder, dependency-recipe, and External Consumer Coverage rows stay enabled.
- `m` moves an item to another Layout Group.
- `Space` grabs an item or group for reordering; `Enter` commits and `Escape`
  cancels.
- `s` saves the manifest without generating; a progress popup remains visible
  until the save finishes.
- `X` saves and generates, or saves and publishes in Runtime Publication review;
  the popup shows manifest and generation progress before the TUI resumes.
- `q`, `Escape`, or `Ctrl+C` quits immediately when clean. Unsaved edits open a
  visible discard confirmation.

After pressing `X`, the output directory contains:

- `DUMP/`, `NamesDump.txt`, and `ObjectsDump.txt`
- `sdk-index.json`
- `selected-offsets.rs`
- `selected-offsets-provenance.json`
- `selected-offsets-discovery-report.json`
- `selected-offsets-runtime-sdk.h` (provenance-bound native runtime layout;
  deliberately separate from reflected `Engine_classes.h`)

Use a new output directory for each live run.

## Dump the fixed Core Offset Catalog

This noninteractive route generates the fixed production catalog and optional
Runtime Enrichment. It does not consume `offset-selections.toml`.

```powershell
$output = ".\output-core-$(Get-Date -Format 'yyyyMMdd-HHmmss')"

.\target\release\dumper.exe run `
  --memory-transport process `
  --semantic-discovery `
  --pattern-catalog .\pattern-catalog.yaml `
  --generate `
  --output $output
```

The additional outputs are `offsets.rs`, `offsets-provenance.json`, and
`offsets-discovery-report.json`. Check that the report has
`core_complete: true` and `runtime_enrichment_complete: true` when complete
Runtime Enrichment is required.

In that catalog, `UWORLD` is the GWorld Storage RVA, `GNAMES` is the complete
GNames Root Recipe for the proved Chunked Name Entry Array layout, and
`GOBJECTS` is the complete GObjects Registry Recipe for the proved
GUObjectArray/FUObjectArray/FUObjectItem tuple. Pointer Decoding and the GWorld
Pointer Transition remain separate typed evidence. Invocation-local Live
Addresses are never written to detached authority artifacts.

Add `--debug-discovery` for per-candidate diagnostics. To intentionally reuse a
nonempty output directory, add `--force-output`; only Dumper-managed artifacts
are replaced.

## Dump the build-pinned SDK

This route produces the raw and canonical C++ SDKs, Canonical Name Overlay,
schema-18 pinned SDK index, and text dumps without semantic discovery or runtime
offset generation. It fails unless the complete target identity matches the
reviewed build pinned in the source.

```powershell
$output = ".\output-pinned-$(Get-Date -Format 'yyyyMMdd-HHmmss')"

.\target\release\dumper.exe run --output $output
```

Add `--dump-pe` to include `TslGame_dump.exe`.

The detached Offset Generator can browse this capture with canonical names and
publish exact reflected Property Offsets:

```powershell
.\target\release\dumper.exe offset-generator `
  --index "$output\sdk-index.json" `
  --selections .\offset-selections.toml `
  --output .\selected-offsets.rs
```

Keep `canonical-name-overlay.json` beside the index. In pinned mode, declaration
browsing, exact reflected selection, layout editing, manifest saving, and exact
reflected publication are enabled. Bootstrap/native values, semantic aliases,
GWorld, Runtime Discovery Targets, and runtime recipes remain disabled and a
mixed manifest publishes nothing.

## Dump only the PE image

```powershell
.\target\release\dumper.exe pe-dump `
  --memory-transport process `
  --output .\output-pe\TslGame_dump.exe
```

## Generate selected offsets from an existing capture

The SDK index must use schema 18. Earlier schemas cannot express the required
registry roles/layouts, coordinate kinds, bounded-probe scope, and complete-walk
accounting and are rejected rather than promoted.
A semantic index must contain complete eager outcomes for all supported runtime
targets; `offset-selections.toml` chooses only which outcomes to publish. A pinned index instead
requires its capture-bound sibling Canonical Name Overlay and supports only
exact reflected Property Offset publication.

Open the TUI:

```powershell
.\target\release\dumper.exe offset-generator `
  --index .\output-selected\sdk-index.json `
  --selections .\offset-selections.toml `
  --output .\output-selected\selected-offsets.rs
```

Use repeatable startup scopes such as `--kind property --kind function`, or
press `f` in the browser to edit the five declaration kinds without changing
the SDK index or selection manifest. `/` opens structured/free-text declaration
search; `package:`, `owner:`, `property:`, `type:`, `target:`, and `kind:` are supported.
Normal mode also supports `j`/`k`, `h`/`l`, `Ctrl+u`/`Ctrl+d`, `gg`, and `G`.
Use `s` for save-only and uppercase `X` for the progress-tracked
save-and-generate action.

## Query and traverse the SDK index noninteractively

`sdk-query` uses the same declaration browser and composed-offset traversal as
the TUI. It is stateless and emits schema-versioned JSON by default:

```powershell
.\target\release\dumper.exe sdk-query `
  --index .\output\sdk-index.json `
  search `
  --query "owner:PlayerCameraManager property:6335449dc4"

.\target\release\dumper.exe sdk-query `
  --index .\output\sdk-index.json `
  traverse `
  --path "Engine::PlayerCameraManager::*6335449dc4::*46fa0679ed::FOV"
```

Add `--format text` before `search` or `traverse` for a human-readable rendering
of the same typed result. Convenience paths fail closed when any owner or
property segment has zero or multiple matches. To disambiguate, copy the exact
owner/name/offset/declaration-index identities returned by JSON into an exact
request such as
[`docs/examples/sdk-query-camera-fov-request.json`](docs/examples/sdk-query-camera-fov-request.json),
then run `traverse --request <PATH>` or pipe it to `traverse --request -`.
Exact request offsets and declaration indices are capture-specific; regenerate
them from search/traversal JSON when the SDK index changes.

Generate immediately from an already reviewed manifest:

```powershell
.\target\release\dumper.exe offset-generator `
  --index .\output-selected\sdk-index.json `
  --selections .\offset-selections.toml `
  --output .\output-selected\selected-offsets.rs `
  --generate
```

Offline generation cannot recover missing live discovery evidence. Perform a
new semantic live capture when a semantic index and manifest request do not
match; a pinned index deliberately cannot satisfy semantic-only selections.

## Troubleshooting

- Run PowerShell as Administrator if process attachment is denied.
- Start `TslGame.exe` before invoking a live command.
- Use a new output path unless the fixed Core route intentionally uses
  `--force-output`.
- Run `.\target\release\dumper.exe --help` or append `--help` to a subcommand
  for all options.

Architecture and evidence policy are documented in
[`docs/CONTEXT.md`](docs/CONTEXT.md) and [`docs/adr/`](docs/adr/).
