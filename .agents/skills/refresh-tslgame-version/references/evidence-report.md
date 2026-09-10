# Version refresh evidence report

Create one Markdown note under `docs/research/`. Use these sections and omit no
section; write `not applicable` or `blocked` with a reason when needed.

## Scope and final state

- Target build and capture date
- Requested authority models: pinned, semantic, or both
- Final state: complete, partial, or blocked
- Static/live tools available and unavailable
- User authorization and read-only live-inspection statement

Record each acceptance milestone separately:

| Milestone | Output/state path | Result | Blocker |
| --- | --- | --- | --- |
| Semantic SDK, dumps, and generated offsets | | | |
| Reviewed build-pinned SDK | | | |
| Whole-version refresh | | | |

Do not infer the whole-version result from the semantic milestone.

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

## MCP session and capability resolution

Record the two Cheat Engine tiers separately. Ghidra rows document
whether the tier-3 fallback was needed at all this session.

| Adapter | Instance/process | Program/module | Exact tool/capability | Status |
| --- | --- | --- | --- | --- |
| Cheat Engine MCP (tier 1) | | | process/module enumeration | |
| Cheat Engine MCP (tier 1) | | | PE/section/address/protection reads | |
| Cheat Engine MCP (tier 1) | | | bounded AOB/search/disassembly | |
| Cheat Engine MCP (tier 1) | | | bounded read-only semantic probes | |
| Cheat Engine MCP + Lua (tier 2) | | | shellcode-copy Xenuine primitive (executed inside CE, not the target) | |
| Cheat Engine MCP + Lua (tier 2) | | | anchor-based memory scan / encrypted-form search / cohort BitMix verification | |
| Ghidra MCP (tier 3) | | | bounded static function decompiler (used only when tiers 1-2 could not resolve) | |
| Driver transport | | | complete registry walk/bulk capture | |
| Repository | | | decoder/validator/replay entry point | |

State that Cheat Engine (tier 1) owned discovery, match enumeration,
disassembly, bytes, and live probes on the target. State whether the
Cheat Engine Lua tier (tier 2) was exercised, and if so, list each
purpose. State that Ghidra (tier 3) was used only to decompile
CE-nominated static functions and that no Ghidra search, reference,
instruction-listing, memory-map, or byte-read tool was used. Record
missing capabilities as blockers. State that no Cheat Engine write,
allocation, injection, Auto Assembler, debugger, pause, or
code-execution tool was invoked against the target process. Lua-driven
allocation and code-execution **inside Cheat Engine's own process** is
allowed and expected; record each use.

## Capture sessions and elevation

| Route/pass | Output | State file | Log | Administrator token | Exit/status |
| --- | --- | --- | --- | --- | --- |
| Pinned baseline | | | | | |
| Semantic pass | | | | | |
| Final pinned acceptance | | | | | |

Record the exact `run_refresh_capture.ps1 -PlanOnly` argument array once per
route. If state stopped at `awaiting_elevation`, record that no dumper process
or output publication began. Do not count repeated UAC launch attempts as
independent capture evidence.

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

## Signature-first triage

Fill this in before any reverse engineering. One row per catalog entry, every
accumulated version included, across every family — not only the families
expected to have changed.

| Entry | Version | Tier 0 result | Rung that matched | Drift class | Bracketed byte range | Outcome |
| --- | --- | --- | --- | --- | --- | --- |
| | | | | | | |

Tier 0 result is `holds`, `over-broad`, or `lost`. Drift class is one of `none`,
`offset/constant`, `register allocation`, `tail restructure`, `prologue
restructure`, or `structural`. Outcome is `reuse`, `relaxation`, `re-anchor`, or
`escalation`.

For every entry whose class is not `none`, record which specific displacements,
constants, or registers changed, with old and new values. That delta is what
makes the next refresh cheap.

Only entries with outcome `escalation` appear in the reverse-engineering
evidence below. An entry that matched at some rung but failed its semantic gate
is recorded as blocked here and escalated, never accepted.

## Pattern-family evidence

Create one row per catalog entry that reached reverse engineering, not merely
one row per family. The **Recovery tier** column records the highest tier
that produced the accepted result: `T1` (Cheat Engine AoB/disassembly only),
`T2` (Cheat Engine + Lua — shellcode-copy Xenuine primitive, anchor scan,
encrypted-form search, cohort BitMix verification), `T3` (Ghidra
decompilation). Escalation is per entry, and lower tiers are always tried
first.

