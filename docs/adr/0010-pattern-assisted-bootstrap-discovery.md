# Pattern-assisted current-invocation bootstrap discovery

**Status:** Accepted

**Date:** 2026-07-19

## Context

ADR 0009 prohibited production AOB candidates because a match location or
uniqueness does not prove semantics. The live cutover nevertheless needs a
reproducible way to enumerate the moving code/storage roots for XeDecrypt,
GNames, GObjects, UObject decoder programs, reflection bootstrap, and GWorld.
The operator explicitly authorized AOB families for this narrow bootstrap and
GWorld boundary.

## Decision

Current-invocation patterns may enumerate candidates only for:

- XeDecrypt/Xenuine routine storage and keyed variants;
- GObjects roots plus the minimum item/count recipe required for its complete
  walk; and
- GWorld direct-store candidates.

GNames, core UObject decoder/layout, and reflection-layout candidates are
explicitly excluded from static AOB families. They must be enumerated from
bounded current-invocation memory and decoded code/data-flow semantics, then
selected by their own live invariants.

A pattern match is never accepted evidence by itself. Production must decode the
relevant instructions to recover targets or expressions, canonicalize duplicate
sites by their complete decoded candidate, and validate each candidate with
bounded live semantics. Exactly one complete semantic candidate is required.
Multiple sites that decode to one target are one candidate; multiple distinct
viable targets are ambiguity.

Match order, first/last selection, persisted RVAs, build fingerprints, historical
constants, and equality to an old output never break a tie. Reflected property
offsets and ordinary runtime/native offsets remain outside this exception.

Detached evidence records stable pattern-family identity and aggregate match and
decoded-target counts, but not absolute live addresses or match ordering.
Cheat Engine and Ghidra remain post-selection read-only oracles, not runtime
dependencies.

## Consequences

- Relocated code/storage can be rediscovered when the supported instruction
  grammar and live semantics remain stable.
- Broad patterns such as DecryptCIndex may yield many matches without creating
  false authority; data-flow and registry semantics must reject unrelated sites.
- Existing schema-3 indexes cannot represent the new evidence and require a new
  live schema-4 capture.
- Bootstrap remains fail-closed when instruction decoding, target reads, or live
  semantic validation are missing or ambiguous.

## Supersession

This ADR narrows ADR 0009 only where it categorically forbids production pattern
candidate enumeration. ADR 0009's no-static rule, exactly-one semantics,
provenance requirements, and prohibition on known-number selection remain in
force.
