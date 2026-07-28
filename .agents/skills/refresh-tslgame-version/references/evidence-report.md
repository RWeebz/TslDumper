# Version refresh evidence report

Create one Markdown note under `docs/research/`. Use these sections and omit no
section; write `not applicable` or `blocked` with a reason when needed.

## Scope and final state

- Target build and capture date
- Requested authority models: pinned, semantic, or both
- Final state: complete, partial, or blocked
- Static/live tools available and unavailable
- User authorization and read-only live-inspection statement

## Build identity

| Field | Value | Provenance |
| --- | --- | --- |
| PE timestamp | | |
| `SizeOfImage` | | |
| `.text` RVA/size/SHA-256 | | |
| Game-version text | | |
| Static program identity | | |
| Live module identity | | |

Keep PID and load addresses labeled ephemeral.

## Baseline failures

Record the exact default pinned failure and explicit semantic failure. Preserve
stage, candidate counts, rejection reasons, and whether prior artifacts remained
unchanged.

## Surface inventory

| Surface | Before | After | Classification | Evidence |
| --- | --- | --- | --- | --- |
| Pinned definition | | | | |
| Pattern Catalog/decoders | | | | |
| Non-AOB envelopes/ABI | | | | |
| Canonical catalog | | | | |
| Offset selectors/layout | | | | |
| Fixtures/research oracles | | | | |
| Capture safety policy | | | | |

Use `changed`, `unchanged but revalidated`, `not applicable`, or `blocked`.

## Pattern-family evidence

Create one row per catalog entry, not merely one row per family.

| Entry/family | Candidate AOB | Static matches | Live matches | Decoder result | Viable identities | Decision |
| --- | --- | ---: | ---: | --- | ---: | --- |
| | | | | | | |

For each accepted or rejected candidate, record wildcard rationale, raw sites,
decoded targets, canonical aliases, semantic probes, sample sizes, and the
explicit acceptance/rejection reason. Reference the family-specific research
note when the evidence is too large for this table.

## Non-AOB semantic closure

Record the old envelope, observed new-build shape, accepted envelope/adapter,
positive fixtures, negative fixtures, and ambiguity behavior for every changed
bootstrap, reflection, name, runtime, or safety assumption.

## Build-pinned promotion

Record the new complete identity conjunction, three pinned locators, extraction
programs, GNames/GObjects recipes, layouts, transforms, flags, sanity samples,
definition version, and fixture changes. Prove identity mismatch performs no
reviewed reads and failure publishes nothing partial.

## Canonical names and selectors

Record the new canonical scope, each alias fingerprint result, selector changes,
hashed declaration identities, runtime target/layout preservation, and proof
that no resolved numeric result entered the manifest.

## Duplicate-surface audit

List each pattern or build-sensitive fact duplicated across source, YAML, tests,
fixtures, or documentation. State whether it is intentionally equal,
intentionally authority-specific, updated, or an unresolved conflict.

## Verification

| Gate | Command/tool | Result |
| --- | --- | --- |
| Formatting | `cargo fmt -- --check` | |
| Focused tests | | |
| Full tests | `cargo test` | |
| Static rescan | | |
| Live read-only rescan | | |
| Surface snapshot diff | | |
| Graph update | `graphify update .` | |
| Final diff/oracle audit | | |

## Authorization and blockers

State separately whether evidence authorizes:

- Reviewed Build-Pinned SDK Authority for the new identity;
- Current-Invocation Semantic Authority for the new build; and
- presentation/selection publication for the new build.

List every missing static/live verification as a blocker. Never replace a
missing observation with an old RVA, offset, transform, or reference-project
value.
