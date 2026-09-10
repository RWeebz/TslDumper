# Signature-First Triage

Reverse engineering is the most expensive step in a build refresh. Run it last.
This reference defines the cheap ladder that runs first: rescan what the catalog
already knows, measure how far the new build drifted from the signature before
it, and escalate only the entries that genuinely lost their site.

Escalation itself is tiered — Cheat Engine + Lua before Ghidra. See the
parent SKILL's *Tool preference order* section for the anchor rule; every
"escalate" decision in this reference means "run the family through the
tier-2 Lua techniques first (§7a in the walkthrough), and only reach for
Ghidra when those cannot resolve the drift".

## The one rule that bounds this whole stage

Similarity triage is **navigation and classification only**. It nominates
candidate sites and tells you how expensive a family will be. It is never
acceptance authority.

Every site this ladder nominates still passes the unchanged gates: full decode
through the family's closed decoder, bounded live probes, and exactly one
live-semantic identity. A tie is never broken by similarity score, prefix
length, scan order, match index, or the previous build's RVA.

If a rung of the ladder matches but the semantic gate fails, the entry is
**blocked**, not accepted. Record the failure and continue to the next rung.

## Before you start

1. The live process and module must already be resolved and bound to this
   build's first PE dump. Triage reads the new build; it never reasons from the
   old image alone.
2. Read the catalog once and group every entry by `target`. Each family carries
   an accumulated version history (`v1..vN`). You need the whole history, not
   just the newest entry.
3. Create the family evidence rows before scanning, exactly as the parent skill
   requires. Every rung below produces a row update.

## Tier 0 — Rescan the entire catalog

Scan **every** existing catalog AOB against the new build before touching
anything else, including entries for families you do not expect to have changed.

```text
mcp__cheatengine_mcp__aob_scan_module({
  module_name: "TslGame.exe",
  pattern: "<the exact catalog aob string>"
})
```

Record for each entry: match count, whether the count is inside the entry's
`max_matches` bound, and the RVA of every match. Classify each entry as:

- **holds** — matches within bound;
- **over-broad** — matches, but above bound;
- **lost** — zero matches.

Scan the older versions too, not only the newest. A refactor sometimes reverts a
shape and an older entry starts matching again. An older version that holds is a
legitimate result and saves the family outright.

Do not stop at the first holding entry in a family. Some families need several
roles closed (ReflectionLayout in particular); each role is triaged separately.

A family where every role holds still needs its semantic revalidation. Holding is
an enumeration result, not a passing grade.

## Tier 1 — Prefer the update-resilient sibling

Entries come in two flavors:

- **build-specific** — struct displacements, transform constants, and masks
  pinned as literal bytes. Precise, and expected to break on layout drift.
- **update-resilient** — those same bytes wildcarded, so only the opcode
  skeleton, register flow, and role-defining branches stay fixed.

When a build-specific entry is lost, scan its resilient sibling before doing
anything else. If the resilient sibling holds, the family drifted only in
offsets and constants and needs **no reverse engineering at all**:

1. Accept the resilient entry for this build after its normal semantic gate.
2. Read the exact displacements out of the matched bytes and record them.
3. Add a new build-specific entry for the record, so the next refresh has a
   precise baseline and a drift history.

A displacement may only be wildcarded when the family's closed decoder derives
it from the match. Wildcarding a byte no decoder reads discards information and
is not permitted — that constraint is unchanged from the walkthrough's byte
classification rules.

## Tier 2 — Localize the drift by relaxation

For an entry still lost after Tier 1, find *where* it broke before asking *why*.
Each probe below is one bounded scan. Stop at the first rung that matches.

**Prefix probe.** Scan the first k bytes of the failed pattern for decreasing k
(32, 24, 16, 12, 8). The largest k that still matches brackets the start of the
drift. Binary-search between the last matching and first failing k when the gap
matters.

**Suffix probe.** Same from the tail. Together with the prefix probe this
brackets the drifted region to a byte range.

**Immediate relaxation.** Wildcard every immediate and displacement operand in
the pattern, keeping opcodes and ModRM register fields fixed. This is the single
highest-value probe: if it matches, the drift is pure constants and offsets.

**Skeleton probe.** Wildcard all operands, keeping only opcode bytes. If this
matches but immediate relaxation did not narrow to a usable count, the
instruction shape survived and only operand encoding moved — usually register
reallocation.

## Tier 3 — Classify the drift and route the work

Map the ladder's result to a class. The class decides whether reverse
engineering is needed at all.

| Ladder result | Drift class | Route |
| --- | --- | --- |
| Full pattern holds | none | Semantic revalidation only |
| Resilient sibling holds | offset / constant | Accept resilient entry; record new displacements |
| Immediate relaxation holds | offset / constant | Wildcard the drifted immediates; promote to a resilient entry |
| Skeleton holds, immediates do not narrow | register allocation | Regenerate the pattern at the same site; re-verify cardinality |
| Prefix holds, suffix lost | tail restructure | Re-anchor on the surviving prefix; regenerate the tail |
| Suffix holds, prefix lost | prologue restructure | Re-anchor on a function-start or caller anchor |
| Nothing holds at skeleton level | structural | Full reverse engineering via the MCP walkthrough |

