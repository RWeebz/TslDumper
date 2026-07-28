# Runtime attachment, World selection, and catalog publication

**Date:** 2026-07-28

**Status:** Research and architectural recommendation only. No production code,
tests, configuration, or generated artifacts were changed.

## Executive answer

1. Picking the first non-null `UWorld` is not sufficient. A `UWorld` object
address and the module-relative encrypted `GWorld` storage (`UWORLD`) are
different facts. Production should accept exactly one catalog-authorized
storage whose current-invocation Xe-decoded value is an exact retained
`/Script/Engine.World` identity; zero and multiple viable storages must remain
fail-closed.
2. Windows does not require a process handle to be closed specifically after
the SDK Dump. The current detach is an intentional product/ownership boundary,
not an OS requirement. It makes the SDK durable before volatile runtime work,
keeps the TUI detached, and forces a fresh same-process/module/provenance gate.
3. `XeDecrypt`, `GNames`, `CHUNK_SIZE`, and `GObjects` are already discovered
*before* the SDK can be captured. Only `GWorld` and World-rooted targets belong
to the second live phase. The TUI can show the four bootstrap facts as read-only
before continuing and show `GWorld` as pending, then reopen a detached result
view after runtime discovery.
4. The missing Core symbols in `output/selected-offsets.rs` are a publication
omission, not failed discovery. The current `sdk-index.json` contains unique
accepted evidence for all five Core outputs, but the selector workflow invokes
only the selected publisher. The recommended fix is to publish `offsets.rs`
and `selected-offsets.rs` as separate, same-capture siblings, optionally with a
small namespaced facade. Do not copy Core values into the selected catalog.

## What the current output proves

