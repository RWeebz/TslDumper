# First-milestone reflection and runtime acceptance boundary

**Status:** Bounded acceptance artifact. It is not a production catalog, a live-capture result, or a declaration of current-build readiness.

## Purpose

This note records the boundary between the existing current-build observations
and the production checks implemented for the first SDK-artifact milestone.
It deliberately does not copy process addresses, offsets, keys, or candidate
ordering into source or configuration. Those session facts remain in the
underlying [reflection-name research](tslgame-reflection-name-decoder-research.md)
and [World-path research](tslgame-current-index-and-world-path-research.md).

## Reflection ABI acceptance

The capture model recognizes four explicit possibilities:

- `uobject_backed` for retained `UField`-style nodes;
- `native_field` for native field nodes that need not be present in GObjects;
- `compatibility_mirror` for a separately represented compatibility shape; and
- `hybrid` when both ownership models close together.

Production policy is deliberately narrower than an observation: a catalog
only authorizes current-invocation code regions, and retained GNames/GObjects
snapshots must leave exactly one complete ABI/layout candidate. The selector
does not use a game version, stock Unreal layout, observed address, or catalog
order as a tie-breaker. A missing or multiple survivor stops declaration
capture.

The acceptance suite must continue to cover:

1. zero, one, equivalent-alias, and multiple-distinct layout candidates;
2. all four ABI labels, with a native field accepted without GObjects
   membership and a UObject-backed field requiring retained identity;
3. relocation of code, objects, and member fields;
4. role swaps, unreadable links, cyclic ownership, and competing readable
   layouts; and
5. downstream declaration capture from the retained snapshots only.

## World and native actor-container acceptance

The runtime path policy records the World-to-Level pointer separately from the
Level-to-container pointer and separately again from the container-local
array header. A native container is validated by its bounded array geometry
and by exact retained Actor-class closure for every non-null element; it is
not required to be a UObject or GObjects member.

The acceptance suite must preserve the following distinctions:

1. raw and current-invocation Xe pointer recipes remain distinct;
2. data, count, capacity, data-pointer, and element-pointer recipes all stay
   in the detached array record;
3. bounded tombstones and duplicate non-null entries remain visible in
   validation accounting, while class mismatches still reject the candidate;
4. competing headers remain ambiguous rather than being selected by offset or
   iteration order; and
5. relocation and unreadable-memory cases must retain their typed outcomes.

## Remaining live acceptance work

The deterministic tests prove implementation contracts; they do not turn the
research observations into a live acceptance result. Before calling a build
production-ready, an operator must run a fresh capture with a reviewed
current-invocation catalog and retain the resulting index, generated artifact,
terminal registry accounting, and command log. The separate
[live acceptance procedure](first-milestone-live-acceptance.md) is mandatory
for that step.
