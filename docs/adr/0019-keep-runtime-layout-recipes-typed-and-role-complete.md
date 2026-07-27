---
status: accepted
date: 2026-07-27
---

# Keep runtime layout recipes typed and role-complete

## Context

A consumer-style `Sdk` namespace was proposed with flat constants for GObjects,
GNames, UObject, and reflection layout. Read-only research against the currently
inspected TslGame image found that the table combines four different kinds of
information:

- build-relative registry locations;
- layout members and their decoding programs;
- reflection roles whose meaning needs role-specific proof; and
- operational safety limits.

That flattening hides distinctions that are required for a correct walk. The
current image stores an Xenuine-decoded GObjects array root, while each
`FUObjectItem` contains a raw UObject pointer. Core UObject words then require
their own field-specific bit-mix transforms. Treating all three boundaries as
one `GObjectsArrayEncoding` or `FUObjectItemObjectEncoding` is therefore unsafe.

The same investigation found role inversions that look plausible numerically.
`UStruct.Children` is at `+0x70` and `UStruct.PropertyLink` is at `+0x58` for the
inspected image, not the reverse. Live UFunction samples show the function flag
bitset at `+0xE8`; `+0x124` is a small parameter-related field. UEnum entries
store the name index in the first FName word, while the current semantic selector
hardcodes the second word. A flat table cannot express the proof behind those
roles or the complete address-selected UProperty offset-decoder program.

ADR 0014 deliberately preserves two authority models. The exact-identity
build-pinned route may use one reviewed source definition after its full identity
gate. The semantic-discovery route may accept only current-invocation decoded
candidates with exactly-one live validation. Research observations can improve
definitions, fixtures, and validators but cannot become semantic authority.

## Decision

Dumper will retain typed, role-complete recipes as its internal and detached
contracts. A consumer-style flat layout table is a research oracle or a one-way
rendered compatibility view; production discovery and walking never read it as
configuration or authority.

The GObjects capture module owns the complete operation from registry-root
resolution through metadata checks, slot traversal, per-item UObject-pointer
decoding, UObject capture, stability checks, and terminal accounting. Its input
separates:

1. the registry storage/count/root-decoding recipe;
2. a nested GObjects Item Layout containing stride, UObject-pointer member and
   decoding, plus an optional consumed slot-identity member;
3. the complete UObject layout and field-specific transforms; and
4. a source-owned Capture Safety Policy.

No generic `GObjects encoding` exists. For the reviewed current build the array
root is Xenuine-decoded and item UObject pointers are Raw. A serial member may be
used for before/after slot-stability evidence once its semantics are validated;
it is not promoted to a top-level generated constant merely because an integer
was observed at the proposed location.

`MaximumObjects` and `MaximumNameLength` belong to Capture Safety Policy rather
than a layout or authority record. The current-build policy may adopt four
million reported object slots and 1024 bytes of name payload only together with
checked arithmetic, bounded windowing, deterministic accounting, and allocation
and corruption tests. These limits do not select a candidate and are not
published as engine facts.

Reflection layout remains a collection of consumed semantic roles. Each role is
nominated by a relevant decoded instruction shape and selected by role-specific
live invariants. In particular:

- UEnum name-word orientation is supplied by the already accepted UObject/FName
  layout and is replayed against live-shaped enum entries; it is never locally
  hardcoded from numeric expectations.
- UFunction flags are validated as function flags across a varied UFunction
  cohort. A native executable pointer may strengthen that validation, but the
  native member is persisted as layout only if a production consumer reads it.
- `UStruct.Children` and `UStruct.PropertyLink` remain distinct roles even when
  some classes expose the same head pointer. The reflection walker consumes the
  mixed child chain; property-link geometry is added only if a concrete consumer
  needs it.
- UProperty's encrypted offset is represented by the complete decoded
  address-selected program. The displacement of one selector instruction is
  evidence about that program, not a UProperty member offset.
- Type-specific data beginning at a shared UProperty location is not named
  generic `Metadata`.

Both authority routes assemble the same typed capture inputs but obtain them
differently. Build-pinned capture updates its one reviewed definition and frozen
fixtures only behind the exact identity gate. Semantic discovery passes its
accepted FName orientation and typed layout candidates through the validator;
no pinned number, research observation, or compatibility table can rank or
rescue a candidate.

Adding item-pointer decoding or slot identity to detached evidence is a schema
change. Older artifacts are rejected with a recapture diagnostic; they are not
silently completed with `Raw` or another default. A compatibility adapter may
render accepted recipes into external flat names after capture, but the adapter
is one-way and cannot feed discovery.

## Consequences

The walker receives enough information to distinguish a bad registry-root
decode, a bad item-pointer decode, a bad UObject field transform, and a slot
that changed during capture. Its public interface stays small because callers
request one accounted capture rather than coordinating individual memory reads.

Semantic fixtures must cover relocation, zero/one/multiple candidates, a
live-shaped UEnum entry whose companion word is also a small valid name ID, and
UFunction samples where the unrelated `+0x124` value appears plausible. Pinned
fixtures must cover the root-Xenuine/item-Raw distinction and corruption at
each boundary. Raising safety limits requires stress and overflow coverage.

The reviewed current-build definition must correct the consumed reflection
roles before it can be treated as an accurate definition of that build. The
semantic selector must independently derive and validate the same roles; the
build-pinned correction is never its fallback.

## Rejected alternatives

- **Use the flat `Sdk` namespace as the single runtime configuration** — rejected
  because it conflates root, item, field-transform, role, and policy boundaries.
- **Treat every GObjects-related pointer as Xenuine** — rejected by the reviewed
  image's raw item pointers and because future builds may vary each boundary
  independently.
- **Keep the current hardcoded enum word and UFunction flag offset** — rejected
  because live-shaped evidence falsifies both and the constants bypass the
  semantic role-selection contract.
- **Add every observed field to the persistent schema** — rejected because
  observation without a consumer and role-specific invariant deepens neither
  the module nor its evidence.
- **Default missing new recipe fields while reading old artifacts** — rejected
  because it would reconstruct authoritative capture behavior from an
  unvalidated assumption.
