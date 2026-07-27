---
status: accepted
date: 2026-07-27
---

# Fingerprint stable code and bound runtime decrypt routines

## Context

The build-pinned route originally treated the SHA-256 of the complete
reconstructed mapped image as one identity field. That representation is not
stable across TslGame invocations. ASLR changes the mapped image base, and
runtime decryption and writable process state change reconstructed non-code
sections even when the reviewed build and locator-bearing code are unchanged.

Two elevated captures of one invocation produced full-image SHA-256
`F2C10E17825D857D3D098398A922AF41800B67E3E0C35FA8751EDF7DFF7689C9`, while
the reviewed dump had SHA-256
`17F13F0B9E100CEC5A02150604FFCC97477C7CBFCDCE606F62BCBD86045D9F20`.
Their `.text` bytes were identical. The reviewed `.text` section is RVA
`0x1000`, size `0x0F137000`, SHA-256
`2B52764E4C4AC70585E1424BF7C4961C0E921BA881076437B1D54C324F093716`.

XeDecrypt is also materialized in a runtime executable region outside the PE
image. Its address and instruction length can change between invocations. Two
observed invocations resolved the same locator-backed storage RVA
`0x1047DA28` to different function addresses and produced prepared callable
lengths of 40 and 44 bytes. A fixed 35-byte copy truncated an instruction and
omitted the terminal return, causing `0xC0000005` when invoked.

## Decision

Reviewed Build-Pinned SDK Authority identifies this build with the conjunction
of PE timestamp, `SizeOfImage`, and the reviewed `.text` section identity:
section name, RVA, size, and SHA-256. The full reconstructed-image hash and the
runtime image base remain research evidence, not production gates.

After that gate, XeDecrypt, GNames, and GObjects are still obtained only through
their reviewed bounded locators and extraction rules. No persisted absolute
address is authority. XeDecrypt storage is resolved in the current invocation,
and each selected routine is captured from a bounded probe, decoded as
straight-line x86-64 through its first terminal return, and rejected on invalid,
truncated, branching, or return-free code. The copied executable allocation is
sized from the post-patch byte buffer, because keyed preparation grows the
routine by three bytes.

A runtime decrypt routine is not required to lie inside the TslGame module.
Canonical address, readable executable bytes, accepted prologue/ABI shape, and
bounded decoded termination are the relevant invariants.

## Consequences

- Per-run image bases and mutable/decrypted data sections do not reject the same
  reviewed build.
- A changed locator-bearing `.text` section still fails before locator
  resolution or registry reads.
- Locator patterns, decoded targets, live registry sanity, and transactional
  publication remain mandatory; the stable code fingerprint does not replace
  them.
- Runtime XeDecrypt address and routine-length variation is accepted only within
  the bounded decoded grammar.
- Historical whole-image hashes remain useful for identifying individual dump
  artifacts, but are no longer described as the current production identity.

## Supersedes

This ADR supersedes ADR 0014 only where ADR 0014 requires the complete
reconstructed-image SHA-256 as the third identity field. ADR 0014's explicit
route separation, reviewed locators/layouts, fixed sanity checks, limited
outputs, and transactional publication boundary remain accepted.

## Rejected alternatives

- **Ignore all code identity and trust only timestamp plus image size** —
  rejected because coarse PE metadata can identify different code.
- **Require one absolute image base or XeDecrypt address** — rejected because
  both legitimately vary by invocation.
- **Keep a fixed XeDecrypt copy length** — rejected because it already produced
  a truncated live routine and cannot express the decoded terminal boundary.
- **Require XeDecrypt to be inside the module image** — rejected because the
  validated runtime materialization is an executable allocation outside it.
