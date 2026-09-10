---
name: refresh-pattern-catalog
description: Recover, verify, and safely update this repository's TslGame Pattern Catalog AOB locators, replay tests, and research evidence, triaging the family's accumulated signatures against the new build before any research and escalating to reverse engineering only for roles that genuinely lost their site. Cheat Engine MCP + Lua scripting owns bounded AOB scans, disassembly, bytes, live probes, the shellcode-copy Xenuine primitive, and structural memory scans. Ghidra MCP is the final fallback — used only to decompile a CE-selected static function when Cheat Engine + Lua cannot answer the question. Use when a build change makes a XeDecrypt, GNames, GObjects, UObjectLayout, ReflectionLayout, or GWorld entry stale, missing, over-broad, or ambiguous, or when accepted and rejected signature research must be preserved.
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

1. Before editing YAML or source, attach read-only Cheat Engine to the intended
   process/module and bind it to the build's first PE dump. Ghidra is opened
   later, on demand, only when a CE-nominated function needs decompilation
   (see the parent skill's tier order). Never substitute an old RVA or
   guessed member offset when live identity cannot be established.
2. Resolve Cheat Engine process/module, AOB, disassembly, address/protection,
   and bounded-read capabilities once. Also confirm the Cheat Engine Lua
   tier is usable (exercise `executeCodeLocalEx` on a trivial constant-
   returning stub) so the shellcode-copy Xenuine primitive is available
   when this family's recovery needs it. Resolve Ghidra's decompiler tool
   only when a specific CE-nominated function must be decompiled. Do not
   use Ghidra search, reference, instruction-listing, memory-map, or
   byte-read tools for this workflow.
3. Create the family evidence row before scanning. Update it after every raw
   match set, decoder result, live rejection, or accepted identity so a retry can
   resume from the last proven boundary.
4. Run one bounded CE search per entry. Begin with at most 100 results whenever
   the tool exposes a limit; paginate or refine explicit truncation, and never
   replace a timed-out bounded search with an unbounded retry. Preserve separate
   match/decoder accounting per catalog entry.

## Triage the family's existing signatures first

Run this before any static or live research. Reverse engineering is the
escalation path for an entry, not the entry point for a family. The full ladder
is
[signature-first-triage.md](../refresh-tslgame-version/references/signature-first-triage.md).

1. Rescan every accumulated version of this family's entries against the new
   build, oldest through newest. An older version sometimes matches again after
   a refactor reverts a shape, and that saves the family outright.
2. When a build-specific entry is lost, scan its update-resilient sibling before
   anything else. If the sibling holds, the family drifted only in offsets or
   constants: accept it through the normal semantic gate, read the new
   displacements out of the matched bytes, and add a build-specific entry
   recording them.
3. For entries still lost, run the relaxation ladder — prefix probe, suffix
   probe, immediate relaxation, skeleton probe — to bracket the drifted byte
   range and assign a drift class.
4. Try re-anchoring before full research. A restructured pattern usually still
   has a live site and lost only its anchor: rebuild from the containing
   function's prologue, from a caller whose pattern still holds, or from an
   adjacent role in the same family.
5. Continue to full static and live research only for roles that reached the
   structural class or failed re-anchoring.

Triage nominates candidate sites and predicts cost. It is never acceptance
authority: every nominated site still passes the unchanged decode and
exactly-one-live-semantic-identity gates below, and no tie is ever broken by a
similarity score, prefix length, scan order, match index, or a previous build's
RVA.

## Reproduce and bound the failure

1. Record the current failure as zero matches, decode rejection, semantic
   rejection, or ambiguity. Preserve its candidate accounting. Include the
   triage rung that matched, or that all rungs failed.
2. Record PE timestamp, image size, and hash in research notes. Treat them as
   evidence identifying the fixture, never as selection inputs.
3. Use known RVAs only to navigate static/live evidence and check decoded
   results. Never put them in the catalog or use them to choose a match.
4. Keep Cheat Engine operations read-only **on the target process**. Do
   not patch, inject a thread into TslGame.exe, write into TslGame's
   memory, allocate pages in TslGame's address space, or alter the
   attached process while researching a locator. Running the
   shellcode-copy Xenuine primitive **inside Cheat Engine's own process**
   (see the parent SKILL) is permitted and expected for structural
   discovery — that is not a target-process action.
5. Preserve the exact baseline capture state/log when the family failure was
   observed. Do not rerun a completed baseline merely to recover output that is
   already recorded.

## Collect independent static and live evidence

1. Inspect PE identity, sections, candidate bytes, and instruction boundaries
   through Cheat Engine and the PE dump. When Ghidra is later opened for
   a specific escalated function, confirm it is loaded from the same
   dumped image before decompiling.
2. Use CE AOB results and bounded disassembly to nominate containing functions.
   Convert each address to a module-relative RVA. **Try Cheat Engine + Lua
   verification first** — sample cohorts, cohort-based BitMix probes,
   anchor scans, and encrypted-form searches (parent SKILL §7a) resolve
   most structural questions without opening Ghidra. Escalate the single
   function to Ghidra decompilation only when CE disassembly + Lua
   verification cannot classify its role or extract its constants.
3. Use data-table patterns only as navigation or corroboration when repeated
   tables cannot identify one semantic role.
4. Generate candidate signatures from stable opcodes, register flow, and
   operand shapes. Wildcard relocations, RIP/branch displacements, addresses,
   keys, cookies, transform constants, and other build-varying immediates.
5. Scan the exact candidate string in Cheat Engine and record the complete
   bounded match set. Read the exact bytes for every match, decompile each
   containing static function in Ghidra, and explain any CE/decompiler role
   disagreement before continuing.

## Decode before accepting

1. Use the existing closed decoder kind for the target family. If the candidate
   needs a new decoder grammar, stop and treat that as a separate reviewed code
   change rather than smuggling semantics into the AOB.
2. Decode every CE match. Check instruction boundaries, module ranges, readable
   targets, executable placement where applicable, the Ghidra-decompiled
   consumer role, and family-specific relationships from the checklist.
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
2. When the family drifted only in offsets or constants, publish both entries:
   the update-resilient pattern that survived, and a build-specific pattern
   recording this build's exact displacements. The resilient entry carries the
   next update; the build-specific entry makes the next drift measurable. Keep
   superseded versions rather than deleting them — the accumulated history is
   what the next refresh's Tier 0 rescan searches.
3. Update the owning research note with build identity, exact AOB, wildcard
   rationale, static/live counts, decoded-target evidence, semantic result, the
   triage rung and drift class, and all rejected alternatives. Record a failed
   investigation even when no catalog change is safe.
4. Add or update a catalog contract fixture and a replay-backed test at the
   `ValidatedPatternCatalog -> LiveCapture/CaptureResult` boundary. Include a
   negative case proving distinct viable identities remain ambiguous.
   For a GNames count-width change, also poison the bytes adjacent to each valid
   32-bit count so the replay rejects accidental qword reads.
5. Preserve the target's existing production mechanism. For XeDecrypt, use the
   bounded patched executable-copy path in the existing decrypt module.
6. If several entries changed for one family, promote them together only when
   the decoder and exactly-one semantic result close over their combined alias
   set. Otherwise keep successful and blocked entries explicitly separate.

Use Cheat Engine for interactive bounded probes. Use the repository's driver
transport and capture runner for complete GNames/GObjects walks, bulk reads, and
authority-bearing captures; do not emulate those walks with thousands of MCP
read calls.

For a whole-build refresh, rerun semantic capture through
`.agents/skills/refresh-tslgame-version/scripts/run_refresh_capture.ps1 -Mode semantic`.
Generated offsets belong to that semantic route. Never add semantic or
post-SDK flags to the default pinned route.

## Verify the repository state

1. Run `cargo fmt --all -- --check`.
2. Run `cargo clippy --all-targets -- -D warnings`.
3. Run the focused catalog, decoder, and `LiveCapture` replay tests.
4. Run `cargo test --all-targets` when focused tests pass.
5. When an attached process and static program are available, rescan the exact
   catalog string in Cheat Engine, decompile every accepted containing function
   in Ghidra, and perform the family-specific read-only smoke check.
6. Remove `TEMP_REFRESH`, debug-print, and manual live-research probes before
   final verification.
7. Run `graphify update .` after code or documentation changes.
8. Report the catalog change, semantic evidence, rejected candidates, test
   results, and any verification that could not be performed.

## XeDecrypt worked example

Read the complete `XeDecrypt` section of
`docs/research/tslgame-production-aob-research.md`. The current accepted example
demonstrates the required distinction:

- a function-level UObject-index consumer matches once in Cheat Engine and its
  containing static function closes the expected data flow in Ghidra's
  decompiler;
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
