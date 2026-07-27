---
status: accepted
date: 2026-07-27
---

# Publish an authority-discriminated pinned SDK index

## Context

Reviewed Build-Pinned SDK Capture already retains the exact SDK Snapshot used
to render the raw SDK, canonical companion SDK, Canonical Name Overlay, names
dump, and objects dump. ADR 0014 nevertheless prohibited a pinned SDK index and
therefore prevented the detached Offset Generator TUI from browsing that same
retained model. Reconstructing declarations from generated headers would lose
exact raw identity, while reusing semantic discovery record kinds would falsely
claim evidence that the pinned route never obtained.

The safe boundary is narrower than semantic offset generation. The reviewed
build identity can authorize the retained reflected layout for that one exact
build. It cannot authorize Bootstrap Semantic Discovery, GObjects Reflection,
GWorld, Runtime Semantic Discovery, native paths, or semantic aliases.

## Decision

SDK index schema 13 has a required closed `authority_model` discriminator.
`current_invocation_semantic` preserves the ADR 0009 discovery contract.
`reviewed_build_pinned` carries a typed binding to the reviewed definition ID
and version plus the verified module timestamp, `SizeOfImage`, and `.text`
name/RVA/size/SHA-256. Missing or unknown authority variants and schema-12
documents fail with recapture guidance; they are never inferred or migrated.

Pinned validation requires exact agreement among the current reviewed
definition, the authority binding, and the common build/capture provenance. It
permits retained declarations and declaration relationships but requires all
bootstrap records, runtime records, Runtime Discovery Requests, and runtime
outcomes to be empty.

Pinned capture writes `sdk-index.json` from the retained SDK Snapshot inside
the existing staging directory. The index is a mandatory managed artifact with
the raw SDK, canonical SDK, Canonical Name Overlay, NamesDump, and ObjectsDump.
All are validated before atomic promotion and participate in the same rollback,
stale-file cleanup, and transport-equivalence contract. Index emission performs
no additional game-memory read.

The existing Offset Generator locates `canonical-name-overlay.json` beside the
supplied pinned index and validates its schema, supported catalog version,
build, and capture ID. Canonical aliases are a separate display projection:
they are primary TUI labels and search terms, while detail views, lookup,
ambiguity, manifests, numeric layout, and provenance keep exact raw identities.
Missing, conflicting, or colliding aliases use deterministic raw fallback.

One capability projection is derived from `authority_model`. Pinned mode may
browse declarations, edit and save the Selected Offset Layout, select exact
reflected properties, and publish those properties. It may not select or emit
bootstrap/native values, semantic aliases, GWorld, Runtime Discovery Targets,
or runtime recipes. Loading and saving a manifest preserves unsupported entries;
generation aggregates every blocker and replaces no selected artifact.

An admissible pinned Property Offset uses distinct
`reviewed_build_pinned` selected-output provenance containing the authority
binding, capture ID, exact raw selector path, and component offsets. It never
serializes as `gobjects_reflection`, `bootstrap_discovery`, or
`runtime_discovery`. Selected Rust, provenance, and Discovery Report files are
validated and promoted as one transaction at their caller-controlled path.

## Consequences

- `output-pinned/sdk-index.json` is a supported input to the existing detached
  Offset Generator when its sibling Canonical Name Overlay is present.
- Canonical catalog changes can change display strings without changing saved
  selectors or numeric results.
- Pinned manifests can retain future or semantic intent without allowing the
  current authority to publish an admissible subset.
- Schema-12 indexes require recapture because their authority cannot be
  recovered safely from their contents.
- Default pinned `run` still stops after one-attachment managed SDK
  publication; the detached TUI is a later explicit operator command and never
  reattaches to the game.

## Supersedes

This ADR supersedes ADR 0014 only where ADR 0014 says pinned capture emits no
SDK index, cannot feed the selection UI or Offset Generator, and rejects every
form of pinned index. It answers ADR 0014's semantic-record objection with a
separate typed authority and provenance variant.

ADR 0014's exact-build gate, reviewed definitions, fixed sanity checks,
one-walk capture, explicit non-fallback route separation, and transactional
publication remain accepted. ADR 0009 remains normative for all semantic
outputs. ADR 0020's presentation-only canonical boundary and ADR 0021's stable
code fingerprint remain accepted.

## Rejected alternatives

- **Reuse semantic discovery records for pinned values** — rejected because the
  pinned route did not obtain current-invocation semantic evidence.
- **Parse canonical C++ headers in the TUI** — rejected because rendered names
  and C++ layout are not the exact declaration model or provenance boundary.
- **Store canonical aliases in selectors or the SDK index** — rejected because
  catalog presentation must not affect identity or generated values.
- **Generate the supported pinned subset from a mixed manifest** — rejected
  because selected publication is all-or-nothing and must report every blocker.
- **Automatically invoke the TUI or semantic discovery from pinned `run`** —
  rejected because the default capture remains one attachment with no fallback.
