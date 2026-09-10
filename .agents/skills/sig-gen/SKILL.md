---
name: sig-gen
description: "Check the pattern catalog for a reusable or relaxable signature first, then generate and verify a globally unique AOB signature for any TslGame offset using the driver-based Python tool, falling back to Cheat Engine MCP when the driver is unavailable. Publishes both a build-specific and an update-resilient flavor."
argument-hint: "<displacement> [displacement2...] or --rva <hex>"
---

# AOB Signature Generation

Reuse a catalog signature when one still works; generate a new one only when
none does. Generation uses the Python scanner at `scripts/sig_gen.py`, or Cheat
Engine MCP when the driver is unavailable.

## Prerequisites

- TslGame.exe running
- `pattern-catalog.yaml` readable — step 0 searches it before anything else
- For the driver path: driver active on port 9095, Python 3 with `capstone`
  installed, and the `external/probe_requested_offsets.py` probe module present
- For the fallback path: Cheat Engine MCP attached read-only to the process

## Workflow

### 0. Check the catalog before generating anything

A new signature is the last resort, not the first move. `pattern-catalog.yaml`
accumulates every signature this repository has accepted, across all builds.

1. Find the entries whose `target` covers what you need and scan each against
   the running build, oldest version through newest. An older version sometimes
   matches again after a refactor reverts a shape.
2. If a build-specific entry is lost, scan its update-resilient sibling. A
   sibling that holds means the target drifted only in offsets or constants —
   read the new displacements out of the matched bytes and stop. No generation
   needed.
3. If nothing holds, relax the closest failed pattern before generating from
   scratch: wildcard its immediates and displacements, then its operands
   entirely. A pattern that matches after relaxation localizes the drift and
   usually becomes the new signature directly.

Only generate a fresh signature when the target has no usable catalog ancestor.
The full ladder is in
[signature-first-triage.md](../refresh-tslgame-version/references/signature-first-triage.md).

### 1. Parse the user's request

Identify what the user wants a signature for. Common forms:

- **Displacement**: `0x3E0` — a struct-member offset used in `[reg+disp]` instructions
- **Multiple displacements**: `0x628 0x824` — find sites that reference both (vector cluster)
- **Known RVA**: `0xD50E2C0` — a code address to generate a signature from directly

### 2. Run the scanner

Execute from the `scripts/` directory:

```
# Single displacement
python sig_gen.py --displacement 0x3E0

# Multiple displacements (finds combined sites)
python sig_gen.py --displacement 0x628 0x824 --vector-cluster

# Known RVA
python sig_gen.py --rva 0xD50E2C0 --context 30

# With full verification (slow but definitive)
python sig_gen.py --displacement 0x3E0 --verify-full
```

Key flags:
- `--scan-size N` — MB of .text to scan for displacement hits (default 16)
- `--verify-full` — verify uniqueness across entire .text (~247MB, takes minutes)
- `--vector-cluster` — require all given displacements within 128 bytes
- `--sig-lengths 20 24 28 32 40 48` — byte lengths to try (default shown)
- `--output FILE` — write results to a file

### 3. Evaluate results

The tool prints candidate signatures ranked by anchor type. Prefer:

1. **Direct instruction anchor** — signature starts at the instruction using the displacement
2. **Function start anchor** — signature starts at the containing function's prologue

Function-start anchors survive updates better than mid-function bodies: prologues
carry callee-saved register order and frame setup, which change less often than
the instruction stream inside a function.

Every signature is globally unique (1 match in the entire `.text`) and as short
as possible while staying unique. Beyond that, generate the signature in two
flavors and publish both.

**Build-specific** — struct displacements, transform constants, and masks kept
as literal bytes. Only relocatable bytes are wildcarded: RIP-relative
displacements, relative call/jump targets. Precise, and expected to break when
the layout drifts. This is the record of what this build actually looked like.

**Update-resilient** — the same pattern with every build-varying byte also
wildcarded: struct-member displacements, encryption keys, masks, rotation and
shift amounts, stack frame sizes, security cookies. Only the opcode skeleton,
register flow, and role-defining branches stay fixed. This is the entry that
carries the next update.

