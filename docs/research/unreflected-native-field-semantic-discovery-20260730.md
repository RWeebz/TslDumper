# Semantic discovery of useful unreflected native fields

**Date:** 2026-07-30
**Question:** If reflection exposes an anonymous gap rather than a property, how
can a useful native field and its usage be recovered without already knowing its
offset?
**Worked example:** the current `UWorld` Level mirror and the
`ULevel -> Actor Container -> Actor Array` path.

## Executive answer

An SDK `pad_*` range means only that the captured reflection walk supplied no
accepted property declaration for those bytes. The generator reads the
aggregate's `UStruct::PropertiesSize` and `ChildProperties`, then renders every
uncovered interval as padding; it does not prove that the interval is unused
([reflection capture](../../src/sdk_dump.rs#L541),
[padding renderer](../../src/sdk_dump.rs#L1516)).

Consequently, an unreflected slot is never named from its position or current
contents. It is only a **bounded candidate location**. Its role is established
by a complete semantic path:

```text
exact reflected aggregate and occupied intervals
  -> aligned slots outside every reflected interval
  -> Raw and Xe decoding candidates
  -> bounded container/layout grammar
  -> exact retained GObjects identities
  -> role-specific ownership and ordering invariants
  -> exactly one complete surviving path
  -> typed path publication with candidate accounting
```

This is the repository's authority boundary: current-invocation reflection and
runtime object state may select a result, while equality to a known number,
pointer plausibility alone, old output, Ghidra, or Cheat Engine may not
([authority invariant](../CONTEXT.md#L45)).

## Corrected current-build result

The generated build is `v2607.1.2.3`, PE timestamp `0x6A6366E0`, image size
`0x19E44000` ([artifact identity](../../output/2607.1.2.3/selected-offsets-discovery-report.json#L3)).
Its reflected `UWorld` declaration contains:

```text
0x750..0x75F  TEncryptedObjectPtr<ULevel> CurrentLevel
0x760..0x7DF  unreflected generated padding
0x7E0..       UAvoidanceManager* AvoidanceManager
```

Those boundaries come directly from the generated current-build declaration
([`UWorld` layout](../../output/2607.1.2.3/DUMP/Engine_classes.h#L9498)). Thus
`0x7D8` is inside an unreflected interval; that fact alone says nothing about
its meaning.

### Current-session live observation

Read-only live sampling of `TslGame.exe` PID `35564` produced the following
primary observation for this same build:

- across five samples, `UWorld+0x750` and `UWorld+0x7D8` contained the identical
  encrypted qword;
- Xe decoding either qword produced the same `ULevel`,
  `0x24AA433E400`;
- both routes reached the same Xe-decoded native container at
  `ULevel+0x50`, `0x24B0330DFA0`;
- its raw array header produced Data `0x24AA114F340`, Count `129`, Capacity
  `204`; and
- all 32 sampled raw array elements were valid Actor pointers.

The absolute addresses and PID are ephemeral research evidence, not detached
offset authority. The proper conclusion is:

- `0x750` remains the exact reflected `CurrentLevel` authority;
- `0x7D8` is a **live-validated compatibility mirror for this build and tested
  state**; and
- equality during lobby/match travel, streaming changes, and teardown has not
  yet been proved, so the two coordinates must not yet be described as
  permanently interchangeable fields.

This corrects the earlier claim in
[`uworld-localplayers-actors-offset-discovery-20260730.md`](uworld-localplayers-actors-offset-discovery-20260730.md#external-consumer-audit)
that external `CURRENT_LEVEL = 0x7D8` was stale and should urgently be replaced.
The current external consumer reads that coordinate and Xe-decodes it
([constant](../../../external/src/game/address.rs#L12),
[consumer](../../../external/src/game/mod.rs#L1552)); the current session proves
that operation works in the sampled state.

### The accepted Actor path remains independently derived

The accepted generated recipe is:

```text
UWorld + 0x750              --Xe--> exact ULevel
ULevel + 0x50               --Xe--> native Actor Container
Actor Container + 0x0       --Raw--> Actor TArray header
  Data +0x0, Count +0x8, Capacity +0xC; Raw Actor elements
```

The typed result is recorded in
[`selected-offsets.rs`](../../output/2607.1.2.3/selected-offsets.rs#L355) and in
the separate native runtime layout
([runtime SDK](../../output/2607.1.2.3/selected-offsets-runtime-sdk.h#L19)).
The current generated `ULevel` has an unreflected range beginning at `0x50`
([`ULevel` layout](../../output/2607.1.2.3/DUMP/Engine_classes.h#L5403)).

Knowing that `UWorld+0x7D8` mirrors the Level pointer does **not** derive
`ULevel+0x50`. They are different objects, candidate spaces, and semantic
edges. The `+0x50` edge is accepted only because that Level-relative candidate
independently closes the Actor Container, array geometry, exact Actor identity,
`WorldSettings` head, and direct-Level-ownership predicates
([native candidate branch](../../src/runtime_offsets.rs#L656),
[primary-array predicate](../../src/runtime_offsets.rs#L1739)).

## Reusable discovery algorithm

### 1. Establish the reflected boundary

Capture the exact aggregate, its superclass size, total reflected size, and all
property intervals. `unreflected_qword_offsets` starts at aligned superclass
size, stays inside aggregate size, and emits only eight-byte slots that do not
overlap any captured property
([implementation](../../src/runtime_offsets.rs#L1786)). This converts a large
object into a finite search envelope without assigning names to gaps.

For a known reflected role such as `CurrentLevel`, the reflected declaration is
the primary anchor. A search for mirrors may compare other bounded `UWorld` gap
slots against that role, but equality is diagnostic evidence until lifecycle
and consumer semantics are proved.

### 2. Enumerate pointer interpretations

For each nominated qword, read its stored value and try every supported pointer
recipe, currently Raw and Xe. Canonicality is an inexpensive rejection test,
not semantic acceptance. For Actor discovery, each canonical decoded target is
tested as a possible native container
([candidate decoding](../../src/runtime_offsets.rs#L688)).

### 3. Enumerate bounded structural grammars

Do not assume that readable native memory uses the familiar layout. The Actor
detector enumerates Data, Count, and Capacity positions over an aligned 16–64
byte header span, rejecting overlaps and layouts that do not begin at the
candidate header
([header bounds](../../src/runtime_offsets.rs#L5054),
[layout enumeration](../../src/runtime_offsets.rs#L5504)). For every layout and
Raw/Xe data-pointer recipe it requires:

```text
Data is canonical
Count > 0
Count <= Capacity
Capacity <= the explicit runtime safety bound
```

These conditions establish an array-shaped candidate, not an Actor Array
([geometry predicates](../../src/runtime_offsets.rs#L5118)).

### 4. Close exact object semantics

Read exactly `Count` qwords and try one Raw/Xe recipe for the complete element
cohort. Every non-null value must be canonical and resolve through the retained
GObjects snapshot to an exact Actor-derived class identity. Null tombstones and
duplicate pointers remain explicit accounting; tombstones are bounded and at
least one non-null Actor is required
([element validation](../../src/runtime_offsets.rs#L5183)).

The primary Level list has stronger discriminators:

- every retained Actor's direct `Outer` is the current exact `ULevel`; and
- element zero is an exact retained `Engine.WorldSettings` whose direct
  `Outer` is that Level
  ([primary selection](../../src/runtime_offsets.rs#L1739)).

These downstream facts give `ULevel+0x50` its Actor Container meaning. The gap
does not.

### 5. Require uniqueness and preserve failures

Exactly one complete World-to-Actor-Array traversal must survive. Zero
candidates yields `missing`; multiple complete candidates yield `ambiguous`;
read failure and unsupported envelopes remain separate outcomes. None emits a
selected value
([outer selection](../../src/runtime_offsets.rs#L825),
[outcome policy](../CONTEXT.md#L1220)).

Candidate accounting must retain `examined`, `viable`, and `accepted`, plus the
semantic anchors and validation sample counts
([provenance contract](../CONTEXT.md#L1248)). The current artifact records
`117 examined / 1 viable / 1 accepted`, 128 exact Actor identities, one
tombstone, an exact `WorldSettings` head, and 128/128 direct-Level ownership
([current evidence](../../output/2607.1.2.3/selected-offsets-discovery-report.json#L373)).

### 6. Publish the traversal, not a flattened number

A useful native result includes the source and destination roles, relative
location, pointer recipe, transition kind, and complete array geometry. Actor
Container and Actor Array are deliberately separate edges
([typed-recipe decision](../adr/0015-typed-runtime-path-artifacts.md#L14)).

This also explains the external compatibility naming. External
`ACTORS_ARRAY = 0x50` is consumed as `current_level + 0x50`, Xe-decoded, and
then treated as the TArray header
([constant](../../../external/src/game/address.rs#L17),
[container read](../../../external/src/game/mod.rs#L2042),
[header consumption](../../../external/src/game/mod.rs#L2135)). In the typed
Dumper vocabulary that `0x50` is `ACTOR_CONTAINER`; `ACTORS_ARRAY` is `0x0`
inside the decoded container.

## Read-only Cheat Engine to Ghidra handoff

The live and static tools answer different questions:

1. **Live nomination and temporal probes:** use read-only Cheat Engine reads to
   sample every bounded candidate, compare Raw/Xe interpretations, and exercise
   the complete semantic path over multiple observations and game states.
2. **Static usage recovery:** in the matching Ghidra program, inspect references,
   instructions, and decompiler data flow for code that reads or writes the
   candidate displacement. Trace the base register back to the owning
   `UWorld`/`ULevel`, record operand width and pointer transformation, and trace
   the result forward to its consumers.
3. **Cross-check:** require matching static/live image identity and use the
   static result to design a closed candidate grammar or an additional
   post-selection invariant. Then rerun current-invocation semantic selection.

The repository explicitly treats both tools as read-only research instruments:
their observations can design invariants and post-selection assertions, but
production cannot consume their addresses or values
([research-tool policy](../CONTEXT.md#L1288)). The build-refresh procedure
likewise starts from semantic consumers/data flow in Ghidra and performs only
bounded independent confirmation in Cheat Engine
([static recovery](../../.agents/skills/refresh-tslgame-version/references/mcp-build-refresh-walkthrough.md#L151),
[live validation](../../.agents/skills/refresh-tslgame-version/references/mcp-build-refresh-walkthrough.md#L264)).

For the `0x7D8` mirror specifically, the missing static/lifecycle proof is:

- which current-build instructions read and write `UWorld+0x7D8`;
- whether they intentionally duplicate `CurrentLevel` or represent another
  native role that happens to be equal now;
- update ordering relative to `UWorld+0x750`; and
- behavior through travel, streaming, and teardown.

Until those questions close, the mirror is useful compatibility evidence but
not a second reflected declaration or a permanently equivalent fallback.

## Conservative consumer behavior

If a consumer deliberately supports both current-build coordinates, it should
validate the complete downstream path rather than choose the first non-null
decode:

| Observation | Result |
|---|---|
| Both decode to the same exact Level and the Actor path closes | Use the common Level; record agreement. |
| Only one closes the exact Level and Actor predicates | Use it only under an explicit build-scoped compatibility policy; record the failed coordinate. |
| Both close but produce different Levels | Transitional/ambiguous; discard the snapshot and retry from GWorld. |
| Neither closes | World-dependent state is unavailable. |

Publication has a stricter rule: two independently viable semantic candidates
remain ambiguous unless the authority model explicitly defines one as the
reflected primary and the other as a separately validated compatibility mirror.
Equal values alone may not break that tie
([known-value policy](../CONTEXT.md#L1288)).

## Failure matrix

| Observation | Required outcome | Forbidden shortcut |
|---|---|---|
| Gap candidate is unreadable or no candidate closes the role | `read_failed` or `missing`; emit no value. | Reuse an old offset or external constant. |
| Raw/Xe decode is canonical but downstream structure fails | Reject the candidate. | Treat canonicality as identity. |
| Header looks like a TArray but an element is not an exact Actor | Reject the candidate. | Accept a plausible majority. |
| Actor cohort lacks an exact WorldSettings head or direct Level ownership | Reject it as the primary Actor Array. | Select by count, field order, or proximity. |
| Two complete Level/container/array paths survive | `ambiguous`; emit no value. | Pick the familiar or lower offset. |
| `0x750` and `0x7D8` decode differently during a transition | Invalidate the World-dependent snapshot and retry from GWorld. | Keep the last good Level or first non-null result. |
| Current-build lifecycle testing no longer shows mirror equality | Withdraw the compatibility claim for that state/build. | Assume the five earlier samples are timeless. |

## Evidence ledger

| Claim | Primary evidence | Confidence |
|---|---|---|
| Generated padding means “no reflected declaration covered these bytes,” not “unused” | SDK capture and padding renderer in [`src/sdk_dump.rs`](../../src/sdk_dump.rs#L541) | High |
| Current reflected `CurrentLevel` occupies `0x750..0x75F`; `0x7D8` lies in `pad_760[0x80]` | [Current generated `UWorld`](../../output/2607.1.2.3/DUMP/Engine_classes.h#L9498) | High, build-specific |
| `0x750` and `0x7D8` held the same encrypted qword and decoded to the same Level across five samples | Current-session read-only CE observation, PID 35564 | High for the sampled state; lifecycle equivalence unproved |
| Both sampled Level routes reached the same `+0x50` container and raw 129/204 TArray; 32/32 sampled elements were valid | Current-session read-only CE observation | High for the sampled state |
| Actor Container `+0x50` is independently selected from bounded Level candidates | [`discover_actor_array_from_world`](../../src/runtime_offsets.rs#L656) | High |
| Exact Actor membership, WorldSettings head, and direct Level ownership define the primary list | [`src/runtime_offsets.rs`](../../src/runtime_offsets.rs#L1739) and [current report](../../output/2607.1.2.3/selected-offsets-discovery-report.json#L373) | High |
| Current detached recipe is `0x750` Xe -> `0x50` Xe -> `0x0` Raw, Data/Count/Capacity `0/8/C`, Raw elements | [Generated recipe](../../output/2607.1.2.3/selected-offsets.rs#L362) | High, build-specific |
| The prior “external 0x7D8 is stale” conclusion is superseded | Current-session live observation recorded above | High for this build/session |

## Rule worth retaining

```text
unknown reflected gap
  + bounded nomination
  + proven pointer recipe
  + proven container grammar
  + exact retained identities
  + role-specific ownership/order
  + temporal evidence
  + exactly-one complete path
= a discovered native role
```

If no candidate closes all predicates, the result is missing. If more than one
does, the result is ambiguous. A familiar offset, equal qword, canonical
pointer, or readable array is never sufficient by itself.
