---
name: refresh-tslgame-version
description: Rediscover and refresh this repository for a newly updated TslGame build with Cheat Engine MCP as the primary process, module, AOB, disassembly, and bounded live-memory research tool; use Ghidra MCP only to decompile static functions selected from Cheat Engine evidence. Then update Reviewed Build-Pinned SDK Authority, the semantic Pattern Catalog, non-AOB discovery envelopes, compatibility projections, canonical names, selectors, fixtures, tests, and research evidence. Use when a TslGame update causes a pinned identity mismatch, stale or ambiguous AOBs, semantic capture failures, changed reflection/runtime layouts, uncertain native fields or mirrors, or a request to recover, onboard, or certify a complete new game version.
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
5. Read [references/mcp-build-refresh-walkthrough.md](references/mcp-build-refresh-walkthrough.md)
   completely before attaching Cheat Engine or opening Ghidra. Keep its tool
   boundary: Cheat Engine owns discovery/scanning/live reads; Ghidra only
   decompiles bounded static functions selected by module-relative CE evidence.
6. Read [references/capture-runner.md](references/capture-runner.md) before the
   first live capture. Use its deterministic launcher instead of assembling
   elevated commands by hand.
7. Inspect the worktree and preserve unrelated changes. Never treat dirty graph
   output as a reason to skip graph queries.
8. Smoke-test Cheat Engine first: identify the process/module and perform one
   bounded read. Then identify one reachable Ghidra instance/program and prove
   that one CE-derived function RVA can be decompiled. Record the result once.
   Missing CE blocks live promotion; missing Ghidra blocks static promotion but
   does not forbid explicitly labeled CE-only evidence collection.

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
   process. If the executable must be imported, obtain separate authorization to
   mutate the selected Ghidra project.
5. Choose one final state: `complete`, `partial`, or `blocked`. Never call a
   refresh complete without both the required static and live evidence.

Keep these milestones distinct:

| Milestone | Required evidence |
| --- | --- |
| Semantic dump and offsets accepted | Successful semantic capture with SDK, dumps, index, `offsets.rs`, provenance, and discovery report |
| Build-pinned SDK accepted | Successful default pinned capture after promotion; no semantic or post-SDK flags |
| Whole-version refresh complete | Both milestones plus static/live rescans, tests, surface diff, evidence, and graph update |

A generated `offsets.rs` satisfies only the first milestone. Do not report the
whole-version refresh complete while pinned live acceptance or another required
gate remains blocked.

## Preflight capture and elevation

1. Perform `pe-dump` first into a build-scoped output directory. Record the
   dumped file, PE timestamp, image size, and hash before pattern research or
   Ghidra import. Do not begin with a broad MCP search.

   ```text
   cargo run -- pe-dump --memory-transport process --process TslGame.exe --output <build-output>/TslGame_dump.exe
   ```

   Process transport is the default and needs no kernel driver; it reads the
   attached process directly and, when it can open the target, requires no
   elevation. Switch to `--memory-transport driver --driver 127.0.0.1:9095`
   only when process reads are blocked or a physical/bulk read is required.
2. Choose unique output paths for the pinned baseline, semantic iterations, and
   final pinned acceptance. Never reuse one output directory across authority
   routes.
3. Render both commands without attachment:

   ```text
   pwsh -NoProfile -File .agents/skills/refresh-tslgame-version/scripts/run_refresh_capture.ps1 -Mode semantic -Output <semantic-output> -PlanOnly
   pwsh -NoProfile -File .agents/skills/refresh-tslgame-version/scripts/run_refresh_capture.ps1 -Mode pinned -Output <pinned-output> -PlanOnly
   ```

4. Use the same launcher for every actual live capture. It builds once, requests
   Windows elevation when needed, records `<output>.capture-state.json`, logs to
   `<output>.capture.log`, and validates the route-specific artifact set.
5. Check elevation at the first baseline capture, not at the final release gate.
   If the state remains `awaiting_elevation` and no elevated child or dumper
   starts, do not start another sudo process. Ask the user to approve UAC or run
   the exact launcher from an administrator PowerShell 7 session. Continue only
   offline/static work until that handoff closes.
6. Never add `--generate`, a selection manifest, a Pattern Catalog, or semantic
   runtime options to pinned mode. Semantic mode owns offset generation; pinned
   mode intentionally stops after transactional SDK publication.

## Recover the new values with the MCP walkthrough

Execute the walkthrough in this order for the new build:

