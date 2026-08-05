---
status: accepted
date: 2026-07-28
---

# Publish external-consumer coverage and the primary Actor List native layout

## Context

ADR 0026 combines Core, Core Supporting, and selected output in one
transaction. ADR 0023 adds a provenance-bound runtime SDK companion for the
separate Actor GC List. The reviewed external consumer still has a 44-symbol
flat table whose names conflate typed recipes, reflected Property Offsets,
native Runtime Offsets, deterministic compositions, and unresolved historical
values.

The accepted primary Actor List is especially easy to misuse. A Level member
stores an encoded address of a separate native Actor Container; the Actor Array
header then lives at a container-relative field. Publishing only the first
location in the runtime SDK companion hides the array header geometry and makes
the native allocation look like an inline reflected Level field. Selecting
Root Component also closes Actor List as a prerequisite, but the prior selected
publication embedded that prerequisite inside the Root Component recipe instead
of publishing one independently consumable Actor List item.

## Decision

Schema-9 Offset Manifests may carry an optional **External Consumer Coverage
Contract**. The reviewed version-one contract is a complete, closed inventory
of the 44 audited legacy symbols. It contains semantic names and typed mappings
only. Numeric offsets, RVAs, addresses, pointer recipes, accepted values, and
previous results are invalid as publication intent.

Each mapping is one of Core, Core Supporting, GObjects Reflection, Runtime
Semantic Discovery, deterministic composition, an explicit compatibility
mapping, or a typed unresolved Runtime Discovery requirement. Unknown,
missing, duplicate, or changed mappings fail validation. The legacy GNames
scalar maps to the complete `GNAMES` recipe and its separately validated inner
checkpoint; `GNAMES_PTR_READ` maps to the typed recipe's derived
chunks-pointer member-offset projection; `LOCAL_PLAYER`
maps to the canonical `LOCAL_PLAYERS` array; the flattened Actors entry maps to
the complete Actor List split; and `MESH_3P` maps to `MESH_3P_WEAPON`.

Accepted UObject name identity is published as the `OBJECT_ID` Core Supporting
projection. It is derived from, and validated against, the accepted
`DecryptNameIndex` input member in the same catalog. It cannot feed bootstrap or
be supplied independently.

The current deferred Bone Array, Component To World, Actor Root Component
Position, Component Velocity, and Trajectory Gravity requirements remain typed
unresolved coverage outcomes. They emit no Rust or C++ placeholder. The
Discovery Report records their non-unique status, missing Runtime Semantic
Discovery authority, and diagnostic.

Runtime target dependency closure is publication closure. Every accepted target
in the expanded publication selection receives one standalone recipe item.
Dependent recipe items store their direct target dependencies and only their
own discovery paths; they do not copy prerequisite paths. Consequently Root
Component and Actor GC List both reference one `ACTOR_LIST_RECIPE`, and Local
Pawn and Camera Manager reference one `PLAYER_CONTROLLER_RECIPE`.

The runtime SDK companion derives a packed target-memory `ActorArrayHeader`, a
native Actor Container prefix, pointer-recipe metadata, and a Level storage view
from the single accepted Actor List recipe. Generated member placement follows
the accepted data/count/capacity geometry, and data-pointer and element-pointer
decoding remain independent. The Level view names storage for a Raw/Xe-decoded
target address; it never declares an inline Actor array or changes raw or
canonical reflected headers.

Combined selected provenance advances to schema 10 and the selected Discovery
Report advances to schema 4. Both retain the External Consumer Coverage
mapping, build identity, and capture ID inside the existing four-file
transaction. Older documents require regeneration rather than default-filled
coverage or dependency metadata.

## Consequences

- One report distinguishes every accepted external dependency from all five
  intentionally unresolved requirements.
- Compatibility mappings remain one-way consumer guidance and never become
  discovery input or canonical names.
- Root Component selected without an explicit Actor List selection still emits
  the complete Actor List aliases, recipe, provenance, and C++ native view once.
- Generated Rust and C++ mechanically expose the primary Actor List contract
  without relabeling Level padding as GObjects Reflection.
- Reviewed Build-Pinned SDK Authority cannot publish this complete runtime
  coverage contract.

## Verification

Acceptance crosses the selected-publication seam and proves the complete
44-entry contract, exact generated symbol/provenance agreement, five typed
omissions, dependency-only Actor List publication and deduplication, Rust and
C++ compilation, typed array geometry, build/capture matching, and four-file
rollback. Detector-level relocation, Raw/Xe variation, ambiguity, lifetime
stability, and Actor GC separation remain enforced by their existing module
tests.

## Rejected alternatives

- Copying the external numeric table into the manifest was rejected because it
  would make historical consumer state discovery authority.
- Emitting zeros or optional constants for deferred fields was rejected because
  absence must remain mechanically visible.
- Keeping Actor List only inside Root Component was rejected because a
  prerequisite selected indirectly must still be independently consumable.
- Naming the Level storage as an inline `TArray` was rejected because the
  accepted traversal crosses a separate native allocation.
