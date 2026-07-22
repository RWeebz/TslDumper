# C++ SDK as the primary automatic output

**Status:** Superseded in part by ADR 0008. The C++ SDK remains the primary
output. The SDK index is optional for standalone `sdk-dump` and mandatory for
`run` because it drives Offset Generation.  
**Date:** 2026-07-16

## Context

`run` captured a complete SDK Snapshot, but required the curated Offset Manifest
to resolve before it wrote the SDK index or rendered C++ headers. A stale SDK
Selector therefore failed an otherwise valid GObjects Walk. The deprecated
`--gen-rust` and `--gen-toml` paths also mixed downstream consumer aliases and
Native Offsets into the automatic SDK-dump workflow.

The reference TslDumper establishes the desired boundary: after SDK bootstrap,
all reflected classes, structs, enums, functions, and properties are rendered
without requiring a curated list of consumer offsets.

## Decision

`run` always writes the SDK index and renders the package-organized C++ SDK from
the captured SDK Snapshot. Normal SDK capture requests only SDK Bootstrap
Profile providers and cannot be blocked by Offset Manifest resolution.

`--gen-rust`, `--gen-toml`, and `--auto-dump` remain accepted as deprecated
compatibility flags. They emit a warning and do not alter output. Rust and TOML
Offset Manifest generation is retired from the normal run path.

Catalog resolution remains available only through explicit audit or validation
workflows. Those workflows may fail on missing required selectors, but only
after the C++ SDK and SDK index have been emitted.

Offline `--reuse-dump` renders the verified SDK index as C++ directly. It does
not require Offset Manifest resolution unless an audit or comparison mode was
explicitly requested.

## Consequences

- Automatic SDK generation matches the GObjects-driven reference workflow.
- Obfuscated or renamed properties remain present under their current reflected
  names instead of blocking the dump.
- Downstream semantic aliases and Native Offsets no longer define whether SDK
  capture succeeds.
- `sdk-audit` remains available for catalog maintenance, but the catalog is not
  part of the default SDK completion gate.
- The generated C++ SDK and machine-readable SDK index are the supported normal
  outputs.

## Supersedes

This supersedes ADR 0003 where it makes Offset Manifest resolution part of the
normal `run` completion gate or requires normal `run` to preserve Rust/TOML
consumer-manifest output. ADR 0003 remains applicable to explicit `sdk-audit`,
comparison, and validation workflows.
