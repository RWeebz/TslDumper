# Pattern-assisted current-invocation bootstrap discovery

**Status:** Accepted

**Date:** 2026-07-19

## Context

ADR 0009 prohibited production AOB candidates because a match location or
uniqueness does not prove semantics. The live cutover nevertheless needs a
reproducible way to enumerate the moving code/storage roots for XeDecrypt,
GNames, GObjects, UObject decoder programs, reflection bootstrap, and GWorld.
The operator explicitly authorized AOB families for this narrow bootstrap and
GWorld seam. GNames is included because a stable consumer or initializer shape
can locate its moving storage quickly, while live name-registry semantics still
provide the only acceptance authority.

## Decision

Current-invocation patterns may enumerate candidates only for:

- XeDecrypt/Xenuine routine storage and keyed variants;
- GNames root/storage candidates plus the minimum decoded pointer recipe needed
  to probe the registry;
- GObjects roots plus the minimum item/count recipe required for its complete
  walk;
- core UObject decoder/layout code sites whose current instructions can be
  decoded into candidate field transforms and offsets;
- reflection-layout access sites whose current instructions can be decoded into
  candidate traversal offsets and encodings; and
- GWorld direct-store candidates.

Production pattern families and their bounded instruction-decoding grammars are
provided by a schema-versioned YAML Pattern Catalog loaded at runtime. The
catalog is configuration for candidate enumeration, not resolved bootstrap
state and not authority. It must not contain accepted addresses, RVAs, keys,
engine layouts, offsets, build-specific tie-breakers, or fallback values.
Production loads and validates the catalog before live discovery. Malformed,
unknown, or out-of-bounds definitions abort the command with a non-zero result;
capture and artifact generation do not start. The catalog does not require
content hashing, provenance identity, or hot-reload machinery.

The catalog may define multiple alternatives for each authorized target kind.
Production evaluates every applicable alternative, decodes every match, and
canonicalizes equivalent decoded candidates across both match sites and pattern
families. YAML order, first-match selection, and family priority do not rank or
select a candidate. Exactly-one live semantic validation runs over the union of
distinct decoded candidates.

Each pattern entry has a unique stable ID, one authorized target kind, an AOB,
and a decoder selected from a closed typed set. Rust implements those decoder
kinds with instruction-aware decoding. Catalog entries cannot provide scripts,
arbitrary expressions, or raw byte-displacement extraction recipes. Supporting
a new instruction shape requires implementing and testing a new decoder kind.

Decoders produce a closed target-specific candidate enum rather than a generic
address. XeDecrypt, GNames, GObjects, UObjectLayout, ReflectionLayout, and GWorld
candidates carry their own decoded target/recipe/layout shape and are consumed
only by the corresponding typed semantic validator. Each validator emits
target-specific evidence and candidate accounting. A candidate of one kind
cannot be reinterpreted as another kind or accepted by pointer plausibility
alone.

For UObjectLayout and ReflectionLayout, the AOB identifies only a code site.
Production decodes the current instructions and data flow into candidate facts;
the YAML cannot supply those facts. UObject layout candidates are validated by
bounded pre-walk object/name invariants before consumption. Reflection layout
candidates are validated after the retained GObjects snapshot against coherent
class, struct, property, enum, and function relationships. A later successful
walk cannot retroactively authorize a bootstrap candidate consumed earlier.

A GNames pattern may identify only a consumer or initializer instruction shape.
Production must decode that site's control/data flow to recover a storage target
and pointer recipe, canonicalize duplicate sites by the complete decoded
candidate, and validate bounded counts, chunk geometry, readable entries, and
independent name anchors including `None`. Match uniqueness is not GNames
uniqueness; exactly one semantically valid decoded registry candidate is
required.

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
Cheat Engine and Ghidra are read-only research adapters, not runtime
dependencies. Their decoded observations may produce proposed pattern families,
instruction-decoder fixtures, and independent post-selection assertions. A
proposal becomes production input only after it is reviewed into
version-controlled pattern/decoder definitions with relocation, ambiguity, and
semantic-validation tests. Tool-observed addresses and values never enter
production selection or detached authority records.

## Consequences

- Relocated code/storage can be rediscovered when the supported instruction
  grammar and live semantics remain stable.
- Pattern families can be revised without rebuilding the Dumper, while their
  decoded candidates remain subject to the same fail-closed live validation.
- Multiple pattern alternatives improve coverage without turning YAML order or
  a preferred family into selection authority.
- The catalog remains a small declarative interface; unsafe or untestable
  decoding behavior cannot be injected through YAML.
- Target-specific candidates and validators preserve meaning from instruction
  decoding through detached evidence instead of passing untyped addresses.
- Layout code-site patterns avoid broad blind scans while keeping every decoded
  offset and transform subject to current-invocation semantic validation.
- GNames startup avoids broad writable-memory enumeration when its current
  pattern family still decodes, without promoting the pattern or match address
  into authority.
- Broad authorized XeDecrypt, GNames, GObjects, UObjectLayout,
  ReflectionLayout, or GWorld pattern families may yield many matches without
  creating false authority; data-flow and live semantics must reject unrelated
  sites.
- Detached evidence must use the current schema. Legacy indexes that lack
  decoded-candidate and semantic-validation evidence require a new live capture;
  their stored numbers cannot be promoted by schema conversion.
- Bootstrap remains fail-closed when instruction decoding, target reads, or live
  semantic validation are missing or ambiguous.
- Unreadable authorized search regions are an unsupported bootstrap capability;
  production does not fall back to an RVA, old catalog result, or copied code.

## Supersession

This ADR narrows ADR 0009 only where it categorically forbids production pattern
candidate enumeration. ADR 0009's no-static rule, exactly-one semantics,
provenance requirements, and prohibition on known-number selection remain in
force.
