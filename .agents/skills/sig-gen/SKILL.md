---
name: sig-gen
description: "Generate and verify a globally unique AOB signature for any TslGame offset using the driver-only Python tool. No Ghidra or Cheat Engine MCP required."
argument-hint: "<displacement> [displacement2...] or --rva <hex>"
---

# AOB Signature Generation

Generate a globally unique Array-of-Bytes signature for a TslGame offset using
the driver-only Python scanner at `scripts/sig_gen.py`. The target process must
be running and the driver listening on `127.0.0.1:9095`.

## Prerequisites

- TslGame.exe running
- Driver active on port 9095
- Python 3 with `capstone` installed
- The `external/probe_requested_offsets.py` probe module present

## Workflow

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

A good signature:
- Is globally unique (1 match in entire .text)
- Uses displacements as literal bytes (not wildcarded)
- Wildcards only relocatable bytes: RIP-relative displacements, relative call/jump targets
- Is as short as possible while remaining unique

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

Once you have a verified unique signature, add it to `pattern-catalog.yaml`:

```yaml
- id: tslgame-<target>-<descriptor>-v1
  target: <target_name>
  aob: "<the AOB string>"
  decoder: <decoder_name>_v1
  max_matches: 1
```

Follow existing naming conventions in the catalog. The `id` should be descriptive
and versioned. Set `max_matches: 1` for signatures verified as globally unique.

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

- **Driver connection refused**: Check driver is running, TslGame.exe is active
- **No displacement hits**: The offset may not be used as `[reg+disp]` in code;
  try `--rva` if you know a code address from prior analysis
- **Too many hits**: Use `--vector-cluster` with neighboring struct fields, or
  focus on float instructions for FVector/float fields
- **Read failures**: Some .text pages may be paged out; the tool handles this
  with safe_read fallbacks, but results in those regions may be incomplete
