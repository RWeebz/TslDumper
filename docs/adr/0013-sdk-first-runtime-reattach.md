# ADR 0013: Emit the SDK before runtime reattachment

## Status

Accepted

## Context

The previous operational boundary kept bootstrap, the complete registry walks,
reflection capture, GWorld discovery, and every runtime detector behind one
`LiveCapture` call and one process attachment. That protected the exactly-once
registry contract, but coupled a usable SDK Dump to the more volatile World and
actor graph. A runtime failure could prevent the already-complete declarations
from becoming durable artifacts.

The requested workflow has a stronger product boundary: capture the SDK and its
machine-readable JSON first, close that attachment, then attach again for
GWorld and the remaining Runtime Semantic Discovery. The second phase still
needs the retained Object Snapshot and current-invocation XeDecrypt recipe, but
must never repeat either complete registry walk.

## Decision

Production `run` and `sdk-dump` use two deliberate live phases:

```text
attach
  -> bootstrap
  -> one complete GNames Walk
  -> one complete GObjects Walk
  -> reflection declarations
  -> verify and emit the C++ SDK and SDK JSON
detach
reattach to the same PID
  -> reload and verify the SDK JSON
  -> verify the same module identity and capture provenance
  -> discover GWorld and requested runtime paths
  -> enrich the SDK JSON with Runtime Discovery records
detach
```

`LiveCapture` owns the first phase. It returns the detached SDK result and a
private current-session `RuntimeHandoff` containing the retained Object
Snapshot, accepted decrypt recipe, capture request, and provenance.
`LiveRuntimeCapture` owns the second phase. It accepts only a verified SDK JSON,
a fresh attached Memory Reader and module capture, the validated Pattern
Catalog, and that private handoff.

The `RuntimeHandoff` is intentionally not serialized. Its absolute object
addresses are ephemeral traversal state, not detached authority. The CLI must
select the same PID for the second attachment and the module identity and SDK
provenance must still agree. A mismatch fails closed. Live churn inside the
same process is handled by the existing bounded semantic validators; it never
authorizes a stale or default value.

On Windows, the CLI identifies the initial candidate with
`FindWindowW(L"UnrealWindow", null)` and obtains its PID with
`GetWindowThreadProcessId`. It then requires the expected readable
`TslGame.exe` module and matching PE identity before capture. Failure to obtain
or validate that window-derived PID fails closed; production semantic discovery
must not fall back to process-name enumeration or resident-memory ranking. The
validated PID, not a repeated window or process-name lookup, is pinned for the
second attachment.

The second phase may read retained object addresses but cannot initialize or
walk GNames or GObjects again. Runtime results continue to depend on the same
capture ID and accepted bootstrap/reflection records. The detached Offset
Generator remains non-attaching and consumes only the enriched SDK JSON.

Failure handling follows the phase boundary:

- failure before reflection capture produces no SDK presented as complete and
  writes an `sdk_capture` diagnostic;
- failure after SDK emission preserves the SDK and base JSON, writes a
  `runtime_reattach` diagnostic with `sdk_preserved = true`, and emits no stale
  runtime values; and
- the enriched JSON replaces the base JSON only after the requested runtime
  profile closes successfully.

## Consequences

- A valid SDK Dump survives GWorld or runtime-discovery failure.
- Process attachment is still an adapter concern, but the CLI now sequences
  two deep operations and the durable JSON seam between them.
- The exactly-once contract is about complete registry traversal per capture,
  not about the number of process handles.
- Same-PID and module/provenance gates are required because the handoff retains
  ephemeral addresses.
- Replay tests must cross a real JSON serialization/deserialization boundary
  and prove that phase two performs zero GObjects-array reads.

## Supersedes

This ADR supersedes ADR 0007 where ADR 0007 places Runtime Semantic Discovery
inside the first `LiveCapture` attachment and describes one detached result as
the sole live boundary. It also supersedes ADR 0009's ordering of GWorld before
reflection capture and its one-deep-module consequence. ADR 0007's one complete
GNames Walk, one complete GObjects Walk, retained-snapshot, explicit Memory
Transport, and detached generation rules remain accepted. ADR 0009's closed
authority model remains accepted.
