---
name: refresh-tslgame-version
description: Rediscover and refresh this repository for a newly updated TslGame build, triaging the existing Pattern Catalog signatures against the new build first and escalating to Cheat Engine MCP + Lua scripting for structural recovery. Ghidra MCP is the final fallback — only reach for it when Cheat Engine + Lua cannot resolve a family. Update Reviewed Build-Pinned SDK Authority, the semantic Pattern Catalog, non-AOB discovery envelopes, compatibility projections, canonical names, selectors, fixtures, tests, and research evidence. Use when a TslGame update causes a pinned identity mismatch, stale or ambiguous AOBs, semantic capture failures, changed reflection/runtime layouts, uncertain native fields or mirrors, or a request to recover, onboard, or certify a complete new game version.
---

## Tool preference order (anchor)

Every discovery step in this skill uses this tiered preference. Move down the
list only when the higher tier genuinely cannot resolve the question:

1. **Cheat Engine MCP** — process/module resolution, PE reads, AOB scans,
   bounded disassembly, memory-protection queries, and typed field reads.
2. **Cheat Engine MCP + Lua scripting** — the shellcode-copy XeDecrypt
   pattern below, structural memory-scans (find an array by anchoring on a
   known pointer/value), inline math verification, and any calculation that
   would otherwise force a rebuild of the dumper. Lua runs execute code
   **locally in CE's own process** (never in the target), so the read-only
   contract on the target holds even when we invoke the copied Xenuine
   routine to compute encrypted↔plaintext pairs.
3. **Ghidra MCP** — reach for this only after the two Cheat Engine tiers
   can't answer. Its role in this refresh is bounded static function
   decompilation (byte-classification, control-flow disambiguation, and
   BitMix constant extraction from an inline decode). Do not use Ghidra
   byte search, references, instruction listing, memory-map, or byte
   reads — those are Cheat Engine's job.

Recording which tier each recovered fact came from is part of the
evidence note (see the pattern-family table in
[references/evidence-report.md](references/evidence-report.md)).

## The shellcode-copy XeDecrypt pattern (Cheat Engine Lua tier)

The game's XeDecrypt routines are self-modifying stubs allocated inside
TslGame.exe. They cannot be called in place from CE because their prologue
depends on a RIP-relative constant only valid at the original address. But
copying the shellcode, patching the RIP-relative prologue to consume the
key from RCX, and then executing the patched copy inside CE's own process
gives us a first-class `xe(key, value) -> plain` primitive that unlocks
every subsequent structural discovery (finding encrypted array pointers,
verifying UObject Class/Outer/Name decoders, computing ciphertext for
static-storage searches).

The reference implementation lives in
[`../external/src/game/decrypt.rs`](../../../external/src/game/decrypt.rs).
The Lua transcription of that pipeline is:

```lua
-- 1. Resolve the routine pointer from the accepted XeDecrypt storage RVA.
local module_base = 0x7FF704810000            -- CE getProcessInfo().modules
local xe_data_rva = 0x1177B728                -- dumper log's `data_rva`
local decrypt_ptr = readQword(module_base + xe_data_rva)

-- 2. Extract the derived key from the `lea rax, [rip+disp32]` at fn+3.
local d0 = readByte(decrypt_ptr + 3)
local d1 = readByte(decrypt_ptr + 4)
local d2 = readByte(decrypt_ptr + 5)
local d3 = readByte(decrypt_ptr + 6)
local disp = d0 | (d1<<8) | (d2<<16) | (d3<<24)
if disp >= 0x80000000 then disp = disp - 0x100000000 end
local decrypt_key = (decrypt_ptr + disp + 7) & 0xFFFFFFFFFFFFFFFF

-- 3. Copy the shellcode with two leading NOPs (the reference matches 1024
--    bytes; 1022 body bytes + 2 NOPs).
local sc = readBytes(decrypt_ptr, 1022, true)
local buf = {0x90, 0x90}
for i = 1, #sc do buf[#buf + 1] = sc[i] end

-- 4. Patch buf[3..9] (offsets 2..8) with `48 8B C1 90 90 90 90`
--    (mov rax, rcx ; NOPs). This is what turns the original single-arg
--    stub into a keyed `Xe(key=rcx, value=rdx)` primitive.
buf[3]=0x48; buf[4]=0x8B; buf[5]=0xC1
buf[6]=0x90; buf[7]=0x90; buf[8]=0x90; buf[9]=0x90

-- 5. Allocate PAGE_EXECUTE_READWRITE inside CE (not the target) and write.
local va  = getAddress("kernel32.VirtualAlloc", false)     -- LOCAL export
local mem = executeCodeLocalEx(va, 0, 4096, 0x3000, 0x40)  -- MEM_COMMIT|MEM_RESERVE, PAGE_EXECUTE_READWRITE
writeBytesLocal(mem, table.unpack(buf))

-- 6. Call it locally. RCX = key, RDX = value.
local function xe(value) return executeCodeLocalEx(mem, decrypt_key, value) end
```

