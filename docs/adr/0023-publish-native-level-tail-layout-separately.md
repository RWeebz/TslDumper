---
status: accepted
date: 2026-07-28
---

# Publish native Level-tail layout separately from reflected SDK declarations

## Context

The reflected `Engine.Level` aggregate ends at `UStruct::PropertiesSize`. Raw
SDK generation therefore renders the remaining bytes as padding and cannot
truthfully name an inline native array found after that boundary. The primary
Actor List does not solve this: it traverses a pointer-bearing Level member to
a separate native Actor Container and then an array within that container.

Consumers nevertheless need the distinct inline Level array commonly exposed
as `ActorsForGC`. Copying a known build offset into `Engine_classes.h`, treating
the padding as reflection authority, or aliasing it to the primary Actor Array
would violate ADRs 0009 and 0019.

## Decision

Add an optional `ActorGcList` Runtime Discovery Target with `ActorList` as its
prerequisite. After the primary Actor List is accepted, the detector scans only
aligned `TArray` headers in the bounded native Level tail from aligned reflected
`PropertiesSize` through the next `0x40` bytes. This bound is a capture policy;
no known `ActorsForGC` offset participates in enumeration or selection.

A candidate must have readable bounded array geometry and exact retained Actor
elements directly owned by the current Level. The same field, recipes, geometry,
and Actor identity set must survive two separated observations. Each epoch is
compared with an independently accepted primary Actor List, but equality,
overlap, subset, superset, disjointness, and order are evidence only. Exactly one
viable candidate is accepted. Multiple viable candidates are ambiguous; offset
order, proximity to `PropertiesSize`, familiar values, and cohort similarity do
not rank them.

Accepted evidence uses the distinct `ActorsForGc` runtime ID, `ActorGcArray`
path role, UObject-owned array geometry, and complete Raw/Xe pointer recipes.
Selected publication exposes `ACTOR_GC_LIST_RECIPE`; the runtime SDK companion
derives its `ActorsForGC` constant from that recipe. Omissions remain typed and
emit neither stale value.

Selected publication also writes a provenance-bound `-runtime-sdk.h` companion
that carries complete selected path edges, pointer recipes, and array geometry,
then derives the accepted native convenience fields from that typed evidence.
This header is a one-way compatibility view. Raw and canonical reflected SDK
headers remain unchanged and discovery never consumes the companion.

SDK index, Offset Manifest, and selected provenance schemas advance to 14, 7,
and 8 respectively. A schema-6 manifest may enter the existing explicit TUI
review migration because it already carries complete layout intent; older SDK
indexes and selected provenance require recapture or regeneration.

## Consequences

- `Engine_classes.h` continues to show padding where reflection has no property
  identity, while the runtime companion makes accepted native meaning explicit.
- Actor GC List capture requires a live primary Actor List but does not replace
  or redefine that primary traversal.
- Future builds may relocate the tail field without source or manifest numeric
  changes when the bounded semantic invariants remain unique.
- A build with no candidate or more than one candidate publishes a typed
  omission rather than choosing a plausible offset.

## Rejected alternatives

- **Hardcode `ActorsForGC = 0x358`** — rejected because a known current value is
  not current-invocation semantic authority.
- **Name the `Engine.Level` padding in the reflected SDK** — rejected because
  padding at or beyond `PropertiesSize` is not a reflected declaration.
- **Reuse `ACTORS_ARRAY`** — rejected because the primary array is reached
  through a different ownership and pointer boundary.
- **Choose the nearest or most similar valid tail array** — rejected because
  deterministic ranking does not resolve semantic ambiguity.
