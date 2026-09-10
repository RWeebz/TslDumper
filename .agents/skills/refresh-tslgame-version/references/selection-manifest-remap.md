# Remapping `offset-selections.yaml` across a build

The selection manifest addresses classes and properties by their **raw** SDK
names, and this engine rehashes its obfuscated `*<hex>` symbols every build. A
refresh therefore invalidates every selector that names one. On 0x6AA24AEC that
was 72 of them, and it is the last thing standing between a green capture and a
green `offset-generator --generate`.

None of this is guesswork if you do it in the right order.

## Pick the reference index

You need a previous SDK index **with a populated property list**. That is not
always the most recent one: 2609.1.1.65 used FField-backed reflection and
published aggregates with no properties at all, so it is useless as a reference
even though it is newer. 2608.1.2.9 was the newest usable index for the
0x6AA24AEC refresh.

Check before you start:

```python
sum(len(a.get('properties') or [])
    for pkg in d['packages'].values()
    for k in ('classes','structs')
    for a in pkg.get(k) or [])
```

Keep that index. Deleting old output directories costs you the only remap
reference you have.

## Align, then validate — never guess

The procedure that worked:

1. **Align declarations first**, per package and per kind, so obfuscated
   *owners* resolve before you try their properties. Key each declaration on its
   plain name, or on `('?', super_cpp_name, size)` when obfuscated.
2. **Align properties within each aligned owner**, ordered by offset. Key each
   property on its plain name, or on `('?', property_class, element_size)` when
   obfuscated. Plain-named properties are the anchors that carry the alignment
   across insertions and deletions.
3. Map `equal` blocks 1:1. Map a `replace` block 1:1 only when both sides have
   the same length. Inside an unequal `replace` block, map only those signatures
   whose multiplicity matches on both sides.
4. **Validate every single mapping** against
   `(property_class, element_size, array_dim)`. A signature mismatch is dropped,
   not guessed. This is the rule that makes the whole thing safe: a wrong offset
   published to an external consumer is far worse than a missing one.

That resolved 60 of 72 on 0x6AA24AEC.

## Owners that alignment cannot reach

For an obfuscated owner with no positional match, score new declarations in the
same package by **plain-property-set overlap** (Jaccard), with a small bonus for
a matching super. Accept only a decisive winner — overlap above ~0.55 *and* a
clear margin over the runner-up. That resolved another 694 owners globally.

Confirm each accepted owner by printing both property lists side by side: a
genuine match shows an identical property sequence under a uniform offset shift.
If it does not, you have the wrong class.

## Path-step owners come free

`path step 2 must declare struct Pkg::Name reached by the preceding inline
struct` tells you the answer outright. Parse the generator's own error text,
rewrite that step's owner, and loop until the errors stop. Do not try to derive
these by hand.

## The residue

Expect around a dozen that no automated rule resolves. Resolve each one from
structural evidence and **record the evidence in the research note** — a future
refresh will need to re-audit these, and a bare hash mapping is not auditable.

Evidence that proved decisive on 0x6AA24AEC, roughly in order of strength:

- **Uniqueness.** Both builds hold exactly one `BoolProperty` with a non-null
  packed-bool mask in `TslPlayerStateBase`; that forces `PLAYER_STATE_KILLED`
  with no positional reasoning at all. Check for a uniquely-typed candidate
  before anything else.
- **Elimination.** Both builds hold exactly two `StructProperty` of size 12 in
  that class, and the other one is nailed by following `PlayTime` — so the
  target is forced.
- **Constant delta from a plain anchor.** The target is the first `IntProperty`
  after `Team`, at `Team+16` in both builds.
- **Adjacency patterns.** A `Bool` / `Enum` / `Map(80)` triple reproduces
  exactly; the first of an adjacent `ArrayProperty` pair preceding
  `WeaponGunData`.
- **Sibling ordering.** Two `UCurveBase` subclasses both shrank by 8 bytes,
  preserving their size order.

Corroborate before accepting. An anchored-neighbourhood guess that fails its
backward check is a wrong guess, and the check is cheap: count same-signature
entries to the *next* plain anchor as well as from the previous one, and require
both ordinals to agree.

If a selector genuinely cannot be resolved, say so and leave it — do not emit a
plausible offset. Publishing a wrong live-consumer offset is the one outcome
this whole procedure exists to prevent.

## Verify

`offset-generator --generate` against the refreshed index is the check. Iterate
until it reports zero `is missing` and zero `is invalid`; the only remaining
complaints should be the authority requirements that semantic mode satisfies.
