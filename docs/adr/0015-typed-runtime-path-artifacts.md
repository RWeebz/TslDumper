# ADR 0015: Publish typed traversal recipes in Rust and JSON

## Status

Accepted

## Context

The first-milestone outputs cross encrypted bootstrap roots, module storage,
UObject members, native containers, and arrays whose pointers may be Raw or
Xe-decoded. Flat offset constants cannot describe those transitions safely,
even when every number was discovered correctly.

## Decision

The detached Offset Generator publishes every accepted Runtime Path Recipe,
GNames Root Recipe, and GObjects Registry Recipe in both generated Rust and the
versioned provenance JSON. Runtime recipes record their source and destination
roles, module RVA or member offset, Raw or Xe pointer decoding, transition kind,
and complete array geometry. Every recipe is ordered from its outer durable root
toward its inner live terminal. Runtime enrichment begins with the typed
encrypted-storage-to-`UWorld` path before traversing inward. Actor Container and
Actor Array remain separate edges, and the LocalPlayers Array retains its data,
count, capacity, data-pointer, and element-pointer recipes. The GNames recipe retains its initial
storage and every outer-to-inner transform and dereference rather than reducing
the root to one intermediate address. Its final live heap root remains
ephemeral. The GObjects recipe retains its storage decoding, count relation,
item geometry, and UObject pointer location rather than reducing the registry
to one RVA.

The LocalPlayers traversal requires `count >= 1` and consumes element `[0]`
only. Its element pointer and following PlayerController pointer are decoded by
their discovered recipes and must validate respectively as `ULocalPlayer` and
`APlayerController`; later elements neither rank the result nor create
ambiguity.

Runtime enrichment is one composable rooted tree. The `uworld` recipe starts at
the module; `game_instance` continues from UWorld; `local_players` continues
from GameInstance through array element `[0]`; and `player_controller` continues
from LocalPlayer. The sibling `actors` branch continues from UWorld through
CurrentLevel, Actor Container, and Actor Array. Recipes do not duplicate the
Module-to-UWorld prefix.

The top-level `GNAMES` output is the typed GNames Root Recipe itself, not a
scalar RVA. Scalar `GNAMES_PTR_READ` and `GNAMES_INNER_STORAGE` compatibility
aliases are not generated. Known numeric examples may be used only as
post-discovery comparison oracles and never as discovery inputs or rankers.
The top-level `GOBJECTS` output is likewise the typed GObjects Registry Recipe;
its storage RVA, pointer decoding, count relation, item stride, and UObject
pointer location are fields rather than sibling top-level constants.

Generated Rust is the directly consumable representation; provenance JSON is
the auditable machine-readable representation. Both are derived from the same
verified SDK index and must agree exactly. Neither representation contains
ephemeral object addresses or becomes an input to later discovery.

Generated Rust renders memory-derived values as uppercase hexadecimal literals.
Because JSON has no hexadecimal number syntax, provenance JSON renders
addresses, RVAs, offsets, strides, masks, and geometry as canonical uppercase
`0x...` strings. Ordinary counters and schema versions remain decimal JSON
numbers. Deserialization validates and converts those strings to typed integer
values.

Top-level provenance keys exactly match their generated Rust symbols:
`XENUINE_DECRYPT`, `UWORLD`, `GNAMES`, `CHUNK_SIZE`, `GOBJECTS`, and
`RUNTIME_ENRICHMENT`. Nested recipe members use `snake_case`. This makes the
Rust/provenance field bijection direct rather than alias-based.

`RUNTIME_ENRICHMENT` is required in schema 5. It serializes as the complete
typed tree when Rust emits `Some(...)` and as explicit JSON `null` when Rust
emits `None`; omission is invalid. The Discovery Report carries the reason for
an unavailable enrichment.

This artifact shape is offsets-provenance schema 5. It deliberately breaks
schema 4's generic scalar-constant list: `GNAMES` and `GOBJECTS` become typed
recipes, the runtime layer becomes an optional typed tree, and forbidden scalar
aliases are removed. Schema-4 readers fail on the version boundary, and Rust
consumers fail at compile time until they use the recipe fields. No legacy
scalar aliases or silent schema upgrade are provided.

## Consequences

Flat constants may remain as stable consumer aliases where a catalog field is
defined as scalar, but they are not a complete traversal contract and do not
create aliases forbidden above. Generation fails transactionally if the Rust
and JSON path sets disagree or if any required path is incomplete.
