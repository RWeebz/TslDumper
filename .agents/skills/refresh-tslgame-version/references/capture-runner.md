# Refresh capture runner

Use `scripts/run_refresh_capture.ps1` as the single live-capture entry point on
Windows. It removes command-shape ambiguity, makes elevation observable, and
keeps each authority route in a separate output directory.

## Route contract

| Mode | Launcher behavior | Successful artifacts |
| --- | --- | --- |
| `semantic` | Adds `--semantic-discovery`, the reviewed Pattern Catalog, and `--generate`; the fixed publication route intentionally excludes the selection manifest | SDK dumps/index plus `offsets.rs`, provenance, and discovery report |
| `pinned` | Uses the default build-pinned route and refuses semantic/post-SDK options | Transactional SDK dumps/index and canonical overlay; no offsets |

Render a command without building, elevating, attaching, or writing state:

```powershell
pwsh -NoProfile -File .agents/skills/refresh-tslgame-version/scripts/run_refresh_capture.ps1 `
  -Mode semantic `
  -Output target/version-refresh-<build>/semantic-pass01 `
  -PlanOnly
```

Run a semantic capture and generate offsets:

```powershell
pwsh -NoProfile -File .agents/skills/refresh-tslgame-version/scripts/run_refresh_capture.ps1 `
  -Mode semantic `
  -Output target/version-refresh-<build>/semantic-pass01
```

Run the default pinned acceptance route:

```powershell
pwsh -NoProfile -File .agents/skills/refresh-tslgame-version/scripts/run_refresh_capture.ps1 `
  -Mode pinned `
  -Output target/version-refresh-<build>/pinned-pass01
```

Use a unique output for every pass. Add `-ForceOutput` only to a deliberate
semantic managed-artifact replacement; pinned mode rejects it. Use `-DumpPe`
when the capture must retain a reconstructed image.

## State and elevation

The launcher writes two siblings before attachment:

```text
<output>.capture-state.json
<output>.capture.log
```

The state file contains the exact executable, argument array, expected artifact
set, administrator-token status, timestamps, and final exit code. Treat its
`status` as the handoff protocol:

| Status | Meaning | Action |
| --- | --- | --- |
| `building` | Compiling the current source | Wait for build completion |
| `awaiting_elevation` | Windows sudo was invoked but the elevated child has not started | Approve the existing UAC prompt; do not launch another sudo |
| `running` | Elevated dumper started | Monitor the log/state |
| `capture_failed` | Dumper returned nonzero | Preserve log and diagnostics; fix only the last proven boundary |
| `artifact_validation_failed` | Dumper returned success but required files are missing | Treat as failure and preserve the output |
| `completed` | Route-specific artifacts exist | Continue to the next acceptance gate |

When a tool-hosted shell cannot surface UAC, stop after one
`awaiting_elevation` result. Ask the user to run the same launcher from an
administrator PowerShell 7 window. Do not retry with different quoting,
`Start-Process`, scheduled tasks, or multiple sudo processes.

The launcher performs no Cheat Engine or Ghidra operation. Cheat Engine remains
the primary read-only discovery/live adapter, while Ghidra remains a
decompilation-only static evidence source governed by the MCP walkthrough.

## Surface snapshots

Create snapshots before edits and after final verification:

```powershell
python .agents/skills/refresh-tslgame-version/scripts/snapshot_version_surfaces.py `
  --root . --output <snapshot.json>
```

Generate a deterministic change inventory:

```powershell
python .agents/skills/refresh-tslgame-version/scripts/compare_version_surfaces.py `
  <before.json> <after.json> --output <diff.json>
```

Account for every changed catalog entry, source surface, fixture, canonical
scope, selection manifest, and worktree-status line in the evidence note.