1. Resolve the live Cheat Engine process/module, verify its PE identity, and
   bind it to the first PE dump. Then open that dump in Ghidra for decompilation.
2. Resolve only the Ghidra decompiler capability. Do not use Ghidra byte search,
   reference search, instruction listing, memory reads, or pattern scanning.
   Resolve Cheat Engine process/module, AOB, disassembly, protection, address,
   and bounded read capabilities instead.
3. Reproduce the old catalog and pinned failures without seeding the recovery
   with old RVAs, offsets, keys, transforms, match indices, or generated output.
4. Use Cheat Engine to enumerate candidate AOBs, inspect bounded disassembly,
   read exact bytes, and perform live probes. Start every search at a maximum of
   100 results where the adapter supports a limit; paginate or refine when the
   result is truncated, and never retry the same search unbounded after timeout.
5. Convert CE addresses to module-relative RVAs and use Ghidra only to decompile
   the containing static functions. Use the decompiler to explain consumer data
   flow and rejection witnesses; return to CE for all additional searches,
   bytes, instructions, match enumeration, and memory observations.
6. Decode every CE match with the repository-owned decoder and close each
   candidate with bounded CE reads plus the repository's typed validator. Use
   the repository driver transport for complete registry walks or bulk capture;
   do not turn Cheat Engine into an unbounded GNames/GObjects dumper.
7. Require one distinct live-semantic identity after equivalent aliases are
   normalized. Preserve zero-match, rejected, and ambiguous investigations.
8. Treat operand width as part of a typed identity. In particular, never infer a
   GNames count width from a successful wider read: its high bytes may be
   padding. Prove the load width statically, inspect both dwords live, and retain
   the narrowest sufficient semantic read when 4-byte and 8-byte probes alias.
9. Promote only facts that crossed the complete static, decode, live-semantic,
   replay, and authority-specific gates described by the walkthrough.

Do not invoke Cheat Engine write, allocation, injection, Auto Assembler,
debugger, pause, or code-execution tools. Ghidra and Cheat Engine observations
are research evidence; they never become semantic authority by themselves.

## Snapshot the version-sensitive surfaces

Run the deterministic inventory before edits and again after verification:

```text
python .agents/skills/refresh-tslgame-version/scripts/snapshot_version_surfaces.py --root . --output <temporary-before-or-after.json>
```

Keep snapshots temporary unless they are needed as review evidence. Summarize
their meaningful differences in the Markdown evidence note. Investigate any
unexplained change in a version-sensitive source, catalog, selector, or fixture.

## Reproduce the new-build boundary

1. Run the default route first through the capture launcher and preserve its
   exact fail-closed result. A new identity should be rejected before reviewed
   registry/layout use.
2. Run the explicit semantic route separately through the capture launcher and
   preserve candidate accounting for every failure: zero AOB matches, decoder
   rejection, semantic rejection, unsupported ABI, or ambiguity.
3. Do not allow either route to rescue the other. Never seed semantic selection
   with old pinned RVAs, offsets, keys, transforms, catalog order, or match order.
4. Classify every inventory surface as changed, unchanged but revalidated, not
   applicable, or blocked.

Update the build-scoped evidence note after every family or newly closed
invariant. Treat it as the resume checkpoint: on retry, read the last proven
boundary and continue from there instead of repeating completed MCP research.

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

For each family, follow the matching family section in the MCP walkthrough.
Record the complete bounded CE match set and the Ghidra decompilation result for
each containing function; decode every match, retain rejected candidates,
canonicalize only proven aliases, and require exactly one live-semantic
identity. Refresh the AOB and closed decoder grammar as one contract. If the
current decoder cannot express the new instruction shape, make that a separately
reviewed code-and-fixture change; never embed extraction logic or an accepted
address in YAML.

## Revalidate non-AOB discovery

Exercise every relevant envelope in the version-surface reference, including:

1. GNames root/count geometry, physical count-load width, padding behavior, and
   entry layout. Keep count-field reads separate from the root recipe's
   `inner_storage_rva` checkpoint.
2. GObjects count relationships and FUObjectItem geometry.
3. Coherent UObject and reflection layouts, transforms, flags, and traversal.
4. Exact reflected aggregate bounds and occupied intervals, aligned SDK-gap and
   native-tail candidates, Raw/current-Xe pointer recipes, array geometry,
   ownership paths, and code windows.