The present output has `sdk-index.json` and `selected-offsets.rs`, but no
`offsets.rs`. The selected Rust file declares its artifact kind in its first
line and already contains reflected aliases and accepted runtime recipes
([selected-offsets.rs](../../output/selected-offsets.rs#L1),
[selected-offsets.rs](../../output/selected-offsets.rs#L44),
[selected-offsets.rs](../../output/selected-offsets.rs#L65)). Its companion is
selected-provenance schema 8 under current-invocation semantic authority
([selected-offsets-provenance.json](../../output/selected-offsets-provenance.json#L2)).

All five Core facts are nevertheless unique in the current index:

| Core output | Current accepted value | Index evidence |
|---|---:|---|
| `XENUINE_DECRYPT` | `0x1047DA28` routine-storage RVA | [sdk-index.json](../../output/sdk-index.json#L2070908) |
| `GNAMES` | storage RVA `0x12082ED0` | [sdk-index.json](../../output/sdk-index.json#L2070969) |
| `CHUNK_SIZE` | `0x41C8` entries | [sdk-index.json](../../output/sdk-index.json#L2070977) |
| `GOBJECTS` | array-storage RVA `0x11DBACE0` | [sdk-index.json](../../output/sdk-index.json#L2071116) |
| `UWORLD` | module RVA `0x11DFA228` | [sdk-index.json](../../output/sdk-index.json#L2071493) |

This separation follows the code. The fixed `--generate` branch calls
`runtime_publication::generate_artifacts_with_candidates` and publishes the
fixed Core pair ([main.rs](../../src/main.rs#L456),
[main.rs](../../src/main.rs#L487)). The interactive selector branch instead
chooses `selected-offsets.rs` and calls only
`selected_publication::generate_artifacts`
([main.rs](../../src/main.rs#L519), [main.rs](../../src/main.rs#L585)). Its log
message says the selected catalog was published separately from the Core
Catalog, but in this branch “separately” describes the artifact contract; it
does not mean the Core files were also produced ([main.rs](../../src/main.rs#L593)).

The fixed resolver already consumes the same index records, requires unique
Decrypt/GNames/GObjects/GWorld outcomes, and derives `CHUNK_SIZE` from the
accepted GNames evidence ([runtime_publication.rs](../../src/runtime_publication.rs#L470)).
Its renderer emits exactly the five Core symbols
([runtime_publication.rs](../../src/runtime_publication.rs#L1639)), and its
writer uses the fixed sibling filenames `offsets.rs` and
`offsets-provenance.json` ([runtime_publication.rs](../../src/runtime_publication.rs#L2166)).

## Why “first non-null UWorld” is the wrong predicate

There is no useful equivalence between “a non-null World object exists” and
“this storage is the consumer's `UWORLD`.” Epic's engine model explicitly
tracks Worlds through `FWorldContext` as Worlds are brought up, destroyed, and
changed; it also permits more than one context and updates the current World
during travel ([Epic `FWorldContext`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/FWorldContext)).
Epic also defines distinct World purposes including `Game`, `PIE`, preview,
`Inactive`, and untyped vestigial Worlds
([Epic `EWorldType::Type`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Engine/EWorldType__Type?lang=en-US)).
Those upstream facts explain why non-nullness and iteration order are not
semantic selection rules. They are not used as target-build layout authority.

The repository's stronger predicate is:

1. Build the set of exact retained objects whose class pointer is the captured
   `/Script/Engine.World` class ([gworld.rs](../../src/gworld.rs#L58)).
2. Enumerate only storage RVAs decoded from authorized GWorld direct-store
   patterns on the production path ([gworld.rs](../../src/gworld.rs#L231),
   [gworld.rs](../../src/gworld.rs#L257)).
3. Read each storage successfully, apply the current-invocation Xe recipe, and
   require the decoded value to be one exact retained World identity. A raw
   World pointer is diagnostic and is not accepted for the production
   `UWORLD` contract ([gworld.rs](../../src/gworld.rs#L273),
   [gworld.rs](../../src/gworld.rs#L298)).
4. Canonicalize duplicate sites that identify the same storage, then require
   exactly one distinct viable storage/recipe. Multiple viable stores are
   ambiguous, not an invitation to take the first
   ([gworld.rs](../../src/gworld.rs#L351)).
5. Run the requested World-rooted validators after selection. Downstream Actor
   or ownership readiness determines target outcomes; it should not silently
   rank two otherwise viable GWorld storages unless a new reviewed semantic
   rule explicitly changes that contract.

The full GObjects walk is therefore necessary to establish exact World
identity, but it cannot alone recover the module storage RVA. The code also
guards the walk against concurrent slot churn by reading each pending item slot
again and rejecting a changed mapping as `SlotUnstable`
([objects.rs](../../src/objects.rs#L729), [objects.rs](../../src/objects.rs#L790)).

## Detach versus retain

### What Windows requires

`OpenProcess` returns a handle with requested rights checked against the target
process security descriptor, and Microsoft requires it to be closed when the
caller is finished—not at a prescribed SDK phase
([Microsoft `OpenProcess`](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-openprocess)).
`CloseHandle` invalidates that handle and decrements the kernel object's handle
count; closing a process handle does not terminate the target process
([Microsoft `CloseHandle`](https://learn.microsoft.com/en-us/windows/win32/api/handleapi/nf-handleapi-closehandle)).
The repository requests only `PROCESS_QUERY_LIMITED_INFORMATION |
PROCESS_VM_READ`, owns the handle in `ProcessMemory`, and closes it exactly once
through `Drop` ([memory.rs](../../src/memory.rs#L653),
[memory.rs](../../src/memory.rs#L772)).

Therefore either retaining the handle for more reads or closing and reopening
it can be mechanically valid. Keeping it open extends resource/right lifetime;
closing it reduces that lifetime and makes ownership explicit. Neither choice
freezes game memory. `ReadProcessMemory` copies one requested accessible range
and may fail when that range is inaccessible; it does not promise a coherent
snapshot across multiple calls
([Microsoft `ReadProcessMemory`](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-readprocessmemory)).
The last sentence is an inference from the documented per-call contract and is
why the repository uses explicit stability and multi-epoch predicates.

### Why this repository deliberately detaches

ADR 0013 makes successful declarations durable before GWorld/runtime failures
can occur and requires the first attachment to end before the second phase
([ADR 0013](../adr/0013-sdk-first-runtime-reattach.md#L25)). The first phase
emits and reloads the JSON, invokes the detached decision/TUI, and only then
opens a fresh attachment ([main.rs](../../src/main.rs#L791),
[main.rs](../../src/main.rs#L830), [main.rs](../../src/main.rs#L876),
[main.rs](../../src/main.rs#L899)). The private handoff retains provenance,
the decrypt recipe, and the Object Snapshot, but no `MemoryReader`
([live_capture.rs](../../src/live_capture.rs#L36)). The second deep module
verifies the reloaded SDK, capture provenance, module identity, catalog, and
decrypt recipe before GWorld discovery and never repeats a registry walk
([live_capture.rs](../../src/live_capture.rs#L410),
[live_capture.rs](../../src/live_capture.rs#L461)).

This boundary has real value, but detach/reattach is not itself a freshness
guarantee. If the operator leaves the TUI open, retained object addresses can
churn; ADR 0017 already requires fail-closed recapture in that case
([ADR 0017](../adr/0017-tui-selected-runtime-discovery-targets.md#L57)).

There is also a process-instance identity edge worth tightening. Microsoft
documents that a process handle remains valid until closed even after the
process terminates, whereas a PID is valid only for the lifetime of the process
([Microsoft Process Handles and Identifiers](https://learn.microsoft.com/en-us/windows/win32/procthread/process-handles-and-identifiers)).
The current second phase pins a numeric PID and checks module/capture identity
([main.rs](../../src/main.rs#L788), [main.rs](../../src/main.rs#L899),
[main.rs](../../src/main.rs#L1194)). **Inference:** if the game exits, an
identical build is relaunched, and the numeric PID is reused, PID plus module
identity is weaker than a process-instance identity. A future design should
either retain a lightweight process-identity/liveness handle across the TUI or
persist and compare a non-reused process-instance token, while still releasing
the `PROCESS_VM_READ` attachment. This matters for the driver transport too,
where memory reads are keyed by PID rather than by the user-mode process handle.

## Recommended TUI and attachment state machine

Keep the TUI session continuous if desired, but do not equate the TUI lifetime
with one continuously open memory attachment:

```text
attach A
  bootstrap XeDecrypt/GNames/CHUNK_SIZE/GObjects
  one complete GNames walk + one complete GObjects walk
  capture reflection; publish SDK + base sdk-index
detach A (optionally retain only a process-instance identity lease)
  TUI selection mode
    show four bootstrap Core facts as read-only accepted evidence
    show UWORLD and selected runtime targets as pending
    save dependency-closed intent, never live addresses
attach B to the same process instance
  recapture and verify module identity + SDK provenance
  discover unique GWorld; run selected targets once
detach B
  transactionally publish enriched sdk-index
  publish fixed Core pair and selected pair from the same snapshot
  TUI result-review mode over detached artifacts
```

This preserves ADR 0017's rule that the TUI does not direct individual reads
while attached ([ADR 0017](../adr/0017-tui-selected-runtime-discovery-targets.md#L26),
[ADR 0017](../adr/0017-tui-selected-runtime-discovery-targets.md#L46)). It also
corrects the mental model: the four bootstrap items are evidence the TUI may
display, not selectable post-SDK discoveries. `GWorld` is the only Core item
that becomes accepted during phase B.

## Publication recommendation

ADR 0016 defines the fixed Core Catalog as exactly the five top-level outputs
and requires transactional publication with typed GNames/GObjects recipes
([ADR 0016](../adr/0016-layer-core-offsets-and-runtime-enrichment.md#L15)).
The selected publisher is intentionally a different authority artifact
([selected_publication.rs](../../src/selected_publication.rs#L1)). ADR 0018
explicitly rejected merging the fixed Core Catalog into selected output because
that blurs the authority/publication contracts
([ADR 0018](../adr/0018-persist-selected-offset-layout.md#L122)).

Options:

| Option | Assessment |
|---|---|
| Copy the five Core values/recipes into `selected-offsets.rs` | Reject. It duplicates values and types, weakens the provenance bijection, and contradicts the accepted separation. |
| Make `selected-offsets.rs` directly `include!` or glob-re-export `offsets.rs` | Not preferred. It makes a selected artifact depend on a sibling, risks type/name collisions, and can compose artifacts from different captures after partial replacement. |
| Publish `offsets.rs` and `selected-offsets.rs` side by side from the same enriched `SdkSnapshot` | **Recommended.** The existing public Core resolver can consume the current index immediately; no additional attachment or discovery is needed. Validate identical build/capture IDs and stage/promote both provenance-bound artifact sets together. |
| Add a generated composition facade | Optional consumer convenience. A `catalog.rs` can expose `core` and `selected` as separate namespaces without copying authority-bearing values. Generate it only after verifying both companion provenances have the same build/capture identity, and promote all files atomically. Avoid glob re-exports. |

The immediate workflow defect is thus simple: the successful selected route has
enough evidence to resolve the Core Catalog, but never calls its publisher. The
log should either say clearly that no fixed Core artifact was emitted, or the
workflow should actually emit the same-capture fixed siblings before claiming
the separation.

## Decisions to pressure-test before implementation

1. Is the desired consumer contract one import path, or literally one physical
   Rust file? The former is satisfied by a namespaced facade without merging
   authority artifacts.
2. Must Save-only produce a Core Catalog? It cannot produce `UWORLD` before the
   second attachment, so the honest answer is no unless GWorld discovery is
   moved earlier and the ADR boundary is changed.
3. Should runtime-result review return to the same TUI process after attachment
   B, or is a command summary sufficient? A detached result screen preserves
   current safety semantics.
4. What process-instance token closes the PID-reuse gap for both process and
   driver transports?
5. Are Core and selected publications one all-or-nothing transaction, or may a
   valid Core pair survive a selected-publication failure? The answer determines
  the staging/promote coordinator and must be explicit.