Only the last row requires the expensive path. Record the class in the evidence
note for every family — the distribution across families is the most useful
single predictor of how long the next refresh will take.

**Register-allocation drift: wildcard, do not regenerate.** The instinct on that
row is to regenerate the pattern at the same site, which produces a fresh
fixed-register signature that will break again the next time the register
allocator moves. Prefer wildcarding the ModRM register fields and keeping a
*semantic* anchor that cannot move — a call tail, a keyed-call ABI, a known
immediate. The 0x6AA24AEC GObjects entry is the worked example: the previous
signature matched zero sites purely because the count moved from `r10d` to `r8d`
and the cache-flag load from `4C 8B 1D` to `4C 8B 15`. Wildcarding the register
fields while keeping the array load anchored on the
`49 8B ?? / B9 imm32 / FF D0` XeDecrypt call tail restored it, and the resulting
entry is register-independent for future builds.

Watch for the sibling failure mode too: when a family's entry stops matching, the
prober may not fail loudly — it can fall through to a *stale sibling entry* that
still matches something. On 0x6AA24AEC that produced a confident-looking GObjects
candidate pointing at a 16-byte-stride reserve region. Always confirm that the
accepted candidate is the one your live evidence says it should be, not merely
that some candidate was accepted.

## Tier 4 — Re-anchor before rebuilding

A restructured pattern usually still has a live site; it lost its anchor, not its
role. Before full reverse engineering, try to re-anchor:

1. **Function-start anchor.** Scan backwards from a surviving fragment for `CC`
   padding to find the containing function's entry, and rebuild the pattern from
   the prologue. Prologues carry callee-saved register order and frame setup,
   which survive updates better than mid-function bodies.
2. **Caller anchor.** Find call sites reaching the surviving fragment and anchor
   on a caller whose own pattern still holds.
3. **Neighbor anchor.** Anchor on an adjacent role in the same family that still
   holds, then walk a bounded window to the lost role.

A re-anchored pattern is a new candidate, not a recovered one. It carries the
full byte-classification rationale and the full semantic gate like any other.

## Tier 5 — Escalate

Escalate to the MCP walkthrough's full recovery path only for entries that
reached the structural class or failed re-anchoring. Enter the walkthrough at
its evidence-collection stage with the triage result attached, so the expensive
research starts from a bounded region instead of a blank module.

Escalation follows the parent SKILL's tier order:

1. **First**, exhaust the Cheat Engine Lua techniques in
   [mcp-build-refresh-walkthrough.md §7a](mcp-build-refresh-walkthrough.md):
   shellcode-copy Xenuine primitive, anchor-based memory scan,
   encrypted-form search, adjacent-field triangulation, and cohort
   BitMix verification.
2. **Only if those cannot resolve the entry**, open Ghidra and decompile
   the specific function windows the Cheat Engine evidence has already
   nominated.

Escalation is per entry, never per family. A family with four roles where one
went structural escalates one role.

## Retiring an entry that can no longer be bounded

A rarer outcome than drift: an entry whose *shape* is still correct but is no
longer discriminating. When a compiler starts emitting a helper inline
everywhere, a signature that matched six sites last build can match five figures
this build and blow past the catalog's `max_matches` ceiling, which fail-closes
the whole catalog rather than just that entry.

Confirm it is genuinely unboundable before retiring. On 0x6AA24AEC the
short-jump XeDecrypt cold-consumer form was inlined at 12,559 byte-identical
sites — same storage target, same selector, same twenty-byte tail — and
narrowing on the key immediate, on the rel8 displacement, and by extending past
the jump each still selected the entire cohort. Decode the cohort first: if
every site resolves the same target, the entry is not *ambiguous*, just
unbounded, and the schema ceiling is the only real obstacle.

Retire such an entry only when a sibling still covers the family, and say so in
the comment: which sibling, how many sites it holds, and that it resolves the
same target. Raising `max_matches` is not the fix — the ceiling exists to keep a
capture bounded, and a five-figure cohort is exactly what it is there to stop.

## Record the drift, not just the result

For every entry the ladder touched, the evidence note records:

- previous accepted signature and its version;
- ladder rung that matched, or that all rungs failed;
- drift class from the Tier 3 table;
- the byte range the prefix/suffix probes bracketed;
- which specific displacements, constants, or registers changed, with old and
  new values; and
- whether the outcome was reuse, relaxation, re-anchor, or escalation.

This is what makes the *next* refresh cheap. A family whose drift class has been
offset-only for several consecutive builds should have its resilient entry
treated as the primary and its build-specific entry as the record — and a family
that goes structural repeatedly is a candidate for a different anchor strategy
entirely.

## What this stage may not do

- It may not seed semantic selection with an old RVA, offset, key, transform,
  catalog order, or match order.
- It may not accept a match because it appeared at a familiar address.
- It may not widen a `max_matches` bound so an old value fits.
- It may not promote a relaxed pattern that no closed decoder can read.
- It may not skip the exactly-one-live-semantic-identity requirement for an
  entry that held at Tier 0.
