---
name: refresh-tslgame-version
description: Refresh this repository for a newly updated TslGame build across Reviewed Build-Pinned SDK Authority, the semantic Pattern Catalog, non-AOB discovery envelopes, canonical names, offset selectors, fixtures, tests, and research evidence. Use when a TslGame update causes a pinned identity mismatch, stale or ambiguous AOBs, semantic capture failures, changed reflection/runtime layouts, or a request to onboard or certify a complete new game version rather than one locator family.
---

# Refresh TslGame Version

Refresh one TslGame build as a staged, fail-closed evidence program. Keep the
build-pinned and current-invocation semantic authority models separate.

## Establish repository authority

1. Read `AGENTS.md`, `docs/CONTEXT.md`, and the ADRs it identifies as normative.
2. Read `docs/adr/0010-pattern-assisted-bootstrap-discovery.md`,
   `docs/adr/0014-build-pinned-default-sdk-capture.md`, and
   `docs/adr/0020-require-canonical-name-overlay-companion-sdk.md` completely.
3. Query the existing graph for the new-build failure and affected family before
   browsing raw source. Follow the workspace graphify instructions exactly.
4. Read [references/version-surfaces.md](references/version-surfaces.md) and the
   latest hardcoded/pattern audit under `docs/research/`.
5. Inspect the worktree and preserve unrelated changes. Never treat dirty graph
   output as a reason to skip graph queries.

## Define completion before changing code

1. State whether the refresh targets Build-Pinned Authority, Semantic Authority,
   or both. A whole-version refresh normally requires both.
2. Create one build-scoped Markdown evidence note under `docs/research/` using
   [references/evidence-report.md](references/evidence-report.md).
3. Record the target PE timestamp, `SizeOfImage`, reviewed `.text` identity,
   game-version text, capture date, static-program identity, and live-process
   identity. Label load addresses and PIDs ephemeral.
4. Require a user-authorized static executable for static conclusions and a
   user-authorized attached process for live semantic conclusions. Keep Cheat
   Engine/live inspection read-only: do not patch, inject, allocate, or alter the
   process.
5. Choose one final state: `complete`, `partial`, or `blocked`. Never call a
   refresh complete without both the required static and live evidence.

## Snapshot the version-sensitive surfaces

Run the deterministic inventory before edits and again after verification:

```text
python .agents/skills/refresh-tslgame-version/scripts/snapshot_version_surfaces.py --root . --output <temporary-before-or-after.json>
```

Keep snapshots temporary unless they are needed as review evidence. Summarize
their meaningful differences in the Markdown evidence note. Investigate any
unexplained change in a version-sensitive source, catalog, selector, or fixture.

## Reproduce the new-build boundary

1. Run the default route first and preserve its exact fail-closed result. A new
   identity should be rejected before reviewed registry/layout use.
2. Run the explicit semantic route separately and preserve candidate accounting
   for every failure: zero AOB matches, decoder rejection, semantic rejection,
   unsupported ABI, or ambiguity.
3. Do not allow either route to rescue the other. Never seed semantic selection
   with old pinned RVAs, offsets, keys, transforms, catalog order, or match order.
4. Classify every inventory surface as changed, unchanged but revalidated, not
   applicable, or blocked.

## Refresh all Pattern Catalog families

Treat the existing `$refresh-pattern-catalog` skill as the required subworkflow.
Run it independently for every affected family and revalidate every unaffected
family against the new build:

- XeDecrypt
- GNames
- GObjects
- UObjectLayout (all consumer entries)
- ReflectionLayout (all locator roles)
- GWorld

For each family, record both static and live match counts, decode every match,
retain rejected candidates, canonicalize only proven aliases, and require exactly
one live-semantic identity. Refresh the AOB and closed decoder grammar as one
contract. If the current decoder cannot express the new instruction shape, make
that a separately reviewed code-and-fixture change; never embed extraction logic
or an accepted address in YAML.

## Revalidate non-AOB discovery

Exercise every relevant envelope in the version-surface reference, including:

1. GNames root/count geometry and entry layout.
2. GObjects count relationships and FUObjectItem geometry.
3. Coherent UObject and reflection layouts, transforms, flags, and traversal.
4. Raw/current-Xe pointer recipes, array geometry, ownership paths, SDK gaps,
   code windows, and native tail scans.
5. Capture-safety cardinality, payload, depth, and sampling limits.

Widen a bound or add an ABI adapter only with positive and negative fixtures.
Do not widen a search until an old value happens to match. Prove ordinary
gameplay values remain derived from captured declarations and live semantics;
do not add numeric or AOB fallbacks for them.

## Promote reviewed build-pinned authority

Only after the new identity and independent semantic/static evidence close:

1. Update the complete identity conjunction in `src/pinned_sdk.rs`.
2. Re-derive the three pinned locators, extraction offsets, cardinality limits,
   GNames/GObjects recipes, UObject/reflection layouts, transforms, flags, and
   sanity samples.
3. Update the definition ID/version and pinned replay fixtures together.
4. Prove an identity mismatch performs no reviewed registry reads.
5. Prove locator, layout, or sanity failure publishes no partial artifacts and
   leaves any prior artifact set unchanged.

Pinned facts may be valid inside the new complete identity boundary. They must
never generate, rank, select, or repair semantic discovery.

## Refresh presentation and selection intent

1. Add the exact new build scope to `canonical-name-catalog.toml` and re-prove
   every alias fingerprint from the captured SDK. Keep those predicates
   presentation-only.
2. Audit exact and hashed owner/property paths in `offset-selections.toml`
   against the new SDK declarations. Preserve runtime targets, compatibility,
   aliases, and selected layout losslessly.
3. Never write resolved numeric offsets into the selection manifest.
4. Re-prove that the full semantic route rejects a supplied selection manifest.

## Refresh evidence, tests, and duplicate surfaces

1. Update build-labeled fixtures for pinned capture, catalog decoding,
   reflection layout, ambiguity, corruption, and relocation behavior.
2. Preserve useful old-build fixtures as historical oracles and prevent
   production imports from them.
3. Compare root YAML, pinned AOB constants, pattern-catalog initialization
   seeds, test constants, and documentation examples. Treat unexplained drift as
   a hard failure; document intentional authority-specific differences.
4. Record every rejected pattern and unsupported hypothesis in the evidence
   note so the next refresh does not repeat failed research.

## Run integrity gates

1. Run `cargo fmt -- --check`.
2. Run focused pinned, catalog, decoder, bootstrap, reflection, runtime, and
   `LiveCapture` replay tests affected by the diff.
3. Run `cargo test` after focused tests pass.
4. Rescan the exact accepted catalog strings in both static and live tools and
   perform read-only family smoke checks when those tools are available.
5. Run the post-edit surface snapshot and account for every difference.
6. Run `graphify update .` after code or documentation changes.
7. Inspect the final diff for copied RVAs, offsets, keys, transforms, generated
   output, or reference-project values entering semantic inputs.

## Report the authorization boundary

Report:

- changed and unchanged-but-revalidated surfaces;
- build identity and authority models actually proven;
- accepted AOBs/decoders and all rejected alternatives;
- semantic envelope or ABI changes;
- canonical/selector and fixture changes;
- focused/full test and graph-update results; and
- unavailable verification as explicit blockers.

Do not claim Build-Pinned or Semantic Authority beyond the evidence actually
collected. A safe partial refresh is preferable to an invented completion.
