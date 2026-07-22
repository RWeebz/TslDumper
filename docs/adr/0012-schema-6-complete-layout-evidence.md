# ADR 0012: Schema 6 persists complete UObject and reflection recipes

## Status

Accepted

## Context

Schema 5 could record selected UObject member offsets and 32-bit word
decoders, but not the 64-bit class and outer pointer decoders. It also stored
only a subset of the reflection layout. Reconstructing a capture from that
evidence would therefore require an implicit layout default or a build profile,
which violates the independent bootstrap policy.

## Decision

Schema 6 records both 32-bit and 64-bit decoder programs, including the FName
word-role orientation, and every layout member consumed by object and
reflection capture. The persisted values can reconstruct `UObjectTransforms`
and a complete `Ue4Layout` without an embedded build definition.

Schema 5 and earlier are rejected with a live-recapture diagnostic. This is a
schema migration, not an invitation to supply compatibility defaults.

## Consequences

Every accepted UObject/reflection tuple must serialize the exact decoder and
layout program that was semantically validated before its registry walk.
Offline generation cannot promote older captures.
