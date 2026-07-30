---
status: accepted
date: 2026-07-30
---

# Refresh the live Runtime Capture Catalog from the SDK-first TUI

## Context

ADR 0026 made interactive semantic capture eager: the initial attachment
published the SDK checkpoint, attempted every Runtime Discovery Target, and
detached before the TUI opened. That preserved complete target accounting, but
an operator could not inspect the SDK first and then refresh changing runtime
state without leaving the TUI and beginning another complete SDK capture.

The durable SDK boundary from ADR 0013 remains valuable. Bootstrap Semantic
Discovery, one complete GNames Walk, one complete GObjects Walk, GObjects
Reflection, SDK rendering, and base-index publication must succeed even when
later World-rooted runtime work is unavailable.

## Decision

Interactive Current-Invocation Semantic Authority uses this sequence:

```text
initial attachment
  -> Bootstrap Semantic Discovery
  -> one complete GNames Walk
  -> one complete GObjects Walk
  -> reflection declaration capture
  -> transactionally publish and reload the SDK Baseline
  -> retain a private RuntimeHandoff
  -> detach
open the TUI over the durable SDK Baseline
operator chooses Attach & Refresh All
  -> reattach to the captured PID
  -> validate process lifetime, module base and PE identity, SDK provenance,
     Pattern Catalog authority, and retained Object Snapshot usability
  -> discover GWorld
  -> attempt every supported Runtime Discovery Target once in dependency order
  -> stream semantic provisional outcomes
  -> validate complete target accounting and one refresh identity
  -> detach
  -> accept one coherent unsaved runtime epoch
operator saves, publishes, discards, repeats the refresh, or requests a
complete SDK recapture
```

The initial attachment and module session are dropped before the first TUI
input event. The TUI receives only an opaque, nonserializable refresh
capability. Process handles, Memory Readers, RuntimeHandoff fields, retained
Live Addresses, and individual read operations remain behind one deep Runtime
Catalog Refresh interface.

Each refresh has a distinct Runtime Refresh ID under the unchanged root SDK
Capture ID. Events are monotonic within that identity and carry a semantic
stage, discovery, or target; bounded progress; typed provisional outcome when
available; and a diagnostic. Provisional outcomes never mutate accepted state.
The schema stamps that identity on the aggregate, every Runtime Discovery
record, and every Runtime Discovery Target outcome, and rejects a document that
mixes records from another epoch.
Only a completely validated candidate with confirmed detachment replaces the
in-memory runtime epoch.

After PID and module validation, refresh rereads the already-known World class
and bounded retained World cohort and compares decoded UObject identity fields.
This is a bounded retained-address usability check, not registry enumeration or
a second GObjects Walk. Failure invalidates the capability and requires a
complete SDK recapture before GWorld discovery begins.

Cancellation is cooperative at safe operation and bounded-batch boundaries.
It marks unscheduled work cancelled, detaches, and discards the entire
provisional overlay. Fatal identity or retained-state failures disable the
capability and require a complete SDK recapture.

Per-candidate raw and decoded Live Addresses cross the deep refresh seam only
when the operator explicitly enables debug discovery. The detached summary
labels them diagnostic-only; they never enter the SDK index, manifest, selected
provenance, Discovery Report, or generated source.

Saving validates and atomically replaces the enriched schema-19 SDK index and
schema-11 Offset Manifest. Publishing saves first, then resolves and
transactionally replaces the Combined Selected Offset Catalog, selected
provenance, Discovery Report, and runtime SDK companion. Selected provenance
schema 14, selected Discovery Report schema 6, fixed provenance schema 7, and
fixed Discovery Report schema 2 carry the Runtime Refresh ID wherever runtime
authority is present. Older documents that cannot represent the two identities
must be regenerated.

Headless semantic generation remains eager and noninteractive. It uses the same
runtime detectors, complete target graph, validation rules, and publication
contracts. Reviewed Build-Pinned SDK Authority and a standalone detached Offset
Generator never receive a refresh capability.

## Consequences

- A valid SDK Baseline remains durable when every subsequent refresh fails.
- Repeated refreshes reuse the retained registries and declarations; they never
  repeat either complete registry walk or SDK rendering.
- A later epoch replaces the entire earlier runtime epoch. A new omission
  cannot retain, rank, repair, or display an older successful value as current.
- Runtime Publication Selection remains publication intent only and cannot
  suppress discovery work.
- The TUI remains responsive while attachment and discovery run outside its
  input/render loop, and only one refresh may run at a time.

## Supersedes and preserves

This ADR supersedes ADR 0026 only where ADR 0026 requires interactive Runtime
Semantic Discovery on the initial still-live attachment and prohibits a
TUI-observed bounded reattachment. It restores ADR 0013's SDK-first detachment
boundary and the bounded same-session reattachment concept from ADR 0017.

It preserves ADR 0026's complete all-target attempt, dependency ordering,
blocked-target zero-read rule, Runtime Publication Selection model, Combined
Selected Offset Catalog, typed omissions, exact authority/provenance checks,
exactly-once registry walks, ephemeral Live Addresses, and four-artifact
transaction. It does not authorize TUI-owned memory access or process-name
fallback.

## Rejected alternatives

- Starting the TUI before SDK publication was rejected because runtime or UI
  failure must not prevent a valid SDK Baseline from becoming durable.
- Giving the TUI a Memory Reader or per-offset refresh commands was rejected
  because it would expose live traversal and permit incomplete mixed epochs.
- Merging successful fields across attempts was rejected because omissions
  would silently inherit stale authority.
- Reconstructing a capability from `sdk-index.json` was rejected because a
  serialized index cannot prove a current process lifetime or retained live
  snapshot.
- Repeating GNames, GObjects, reflection, or SDK rendering during refresh was
  rejected because those are root-capture work, not runtime refresh work.
