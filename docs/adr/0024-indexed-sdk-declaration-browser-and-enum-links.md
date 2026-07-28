---
status: accepted
date: 2026-07-28
---

# Index SDK declaration browsing and retain exact enum links

## Context

The detached Offset Generator eagerly projected every declaration and inherited
copy before collapsing package rows. Large verified SDK indexes therefore
performed hundreds of thousands of repeated relationship scans and created far
more temporary rows than the terminal could display. Flat package labels also
lost slash-path structure, while enums and enum-typed properties had no exact
browse-only navigation.

## Decision

Use one in-process SDK Declaration Browser as the production interpretation of
package paths, declarations, relationships, inheritance sections, kind scope,
sorting, search, and read-only navigation. It owns shared verified snapshot and
canonical-presentation inputs, builds compact identity/location/adjacency/search
indexes once, and range-projects only the requested viewport plus bounded
overscan. Terminal state is a key/mouse/modal adapter over this interface and
does not materialize the full visible tree.

Derive a Package Path Tree from exact raw package strings. Slash packages use
their segments; bare native and `/Script/` packages use
`Package -> Script -> Package`; malformed strings remain below
`Unparsed Packages`. One segment may be both package-bearing and a parent, and
coincident raw packages remain metadata on one stable path row.

Declaration Kind Filter and search are transient presentation state. Search
uses one normalized document per exact direct declaration, structured fields,
AND semantics, exact result cardinality, and range projection. Inherited uses
do not create duplicate search results. Browser sorting changes only comparable
declaration siblings and never changes Selected Offset Layout or publication.

SDK index schema 15 adds exact enum-reference records keyed by stable property
identity. Each record retains direct, array-element, or set-element container
meaning and a resolved, missing, or ambiguous exact enum outcome. Schema 14 is
the only preceding wire shape accepted; it may derive browse-only links from
captured raw types and enum declarations only when one exact raw match exists.
Derived links are never promoted to captured evidence or offset authority.

The JSON loader deserializes typed snapshot fields once, normalizes property
types, and performs full verification before index construction. Startup reports
Reading, Deserializing, Normalizing, Verifying, canonical validation, Indexing,
and Ready without exposing a partial model. JSON remains the durable authority;
no binary navigation cache is introduced.

## Consequences

- Collapsed startup, expand/collapse, scrolling, broad search, and rendering do
  work bounded by indexed identities and the requested visible range rather
  than inherited-tree size.
- Exact relationship and enum navigation use browser history and never mutate
  Property Offset breadcrumbs, manifests, canonical authority, or publication.
- `--kind` and the `f` popup provide the same five-value multi-selection; the
  option is rejected with noninteractive `--generate`.
- Deterministic work counters and a release benchmark fixture make projection
  regressions observable without changing results.
- Schema 14 remains browse-compatible only; schemas 13 and older retain their
  existing fail-closed recapture diagnostics.

## Rejected alternatives

- **Optimize the eager TUI row builder** — rejected because it preserves two
  interpretations and still couples work to complete visible descendants.
- **Search an implicitly expanded tree** — rejected because inherited copies
  inflate both work and result cardinality.
- **Choose enum targets by display name or first match** — rejected because
  canonical presentation and ordering are not exact identity authority.
- **Persist tree/filter/search state or a binary cache** — rejected because the
  state is transient and JSON verification remains the authoritative handoff.