A displacement may only be wildcarded when the family's closed decoder derives
it from the match. Wildcarding a byte no decoder reads discards information —
prefer the build-specific entry there and let the resilient one stop short.

Do not fix a current key or displacement merely because it makes the pattern
unique, and do not wildcard past the point where the pattern stops identifying
one semantic role.

### 4. If the tool finds no unique signature

- Try longer `--sig-lengths` (e.g. `48 56 64`)
- Try a different anchor point using `--rva` on a nearby instruction
- Widen the scan with `--scan-size 32` to find more candidate sites
- Try `--verify-full` on a candidate that was unique in the window

### 5. Verify with full scan

If you didn't use `--verify-full` initially, run a follow-up verification:

```
python sig_gen.py --rva <match_rva> --verify-full
```

### 6. Add to pattern-catalog.yaml

Publish both flavors, with a comment on each recording what is wildcarded and
why:

```yaml
# <build>: build-specific record. <what the displacements currently are>
- id: tslgame-<target>-<descriptor>-v<n>
  target: <target_name>
  aob: "<literal-displacement AOB>"
  decoder: <decoder_name>_v1
  max_matches: 1
# Update-resilient: wildcards <the build-varying bytes> so the pattern
# survives <the specific drift it is meant to absorb>.
- id: tslgame-<target>-<descriptor>-v<n+1>
  target: <target_name>
  aob: "<wildcarded AOB>"
  decoder: <decoder_name>_v1
  max_matches: <bound>
```

Follow existing naming conventions in the catalog. The `id` should be descriptive
and versioned. Set `max_matches: 1` for signatures verified as globally unique;
give the resilient entry whatever bound its own scan actually produced, since
wildcarding usually widens the match set.

Never delete a superseded version. The accumulated history is exactly what the
next build refresh rescans first, and an old version sometimes matches again
after a refactor reverts a shape.

### 7. Run tests

```
cargo test --all-targets
```

Ensure the new catalog entry doesn't break existing tests.

## Extraction formulas

When documenting or implementing a decoder, note how to extract the offset from
the matched bytes. Common patterns:

- `*(u32*)(match + N)` — read 4 bytes at offset N from match start
- Function-start anchors need `disp_offset` to locate the target instruction

## Troubleshooting

- **Driver connection refused**: Check the driver is running and TslGame.exe is
  active. If the driver cannot be brought up, fall back to Cheat Engine MCP and
  run the same algorithm by hand — see below.
- **No displacement hits**: The offset may not be used as `[reg+disp]` in code;
  try `--rva` if you know a code address from prior analysis
- **Too many hits**: Use `--vector-cluster` with neighboring struct fields, or
  focus on float instructions for FVector/float fields
- **Read failures**: Some .text pages may be paged out; the tool handles this
  with safe_read fallbacks, but results in those regions may be incomplete

## Cheat Engine MCP fallback

When the driver is unavailable, the tool's algorithm reproduces directly through
Cheat Engine MCP. Do not substitute CE's built-in `generate_signature` — it
emits short patterns with displacements baked in as literal bytes, which is the
opposite of what survives an update.

Run the same steps the tool would:

1. `aob_scan_module` the closest existing catalog pattern to get a match address.
2. `read_memory` backwards from the match to find the containing function's
   entry: the `CC` padding boundary, where a `CC` byte is followed by a non-`CC`
   byte.
3. `disassemble` from the function start to get instruction boundaries — you
   need these to know which bytes are opcodes and which are operands.
4. `read_memory` the candidate window and build the pattern by hand, wildcarding
   per the byte classification in step 3 above: `[rip+disp32]` last 4 bytes,
   `call`/`jmp rel32` bytes 1-4, `jcc rel32` bytes 2-5, plus every build-varying
   displacement and immediate for the resilient flavor.
5. `aob_scan_module` the candidate at increasing lengths (20, 24, 28, 32, 40, 48)
   until the match count is acceptable, and record the count that results.

This path is slower and entirely manual, so prefer the driver when it is
available. The acceptance requirements are unchanged either way.
