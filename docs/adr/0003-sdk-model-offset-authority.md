# SDK model authority for reflected offsets

**Status:** Superseded in part by ADR 0008 and ADR 0009. Exact current-capture
SDK identity remains the Offset Generator selector rule. ADR 0009 supersedes
persisted “verified” SDK authority, bootstrap/native signature authority,
manual/reference fallback, and any source class that can emit a number without
current-invocation semantic evidence. The historical text below remains useful
decision history where it does not conflict with ADR 0009 or
`docs/CONTEXT.md`.

**Date:** 2026-07-16

## Context

The Dumper already performs a GObjects Walk to produce an SDK Dump, but normal Offset Manifest generation separately scans data-driven signatures and gives those matches priority over reflected Property Offsets. The current SDK model is private to C++ rendering, `run` uses a separate reflection representation, and `sdk-dump` executes the full signature catalog even though most definitions are irrelevant to SDK bootstrap.

This duplicates discovery, makes fragile byte patterns authoritative for values already present in reflection, prevents reliable offline reuse of the SDK model, and produces weak bootstrap errors. A captured GNames failure showed only `no GNames RVA/chunk-size candidate resolved name[0] to None` because the implementation discarded each candidate's rejection reason. Its exact live-memory root cause was not reproduced.

## Decision

Introduce an immutable `SdkSnapshot` as the canonical model for SDK-visible offsets. It is captured through a GObjects Walk or loaded from a verified persisted SDK index. `run`, `sdk-dump`, SDK audit, and offline generation use this same model.

The main module interface is:

```rust
SdkSnapshot::capture(live_input) -> CaptureResult
SdkSnapshot::load_verified(index, pe, bootstrap_profile) -> Result<Self>
SdkSnapshot::resolve(catalog) -> ResolutionReport
SdkSnapshot::emit(requested_outputs) -> Result<Artifacts>
```

Catalog entries keep stable consumer names but declare one exclusive source: `sdk`, `bootstrap_signature`, `native_signature`, `manual`, or `computed`. SDK entries use an exact package + directly declaring owner + property selector. Inheritance is never an implicit fallback.

SDK resolution is authoritative. Missing or ambiguous required selectors fail generation. `reference.toml` is comparison evidence for SDK entries and cannot override or fill them. Reference values remain authoritative only for explicitly declared manual values or declared bootstrap/native fallbacks.

UE globals and runtime machinery plus `[ue4]` layout values form the SDK Bootstrap Profile. Discovery is demand-driven: commands request only the bootstrap, global, health, or native providers required by their outputs.

Add a permanent full-screen `sdk-audit` TUI to audit every catalog entry, review exact candidates, classify proven non-SDK exceptions, and apply reviewed catalog changes. A machine-readable SDK index records schema, game version, PE/module fingerprint, bootstrap-profile fingerprint, and reflective property data. It may drive offline generation only when verified against a matching PE Dump and configuration.

Retire SDK-backed signature generation and onboarding. Remove `run --gen-sigs`, reject SDK sources in `sig-maker` and `sig-review`, and remove active SDK-backed signature definitions only after catalog migration is complete.

Keep consumer-facing Rust constant names, Offset Manifest names, and grouping compatible. Put new provenance in a versioned companion report and retain legacy output metadata temporarily where required for compatibility.

## Considered Options

- **Continue signature-first discovery with reflection as validation** — rejected because it preserves duplicate discovery and makes the less semantic source authoritative.
- **Parse generated C++ SDK headers** — rejected because headers are a presentation format, lose capture provenance, and create a fragile parser dependency.
- **Generate every Offset Manifest entry automatically from every SDK property** — rejected because downstream aliases and curated usage/category metadata remain necessary, while Native Offsets and runtime constants are absent from reflection.
- **Require every offset to resolve from the SDK** — rejected because Native Offsets, Health Decryption, DecryptCIndex, and some Struct-Internal Offsets are outside UE reflection.
- **Keep separate live models for `run` and `sdk-dump`** — rejected because it duplicates GObjects traversal and creates inconsistent property identity and resolution semantics.
- **Perform an immediate all-at-once cutover** — rejected in favor of source-by-source migration through SDK audit, with no global runtime precedence chain.

## Consequences

- SDK-visible Property Offsets no longer require `.text` signatures.
- `pipeline.toml` remains the curated Offset Manifest projection but gains exact selectors and typed exclusive sources.
- Every non-SDK exception must be explicit and auditable.
- `reference.toml` changes from universal fallback ground truth to comparison evidence plus explicit non-SDK values.
- `sdk_dump.rs` becomes an output adapter rather than the owner of the reflective model.
- Persisted SDK indexes make audit and matching offline generation reproducible without parsing C++.
- Bootstrap discovery becomes narrower, and GNames failures retain candidate-level diagnostics.
- Signature tooling remains for bootstrap and proven Native Offsets but cannot onboard SDK-backed properties.
- Earlier ADR guidance is superseded where it says Signature Scanning is authoritative for reflected properties or assumes unrelated live capture pipelines.
- No numeric performance budget is part of this decision.

## Supersedes

- ADR 0001's signature-authoritative rule for SDK-backed offsets. ADR 0001 remains applicable only to bootstrap and proven Native Offset signature review.
- ADR 0002's assumption that normal offset generation and SDK capture remain separate internal pipelines. ADR 0002's C++ SDK rendering and package-output decisions remain applicable.
