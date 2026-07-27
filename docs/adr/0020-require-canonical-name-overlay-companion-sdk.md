---
status: accepted
date: 2026-07-27
---

# Require a canonical-name overlay companion SDK

## Context

The primary generated C++ SDK deliberately preserves reflection-derived names.
That is necessary for exact identity, relationship resolution, provenance, and
raw-artifact compatibility, but reviewed engine relationships can therefore be
difficult to recognize when the target stores an obfuscated identifier. A
consumer needs readable names without allowing a familiar name, a historical
layout, or an external engine reference to become evidence for an address or
runtime layout.

An optional pretty-name mode would create two capture contracts and permit raw
and enriched artifacts from different invocations to coexist. Replacing the raw
SDK would instead break existing consumers and erase the spelling that made the
capture auditable. Alias resolution also cannot safely use a name alone:
packages, declaration kinds, owners, inheritance, layout, types, offsets, enum
values, and use sites may all be needed to establish one exact structural
match.

## Decision

Every SDK-producing capture requires a repository-reviewed Canonical Name
Catalog for its exact engine and build scope. The catalog is a closed,
versioned presentation input containing alias proposals, exact raw selectors,
structural predicates, and presentation evidence. It contains no runtime
address, decoder, pointer recipe, accepted reflection offset, candidate rank,
or discovery fallback.

Catalog parsing and validation occur before publication. Each entry resolves
against the retained raw SDK Snapshot as exactly one of unique, missing,
ambiguous, or conflicting. Only a unique selector whose independent structural
predicates all agree may contribute an alias. C++ sanitization and collision
checking occur after resolution; a rejected or colliding alias falls back to
the raw sanitized symbol. Declarations, inheritance, property types, function
signatures, parameters, and enum uses consult the same resolved display-symbol
table.

The primary raw SDK remains unchanged and continues to satisfy Generated Type
Completeness. The Canonical Name Overlay is a mandatory, non-authoritative
companion presentation product rendered from the retained Snapshot without
live-memory reads. Each applied alias carries an adjacent raw-name comment, and
a deterministic sidecar records the catalog version, build and capture
identity, exact raw declaration identity, proposed and applied aliases, typed
outcome, exact typed structural selector, presentation evidence, and rejection
reason.

SDK index schema 12 retains exact reflected property, parameter, function, and
enum-variant spellings and a mandatory reflection property-class fact. C++
sanitization is deferred to rendering. Schema 11 artifacts are rejected with a
live-recapture diagnostic rather than reconstructing either fact from a
rendered identifier or C++ type.

Raw SDK, companion canonical SDK, and sidecar are one managed publication set.
There is no command, configuration value, or public SDK-producing API mode that
omits canonical publication. A missing, malformed, unknown-schema,
contradictory, or build-incompatible required catalog fails the transaction and
leaves the previous complete set intact. Incomplete entry coverage is allowed:
unresolved entries remain explicit in the sidecar and the companion uses raw
symbols for them.

Canonical names and structural expectations are presentation evidence only.
They cannot generate, rank, select, validate, disambiguate, or rescue numeric
offsets, registry recipes, decoders, reflection candidates, exact declaration
identity, provenance, or terminal capture accounting. This decision adds no
new production authority model.

## Consequences

SDK consumers always receive an auditable readable view alongside the stable
raw view. Identical raw Snapshot and catalog inputs produce byte-identical
canonical output and mapping records, independent of catalog order or map
iteration. An alias can disappear safely when its structural anchors no longer
match; that is a visible unresolved outcome rather than permission to guess.

Tests must preserve frozen raw artifacts while canonical processing is active,
cover every resolution outcome and symbol-collision scope, prove declaration
and reference consistency, assert no live reads during resolution/rendering,
exercise both Memory Transport adapters, and verify transactional rollback for
catalog, capture, rendering, and publication failures.

## Rejected alternatives

- **Replace raw reflected names in the primary SDK** — rejected because it
  changes exact identities, hides capture evidence, and breaks raw consumers.
- **Make canonical output opt-in** — rejected because it creates divergent SDK
  capture contracts and permits incomplete managed artifact sets.
- **Alias by obfuscated spelling or historical offset alone** — rejected
  because neither establishes a unique declaration and both invite cross-owner
  or cross-build misclassification.
- **Use the catalog to repair discovery or runtime layouts** — rejected because
  presentation evidence is outside both production authority models.
- **Render canonical files by reading the process again** — rejected because it
  makes presentation nondeterministic and breaks the retained-Snapshot seam.