Read-only contract: the shellcode COPY runs entirely inside Cheat
Engine's process. The target's memory is never mutated, no target thread
is created, no BE-hooked API is touched. Record every use of this
primitive in the evidence note as "Cheat Engine Lua shellcode-copy Xe";
do not describe it as a target-process invocation.

Use this primitive to:

- Find the encrypted static storage of a raw pointer P you already have:
  compute `Xe_encrypt(P)` and scan the module for the resulting bytes.
- Verify a BitMix64/BitMix32 hypothesis: read raw fields, decode with the
  candidate formula, check whether results resolve to canonical pointers
  or bounded indices.
- Recover the primary GObjects (or any encrypted array) even when
  BattlEye is otherwise blocking foreign thread creation on the target.

## Cheat-Engine-Lua-first structural discovery (before Ghidra)

Before opening Ghidra for a lost or restructured family, exhaust these
Cheat Engine Lua techniques:

1. **Anchor-based memory scan.** If a well-known object (BoolProperty
   UClass, GWorld, an active PlayerController) is reachable from a
   cached static pointer (`DAT_7ff717d776f8` for BoolProperty), read the
   cache, then scan the heap for arrays whose slot at the known
   InternalIndex equals that pointer. This is how the primary GObjects
   was found in build 2609.1.1.65 after the classic consumer probe
   pointed only at a subsidiary registry.
2. **Encrypted-form search.** Compute `Xe_encrypt(candidate_pointer)`
   with the shellcode-copy primitive, then run `AOBScan` for those
   bytes. Any hit inside the module's `.data`/`.rdata` is a candidate
   static storage.
3. **Adjacent-field triangulation.** Once one encrypted static is
   found, dump ±0x80 around it as qwords, apply the discovered Xe key,
   and look for known-good decoded values (array pointers, capacities,
   counts). The FUObjectArray meta struct almost always co-locates
   `{ array_ptr, capacity, count32 }`.