| Entry/family | Candidate AOB | CE matches | Recovery tier | Ghidra decompiled functions | Decoder result | Viable identities | Decision |
| --- | --- | ---: | :---: | ---: | --- | ---: | --- |
| | | | | | | | |

For each accepted or rejected candidate, record wildcard rationale, raw sites,
decoded targets, canonical aliases, semantic probes, sample sizes, and the
explicit acceptance/rejection reason. Reference the family-specific research
note when the evidence is too large for this table.

### Static recovery trace

For each entry, record which tier-2 Lua technique (if any) was applied
before opening Ghidra. Ghidra columns stay empty for entries resolved at
T1 or T2.

| Entry/family | CE search/anchor | T2 Lua technique | Ghidra-decompiled consumer/data flow | Rejection witness | CE byte window |
| --- | --- | --- | --- | --- | --- |
| | | | | | |

### Live semantic probes

| Candidate identity | CE reads performed | Bounds/sample | Invariants passed | Invariants failed | Decision |
| --- | --- | --- | --- | --- | --- |
| | | | | | |

## Non-AOB semantic closure

Record the old envelope, observed new-build shape, accepted envelope/adapter,
positive fixtures, negative fixtures, and ambiguity behavior for every changed
bootstrap, reflection, name, runtime, or safety assumption.

For GNames, include:

| Field | Root-relative offset | CE load/width | Ghidra-decompiled use | CE low dword | CE high dword | 4-byte decode | 8-byte decode | Decision |
| --- | ---: | --- | --- | ---: | ---: | ---: | ---: | --- |
| Element count | | | | | | | | |
| Chunk count | | | | | | | | |

Record `inner_storage_rva` and its resume operation separately as root-walk
evidence. Cite the padding-poison replay that proves detached count reads do not
depend on adjacent bytes.

For legacy consumers, record `GNAMES_PTR_READ` as the derived
`GNAMES.chunks_member_offset` compatibility projection. Record the driver/CE
smoke check that resolves name IDs 1, 2, and 3 to `ByteProperty`, `IntProperty`,
and `BoolProperty`; never preserve their live class addresses as constants.

For every unreflected native field or candidate compatibility mirror, include:

| Role | Owner-relative coordinate | Reflected status | Raw/Xe recipe | Decoded identity or structure | Samples/states | Classification |
| --- | ---: | --- | --- | --- | --- | --- |
| | | | | | | |

Keep the reflected declaration primary when it exists. Classify another
coordinate as a compatibility mirror only when its complete typed recipe and
decoded retained identity agree; encrypted-qword equality alone is insufficient.
Use `primary`, `compatibility mirror`, `independent native role`, `rejected`, or
`ambiguous` rather than calling two currently equal coordinates interchangeable.

When claiming fallback equivalence, record temporal coverage explicitly:

| Transition/state | Primary before/after | Candidate before/after | Identity/recipe equality | Divergence | Result |
| --- | --- | --- | --- | --- | --- |
| Stable repeated frames | | | | | |
| Map travel | | | | | |
| Level streaming | | | | | |
| Teardown | | | | | |
| World/level recreation | | | | | |

Write `not tested` for missing lifecycle observations. Stable-frame equality
authorizes only build-and-observed-state compatibility, not lifecycle-equivalent
fallback behavior.

Record downstream native edges independently of any mirror result:

| Edge/role | Candidate envelope | Pointer recipe | Container grammar | Exact identity and ownership/order proof | Decision |
| --- | --- | --- | --- | --- | --- |
| | | | | | |

For an Actor path, show separately how the Level-to-Actor-Container edge, array
header geometry, element recipe, retained Actor identities, and ownership/order
predicates close. Never cite CurrentLevel mirror equality as proof of that edge.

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
intentionally authority-specific, updated, or an unresolved conflict. Include
generated outputs and any user-scoped external consumer that retains a
compatibility coordinate; label it confirmation/output evidence and never a
discovery input.

## Verification

| Gate | Command/tool | Result |
| --- | --- | --- |
| Formatting | `cargo fmt -- --check` | |
| Lints | `cargo clippy --all-targets -- -D warnings` | |
| Focused tests | | |
| Full tests | `cargo test --all-targets` | |
| CE bounded rescan | AOB/search limit 100 where supported | |
| Ghidra static decompilation | accepted/rejected containing functions | |
| Live read-only probes/driver capture | | |
| Surface snapshot diff | | |
| Temporary-probe cleanup | `rg -n "TEMP_REFRESH|operator research output|manual current-build.*research|DEBUG-.*refresh" src tests` | |
| Semantic artifact set | capture state plus required files | |
| Pinned artifact set | capture state plus required files | |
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