5. Reflected-primary versus compatibility-mirror classification. Keep a
   reflected declaration authoritative for its role; treat an unreflected
   coordinate as a mirror only after bounded samples decode to the same exact
   retained identity. Require travel, streaming, teardown, and recreation
   observations before claiming lifecycle equivalence, and record untested
   states rather than upgrading build/session evidence.
6. Independent closure for downstream native roles. Equality between a
   reflected field and a candidate mirror may nominate a bounded comparison,
   but it cannot prove another edge such as the Level-to-Actor-Container path;
   re-derive that edge from its own pointer recipe, container grammar, exact
   retained identities, ownership/order invariants, and exactly-one result.
7. Capture-safety cardinality, payload, depth, and sampling limits.

Widen a bound or add an ABI adapter only with positive and negative fixtures.
Do not widen a search until an old value happens to match. Prove ordinary
gameplay values remain derived from captured declarations and live semantics;
do not add numeric or AOB fallbacks for them. Do not collapse two coordinates
merely because their current encrypted payloads are equal; preserve their
primary/mirror classification and lifecycle evidence separately.

## Promote reviewed build-pinned authority

Only after the new identity, independent semantic/static evidence, and a
successful semantic dump with generated offsets close:

1. Update the complete identity conjunction in `src/pinned_sdk.rs`.
2. Re-derive the three pinned locators, extraction offsets, cardinality limits,
   GNames/GObjects recipes, UObject/reflection layouts, transforms, flags, and
   sanity samples.
3. Update the definition ID/version and pinned replay fixtures together.
4. Prove an identity mismatch performs no reviewed registry reads.
5. Prove locator, layout, or sanity failure publishes no partial artifacts and
   leaves any prior artifact set unchanged.
6. Run the default pinned route through `run_refresh_capture.ps1 -Mode pinned`.
   Compare its build identity, registry counts, SDK shape, canonical overlay, and
   reviewed layouts with the accepted semantic capture. Do not expect or request
   `offsets.rs` from this route.

Pinned facts may be valid inside the new complete identity boundary. They must
never generate, rank, select, or repair semantic discovery.

## Refresh presentation and selection intent

1. Add the exact new build scope to `canonical-name-catalog.toml` and re-prove
   every alias fingerprint from the captured SDK. Keep those predicates
   presentation-only.
2. Audit exact and hashed owner/property paths in `offset-selections.yaml`
   against the new SDK declarations. Preserve runtime targets, compatibility,
   aliases, and selected layout losslessly.
3. Never write resolved numeric offsets into the selection manifest.
4. Re-prove that the full semantic route rejects a supplied selection manifest.
5. Treat legacy external GNames scalars as named projections, not independent
   discoveries: external `GNAMES` may map to the accepted
   `GNAMES_INNER_STORAGE` checkpoint when that consumer resumes there, while
   `GNAMES_PTR_READ` maps to `GNAMES.chunks_member_offset`. Validate the reader
   with name IDs `1 = ByteProperty`, `2 = IntProperty`, and
   `3 = BoolProperty`; never hard-code their ephemeral live class addresses.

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
5. Keep exploratory disassembly, prints, live attachments, and ad hoc ignored
   tests out of the final source tree. If a temporary probe must enter a test
   module, mark it `TEMP_REFRESH` and remove it before final verification.

## Run integrity gates

1. Run `cargo fmt --all -- --check`.
2. Run `cargo clippy --all-targets -- -D warnings` so commit hooks do not expose
   avoidable lint failures after the expensive refresh.
3. Run focused pinned, catalog, decoder, bootstrap, reflection, runtime, and
   `LiveCapture` replay tests affected by the diff.
4. For every changed GNames count recipe, require a replay whose valid 32-bit
   counts have nonzero adjacent padding; an accidental 8-byte count read must
   fail that fixture.
5. Run `cargo test --all-targets` after focused tests pass.
6. Rescan the exact accepted catalog strings in Cheat Engine, decompile each
   accepted containing function in Ghidra, and perform bounded read-only family
   smoke checks.
7. Remove temporary probes and verify none remain:

   ```text
   rg -n "TEMP_REFRESH|operator research output|manual current-build.*research|DEBUG-.*refresh" src tests
   ```

8. Run the post-edit surface snapshot, compare it with
   `scripts/compare_version_surfaces.py`, and account for every difference.
9. Run `graphify update .` after code or documentation changes.
10. Inspect the final diff for copied RVAs, offsets, keys, transforms, generated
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