4. **Bounded live sample cohort.** For structural questions ("does
   InternalIndex live at +0x10 or +0x28 now?"), sample 8-16 UObjects
   drawn from disjoint slots of the primary array, apply candidate
   BitMix decoders at each 4-byte offset, and accept only the offset
   where the decoded values match the sampled slots' indices.

5. **GF(2) annihilator solve.** When a field decoder's constants are not code
   immediates at all — scan for the previous build's key and get zero
   in-module hits — do not open Ghidra. Every transform in this game is
   affine, so the annihilator of the difference span hands you the
   rotate/shift/mask directly and structural ground truth pins the
   constant. This recovered all five UObject decoders on build
   0x6AA24AEC. Procedure, ground-truth sources, and the anchor-hygiene
   rule that keeps it honest:
   [references/decoder-recovery-gf2.md](references/decoder-recovery-gf2.md).

Escalate to Ghidra only when:

- A pattern requires understanding control flow across a bounded window
  the disassembler cannot lay out cleanly.
- BitMix constants must be extracted from an inline decode whose exact
  register allocation is easier to read as decompiled pseudocode.
- A structural rewrite (a new consumer shape entirely) needs data-flow
  evidence to distinguish role assignments.

The next section preserves the Ghidra fallback contract for those cases.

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
   completely before attaching Cheat Engine. Cheat Engine owns all discovery,
   scanning, disassembly, and live reads. Ghidra is not required.
6. Read [references/signature-first-triage.md](references/signature-first-triage.md).
   The catalog's accumulated signatures are the first tool against a new build,
   not the walkthrough. Reverse engineering is the escalation path, not the
   entry point.
7. Read [references/capture-runner.md](references/capture-runner.md) before the
   first live capture. Use its deterministic launcher instead of assembling
   elevated commands by hand.
8. Inspect the worktree and preserve unrelated changes. Never treat dirty graph
   output as a reason to skip graph queries.
9. Smoke-test Cheat Engine: identify the process/module and perform one
   bounded read. Missing CE blocks the entire refresh.

## Define completion before changing code

1. State whether the refresh targets Build-Pinned Authority, Semantic Authority,
   or both. A whole-version refresh normally requires both.
2. Create one build-scoped Markdown evidence note under `docs/research/` using
   [references/evidence-report.md](references/evidence-report.md).
3. Record the target PE timestamp, `SizeOfImage`, reviewed `.text` identity,
   game-version text, capture date, static-program identity, and live-process
   identity. Label load addresses and PIDs ephemeral.
4. Require a user-authorized attached process for live semantic conclusions.
   Keep Cheat Engine read-only **on the target process**: do not patch,
   inject a thread into TslGame.exe, write into TslGame's memory, allocate
   pages in TslGame's address space, or alter the target in any way.
   Executing the shellcode-copy Xenuine primitive **inside Cheat Engine's
   own process** (see the tier-2 section above) is permitted and expected
   for structural discovery — it is not a target-process invocation.
5. Choose one final state: `complete`, `partial`, or `blocked`. Never call a
   refresh complete without the required live evidence.
Keep these milestones distinct:

| Milestone | Required evidence |
| --- | --- |
| Semantic dump and offsets accepted | Successful semantic capture with SDK, dumps, index, `offsets.rs`, provenance, and discovery report |
| Build-pinned SDK accepted | Successful default pinned capture after promotion; no semantic or post-SDK flags |
| Whole-version refresh complete | Both milestones plus static/live rescans, tests, surface diff, evidence, and graph update |

A generated `offsets.rs` satisfies only the first milestone. Do not report the
whole-version refresh complete while pinned live acceptance or another required
gate remains blocked.

**Order the two acceptance runs correctly.** `offset-generator --generate` cannot
be satisfied by a build-pinned index whenever `offset-selections.yaml` requests
External Consumer Coverage or any runtime-discovery target — a pinned index
structurally cannot supply Current-Invocation Semantic Authority, so the
generator will keep reporting those as unmet no matter how many selectors you
fix. Get the semantic capture green first:

```
cargo r -- run --semantic-discovery --pattern-catalog pattern-catalog.yaml --output <dir>
cargo r -- offset-generator --index <dir>/sdk-index.json --generate
```

The semantic run does not accept `--selections`; it loads the manifest from the
default path and publishes the selected catalog itself, so a failing selector
aborts the *capture*, not just the generator. Fix the manifest against the
pinned index first — that iteration is much faster — and only then re-run the
semantic capture.

## Preflight capture and elevation

1. Perform `pe-dump` first into a build-scoped output directory. Record the
   dumped file, PE timestamp, image size, and hash before pattern research.
   Do not begin with a broad MCP search.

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

## Triage with existing signatures before reverse engineering

Run [references/signature-first-triage.md](references/signature-first-triage.md)
in full before entering the MCP walkthrough. Reverse engineering is the last
resort for an entry, not the first move for a build.

1. Rescan every catalog AOB against the new build, including entries for
   families you do not expect to have changed and every accumulated version in
   each family's history. Classify each entry as holds, over-broad, or lost.
2. For each lost build-specific entry, scan its update-resilient sibling. A
   family whose resilient entry holds drifted only in offsets and constants and
   needs no reverse engineering: accept the resilient entry through its normal
   semantic gate, read the new displacements out of the matched bytes, and add a
   build-specific entry for the record.
3. For entries still lost, run the relaxation ladder — prefix probe, suffix
   probe, immediate relaxation, skeleton probe — to bracket the drifted byte
   range and assign a drift class.
4. Route by drift class. Only the structural class enters the walkthrough's full
   recovery path. Offset, constant, register-allocation, and restructure classes
   are resolved by relaxation or re-anchoring at a fraction of the cost.
5. Escalate per entry, never per family. A family with four roles where one went
   structural escalates one role.
6. Record every entry's previous signature, matching rung, drift class,
   bracketed byte range, and changed values in the evidence note before moving
   on.

Triage is navigation and classification only. It nominates candidate sites and
predicts cost; it is never acceptance authority. Every nominated site still
passes the unchanged decode, bounded live probe, and exactly-one-live-semantic
identity gates. Never break a tie with a similarity score, prefix length, scan
order, match index, or the previous build's RVA. An entry that matches at some
rung but fails its semantic gate is blocked, not accepted.

## Recover the new values with the MCP walkthrough

Enter this stage only for entries triage classified as structural or that failed
re-anchoring. Attach the triage result so recovery starts from a bounded region
instead of a blank module. Follow the tier order at the top of this skill:
exhaust Cheat Engine + Lua before opening Ghidra.

Execute the walkthrough in this order for the new build:

1. Resolve the live Cheat Engine process/module, verify its PE identity, and
   bind it to the first PE dump.
2. Resolve Cheat Engine process/module, AOB, disassembly, protection, address,
   and bounded read capabilities. Confirm the Lua tier is usable by exercising
   `executeCodeLocalEx` on a trivial constant-returning stub before you rely
   on the shellcode-copy Xenuine primitive.
3. Reproduce the old catalog and pinned failures without seeding the recovery
   with old RVAs, offsets, keys, transforms, match indices, or generated output.
4. Use Cheat Engine to enumerate candidate AOBs, inspect bounded disassembly,
   read exact bytes, and perform live probes. Start every search at a maximum of
   100 results where the adapter supports a limit; paginate or refine when the
   result is truncated, and never retry the same search unbounded after timeout.
5. Convert CE addresses to module-relative RVAs. Use CE disassembly to trace
   consumer data flow and find rejection witnesses.
6. Decode every CE match with the repository-owned decoder and close each
   candidate with bounded CE reads plus the repository's typed validator. Use
   the repository driver transport for complete registry walks or bulk capture;
   do not turn Cheat Engine into an unbounded GNames/GObjects dumper.
7. When the classic AoB-only probe returns an unpopulated candidate (all-zero
   slots, sentinel entries, or a count that doesn't match sampled slots), run
   the Cheat Engine Lua techniques from the tier-2 section above — anchor
   scans, encrypted-form searches, and shellcode-copy Xe verification —
   before assuming the family is beyond static discovery. In build 2609.1.1.65
   the classic GObjects consumer AoB pointed at a subsidiary registry, and
   only the anchor scan + encrypted-form search located the primary array's
   real storage RVA.
8. Only after the two Cheat Engine tiers are exhausted, attach Ghidra and
   decompile the specific function windows that need control-flow or
   BitMix-constant clarity. Ghidra's role is bounded decompilation of a CE-
   nominated function, not free-form navigation.
9. Require one distinct live-semantic identity after equivalent aliases are
   normalized. Preserve zero-match, rejected, and ambiguous investigations.
10. Treat operand width as part of a typed identity. In particular, never infer
    a GNames count width from a successful wider read: its high bytes may be
    padding. Prove the load width from CE disassembly, inspect both dwords
    live, and retain the narrowest sufficient semantic read when 4-byte and
    8-byte probes alias.
11. Promote only facts that crossed the complete decode, live-semantic, replay,
    and authority-specific gates described by the walkthrough.

Never invoke a Cheat Engine tool that writes, allocates, injects, assembles,
debugs, pauses, or executes **against the target TslGame.exe process**. The
shellcode-copy Xenuine primitive is authorized only for local execution
inside Cheat Engine (see the tier-2 section above) and produces research
evidence — a decoded value still has to pass the family's semantic gate
before it becomes authority.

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

Enter each family through signature-first triage and carry its drift class in.
Families that held at Tier 0 or resolved by relaxation need revalidation and an
entry update, not rediscovery. Follow the matching family section in the MCP
walkthrough only for the roles triage escalated.

For every role actually researched, record the complete bounded CE match set and
CE disassembly for each containing function; decode every match, retain rejected
candidates, canonicalize only proven aliases, and require exactly one
live-semantic identity. Refresh the AOB and closed decoder grammar as one
contract. If the current decoder cannot express the new instruction shape, make
that a separately reviewed code-and-fixture change; never embed extraction logic
or an accepted address in YAML.

When a family drifted only in offsets or constants, publish both entries: the
update-resilient pattern that survived and a build-specific pattern recording
this build's exact displacements. The resilient entry is what carries the next
update; the build-specific entry is what makes the next drift measurable.

## Read a zero-candidate error as a validator failure first

Semantic discovery reports structural absence the same way whether the locator
missed or a *validator* rejected good data. Before hunting a locator, check
whether the pipeline found the thing and then threw it away.

On build 0x6AA24AEC, `GNames semantic enumeration yielded 0 complete
root/chunk/count recipes` was not a locator problem at all: the root, chunks
pointer, both counts, and the full chunk geometry were all resolving correctly,
and the enumeration failed on the last step because `probe_entry_name` rejected
the pool's final populated entry — the font face `"-Bold"` — against a charset
filter that only allowed `[A-Za-z0-9_/.]`. FName text is not
identifier-restricted; font faces, display names with spaces, and this engine's
own `*<hex>` symbols are all normal.

The cheap discriminator is to reproduce the pipeline's own steps in CE Lua
against the live process and see how far they get. If your Lua walk resolves
what the dumper says it cannot find, the defect is in a bound or a filter, not
in a signature.

Two related gates worth checking when semantic mode refuses a build the pinned
path already handles:

- an identity-gated short-circuit placed *after* a bail it does not depend on
  (the reviewed UObject tuple never consults an instruction window, so it must
  not sit behind the UObject-layout locator requirement); and
- a validator whose bound was calibrated on one build's data (`max_matches`,
  charset, length, window size) rather than on the ABI.

Widen such a bound only with the evidence that the rejected data is legitimate,
and record what the old bound excluded.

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

### Remapping the selection manifest

`offset-selections.yaml` addresses declarations by raw SDK name, and this engine
rehashes its obfuscated `*<hex>` symbols every build, so a refresh invalidates
every selector naming one. Remap them by aligning the newest previous index that
has a populated property list against the new SDK, validating every mapping
against `(property_class, element_size, array_dim)` and dropping — never
guessing — the ones that do not match. Full procedure, including which evidence
is strong enough to pin the residue by hand:
[references/selection-manifest-remap.md](references/selection-manifest-remap.md).

Note that the reference index is not always the most recent one; a build whose
reflection published no properties is useless here. Do not delete old output
directories during a refresh.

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
6. Rescan the exact accepted catalog strings in Cheat Engine and perform
   bounded read-only family smoke checks.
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
- the signature-first triage result per entry: matching rung, drift class, and
  whether the outcome was reuse, relaxation, re-anchor, or escalation;
- accepted AOBs/decoders and all rejected alternatives;
- semantic envelope or ABI changes;
- canonical/selector and fixture changes;
- focused/full test and graph-update results; and
- unavailable verification as explicit blockers.

Do not claim Build-Pinned or Semantic Authority beyond the evidence actually
collected. A safe partial refresh is preferable to an invented completion.
