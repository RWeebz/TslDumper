# Recovering field decoders when the constants are not in the code

Use this when a UObject/UProperty field decoder has to be recovered and the
usual route — find the consumer, read the immediates — is unavailable.

On build 0x6AA24AEC an AOB scan of *all executable memory* for the InternalIndex
xor key (`0xD5EE83FF`) returned **zero in-module sites**. The constants are not
code immediates on that build. Every one of the five UObject field decoders was
recovered algebraically instead, in a fraction of the time a Ghidra hunt would
have taken.

Check this first: scan for the previous build's key as a 4-byte pattern. If it
appears in `.text`, the classic route works and you should use it. If it returns
nothing, come here rather than opening Ghidra.

## Why this works

Every field transform in this game has been affine over GF(2):

```
raw = M(value) XOR K          M linear, K constant
```

That has a consequence worth internalising: **differences cancel the constant.**
`raw_i XOR raw_0 = M(value_i XOR value_0)`, so the difference set is the image of
a linear map and you can study it without knowing a single plaintext.

## Step 1 — Dump a cohort

Dump `raw` for one field across a few tens of thousands of objects. Stride-sample
the whole GObjects array; do not take a contiguous prefix, which over-samples
one allocation era.

Write the cohort to a file and do the algebra offline in Python. Do not try to
do linear algebra in CE Lua — it is slow, and the 30 s `CE_MCP_TIMEOUT` will
truncate it mid-scan.

## Step 2 — Read the parameters off the annihilator

Compute the span of `{raw_i XOR raw_0}`, then its **annihilator** — the
functionals that vanish on that span. The annihilator is exactly the set of
decoder output bits that must be identically zero, and its low-weight vectors
hand you the rotate/shift/mask directly:

| Annihilator shape | What it means |
| --- | --- |
| weight-2 pairs `{b, b+16}` | 32-bit encode of the form `y XOR rotl(y,16)` |
| weight-2 pairs `{b, b+32}` | the 64-bit analogue |
| weight-1 singletons | those input bits are identically zero; they bracket the mask windows |

Worked example (Name.Index, 0x6AA24AEC): the annihilator was exactly eleven
weight-2 pairs `{b, b+16}` for `b` in 4..14, which pinned rotate 15 with a
shl-1 high-half mask. Two candidate shapes survived; ground truth chose between
them.

Once you have candidate `(R, SL, LM, SR, RM)`, search them against the cohort
with the constraint that the decoded value must be in range for the field
(name index < element_count, pointer bits 42..63 zero, and so on). Require the
map to be **injective on the span** — a candidate whose rank is short by one is
a candidate that silently collapses two distinct values.

## Step 3 — Ground truth for the constant

The constant needs at least one known plaintext. Cheapest sources, in order:

**Pointer fields.** Intersect `{decoded XOR addr : addr in GObjects}` across a
few objects. Three or four objects pin it uniquely. Verify by requiring that
*every* sampled object decodes to an address actually present in the array —
that is a much stronger check than "looks like a heap pointer".

**Name.Index.** `GObjects[0..3]` are always the CoreUObject package, `Object`,
`Interface`, and the game module's package. `Class(Class(x))` is a fixpoint
whose name is `Class` and whose Outer is the CoreUObject package. Any object
with `Outer == 0` is a package, and package names start with `/` — which makes
package objects a cheap source of dozens of extra anchors.

**Offset_Internal.** UFunction parameters are free ground truth: a function whose
`PropertiesSize` equals its single child's `ElementSize * ArrayDim` has that
child at offset 0. On 0x6AA24AEC that yielded 2901 samples covering 46 of the
50 selector cases without any reverse engineering at all.

## Step 4 — Anchor hygiene (do not skip this)

**Cross-check anchors for linear consistency before you search.** Reduce the
anchor differences by Gaussian elimination: if a difference reduces to zero, its
name difference must reduce to zero too. A nonzero residual means one of the
anchors in that combination is wrong.

This matters because the two failure modes are not symmetric:

- a *dependent* wrong anchor shows up immediately as a nonzero residual;
- an *independent* wrong anchor is silent, and poisons the entire solve.

On 0x6AA24AEC a single wrong inferred anchor (`/Game/DesignData`) made the shape
search return zero solutions with no indication why. The fix was to score each
candidate map against every anchor and look for the one anchor satisfied by
*none* of them — that is your bad anchor.

Prefer anchors you can derive structurally (package objects, the UClass
fixpoint) over anchors you inferred from a name that "looks right".

## Step 5 — Verify live, not on the cohort

Re-verify the finished decoder against the live process over the full array, not
against the file you solved on. Acceptance evidence that is worth recording:

- InternalIndex: decoded value equals the slot index, thousands of samples,
  zero mismatches.
- Class / Outer: every sample decodes to an address present in GObjects (Outer
  additionally null on exactly the top-level packages).
- Name: every object in range, and the object graph reads back sensibly —
  `Actor`/`HUD`/`ActorComponent` under `/Script/Engine` is the fastest smell
  test there is.

## When this does not apply

The method needs affinity. If the difference set is not XOR-closed, the
transform is not affine in the raw value and this whole approach is void — go
back to the consumer disassembly. Test XOR-closure explicitly before investing
in the solve; it is a few lines and it fails fast.

Related: the `gf2-annihilator-field-decoders` auto-memory note, and the worked
0x6AA24AEC recovery in
`docs/research/tslgame-build-refresh-6AA24AEC-20260910.md`.
