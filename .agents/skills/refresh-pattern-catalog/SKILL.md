---
name: refresh-pattern-catalog
description: Recover, verify, and safely update this repository's TslGame Pattern Catalog AOB locators, replay tests, and research evidence for XeDecrypt, GNames, GObjects, UObjectLayout, ReflectionLayout, or GWorld. Use when a TslGame build change makes a catalog entry stale, missing, over-broad, or ambiguous; when asked to derive or verify an AOB with Cheat Engine and Ghidra; or when accepted and rejected signature research must be preserved for future agents.
---

# Refresh Pattern Catalog

Refresh one locator family from current-build evidence without turning an RVA,
tool result, scan order, or uniqueness into production authority.

## Start from repository authority

1. Read the workspace `AGENTS.md`, `docs/CONTEXT.md`, and
   `docs/adr/0010-pattern-assisted-bootstrap-discovery.md` completely.
2. Run `graphify query "<failing family, decoder, and error>"` before browsing
   raw source. Use `graphify path` or `graphify explain` when relationships
   remain unclear.
3. Read [references/family-checklist.md](references/family-checklist.md), then
   read every research document it marks for the selected family.
4. Inspect the current catalog entry, closed decoder kind, semantic validator,
   and highest existing replay seam. Do not create a parallel resolver when the
   existing decoder or validator already owns the behavior.
5. When this is part of a whole-build refresh, read the parent
   [MCP walkthrough](../refresh-tslgame-version/references/mcp-build-refresh-walkthrough.md)
   and [capture-runner reference](../refresh-tslgame-version/references/capture-runner.md).
   Reuse its locked static/live image identity, capability map, session paths,
   and evidence note.

## Open one research session

1. Before editing YAML or source, call Ghidra MCP and read-only Cheat Engine MCP
   to identify the matching static program and live module. If either adapter is
   unavailable, stop with `blocked`; never substitute an old RVA or a guessed
   member offset.
2. Resolve Ghidra's dynamic read/search/instruction/decompiler/reference tools
   once and record them. Reuse the capability map for all families in the same
   build.
3. Create the family evidence row before scanning. Update it after every raw
   match set, decoder result, live rejection, or accepted identity so a retry can
   resume from the last proven boundary.
4. Batch independent Ghidra searches and Cheat Engine AOB scans when supported,
   but preserve separate match/decoder accounting per catalog entry.

## Reproduce and bound the failure

1. Record the current failure as zero matches, decode rejection, semantic
   rejection, or ambiguity. Preserve its candidate accounting.
2. Record PE timestamp, image size, and hash in research notes. Treat them as
   evidence identifying the fixture, never as selection inputs.
3. Use known RVAs only to navigate static/live evidence and check decoded
   results. Never put them in the catalog or use them to choose a match.
4. Keep Cheat Engine operations read-only. Do not patch, inject, allocate, or
   alter the attached process while researching a locator.
5. Preserve the exact baseline capture state/log when the family failure was
   observed. Do not rerun a completed baseline merely to recover output that is
   already recorded.

## Collect independent static and live evidence

1. Inspect the static executable in Ghidra and the attached module in Cheat
   Engine. Confirm that image identity and relevant bytes agree.
2. Find xrefs and code consumers around the research anchor. Prefer a consumer
   whose surrounding instructions expose the target's role and downstream use.
3. Use data-table patterns only as navigation or corroboration when repeated
   tables cannot identify one semantic role.
4. Generate candidate signatures from stable opcodes, register flow, and
   operand shapes. Wildcard relocations, RIP/branch displacements, addresses,
   keys, cookies, transform constants, and other build-varying immediates.
5. Scan the exact candidate string with both tools and record every match count
   and address in the research note. Explain disagreements before continuing.

## Decode before accepting

1. Use the existing closed decoder kind for the target family. If the candidate
   needs a new decoder grammar, stop and treat that as a separate reviewed code
   change rather than smuggling semantics into the AOB.
2. Decode every match. Check instruction boundaries, module ranges, readable
   targets, executable placement where applicable, and family-specific
   relationships from the checklist.
3. Canonicalize only proven aliases that resolve to the same semantic identity.
   Retain raw sites, decoded targets, and alias counts as evidence.
   Treat operand/read width as identity: a qword read that happens to share a
   dword candidate may only include padding. Never prefer the wider candidate
   without instruction-derived width evidence.
4. Require exactly one live-semantically viable identity. A unique AOB match is
   useful enumeration evidence but is never sufficient acceptance authority.
5. Fail closed on zero viable identities, multiple distinct identities,
   unsupported instruction shapes, unreadable memory, or static/live mismatch.
   Never break a tie using catalog order, scanner order, match index, or an RVA.

## Publish a verified refresh

Only after semantic closure:

1. Update the AOB, stable ID/version when its meaning changed, decoder kind, and
   bounded `max_matches` in `pattern-catalog.yaml`.
2. Update the owning research note with build identity, exact AOB, wildcard
   rationale, static/live counts, decoded-target evidence, semantic result, and
   all rejected alternatives. Record a failed investigation even when no
   catalog change is safe.
3. Add or update a catalog contract fixture and a replay-backed test at the
   `ValidatedPatternCatalog -> LiveCapture/CaptureResult` boundary. Include a
   negative case proving distinct viable identities remain ambiguous.
   For a GNames count-width change, also poison the bytes adjacent to each valid
   32-bit count so the replay rejects accidental qword reads.
4. Preserve the target's existing production mechanism. For XeDecrypt, use the
   bounded patched executable-copy path in the existing decrypt module.
5. If several entries changed for one family, promote them together only when
   the decoder and exactly-one semantic result close over their combined alias
   set. Otherwise keep successful and blocked entries explicitly separate.

For a whole-build refresh, rerun semantic capture through
`.agents/skills/refresh-tslgame-version/scripts/run_refresh_capture.ps1 -Mode semantic`.
Generated offsets belong to that semantic route. Never add semantic or
post-SDK flags to the default pinned route.

## Verify the repository state

1. Run `cargo fmt --all -- --check`.
2. Run the focused catalog, decoder, and `LiveCapture` replay tests.
3. Run `cargo test --all-targets` when focused tests pass.
4. When an attached process and static program are available, rescan the exact
   catalog string in Cheat Engine and Ghidra and perform the family-specific
   read-only smoke check.
5. Remove `TEMP_REFRESH`, debug-print, and manual live-research probes before
   final verification.
6. Run `graphify update .` after code or documentation changes.
7. Report the catalog change, semantic evidence, rejected candidates, test
   results, and any verification that could not be performed.

## XeDecrypt worked example

Read the complete `XeDecrypt` section of
`docs/research/tslgame-production-aob-research.md`. The current accepted example
demonstrates the required distinction:

- a function-level UObject-index consumer matches once in both Cheat Engine and
  Ghidra;
- its RIP-relative load at match offset `0x52` decodes the routine-storage
  research anchor;
- a supplied zero-filled data table matches 59 times and its tail 297 times, so
  it remains research-only evidence;
- equivalent storage aliases normalize by current-invocation routine entry
  points and ABI shape, while distinct routines remain ambiguous; and
- the accepted recipe continues through bounded bytecode copying and
  RIP-relative key patching rather than a new dynamic resolver.

Apply the same evidence discipline to other target families, but use their own
decoder and semantic closure checks from the family checklist.
