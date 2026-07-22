# Schema 5 requires pre-consumption bootstrap evidence

**Status:** Accepted

**Date:** 2026-07-20

## Context

Schema 4 could serialize bootstrap values copied from `EngineDefinition` after
those values had already initialized XeDecrypt, GNames, GObjects, and reflection
walking. A later successful walk therefore appeared to validate its own static
prerequisite. That ordering was circular and conflicted with ADR 0009, ADR 0010,
and the no-static invariant in `docs/CONTEXT.md`.

The current object graph also places the Actor collection behind a UObject
boundary: Level references a runtime container, and that container declares the
`TArray<AActor*>`. Adding those two offsets would erase the required pointer
dereference.

## Decision

- SDK index schema 5 rejects schema 4 with a live-recapture diagnostic.
- The one-pass runtime accepts a `DiscoveredBootstrap` bundle containing all
  five already-accepted records and their shared provenance. It does not create
  bootstrap evidence after either complete registry walk.
- Unique bootstrap records require stage-specific decoded-pattern anchors,
  semantic validations, and the exact prior-stage dependency set.
- Until every required bootstrap grammar is independently decoded and selected,
  the production live entry point reports `unsupported` before starting a
  GNames or GObjects Walk. Test-only engine definitions remain replay oracles.
- Actor collection discovery emits an `actor_array_path` value. The Level-to-
  container member and container-local array layout remain separate fields, and
  selected actor addresses remain invocation-only.

## Consequences

Schema-4 indexes cannot be promoted or generated from. A production capture can
temporarily stop earlier than the former profile-driven pipeline, but it cannot
emit falsely authoritative evidence. Generated schema-2 provenance exposes
`ACTOR_CONTAINER`, `ACTORS_ARRAY`, and the data/count/capacity component offsets
without pretending the pointer-bearing path is one scalar.
