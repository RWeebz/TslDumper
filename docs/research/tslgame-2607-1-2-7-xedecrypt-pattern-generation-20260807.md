# TslGame 2607.1.2.7 XeDecrypt pattern-generation evidence

**Status:** Revalidated for instruction-candidate enumeration and alias
canonicalization. This record evaluates the closed `xe_decrypt_storage_v3`
direct-cold-consumer grammar. A decoded routine-storage candidate remains
subject to the existing ABI, extent, inverse-pair, and live semantic checks.

## Build and scope

| Field | Value |
| --- | --- |
| User build label | `2607.1.2.7` |
| PE timestamp | `0x6A705790` |
| `SizeOfImage` | `0x19C66000` |
| Imported Ghidra program | `/current-6A705790/TslGame_dump.exe` |
| CE mode | Read-only; no write, allocation, injection, debugger, pause, Lua, or live-function execution |

| Catalog ID | Target | Decoder | Bounded match ceiling |
| --- | --- | --- | ---: |
| `tslgame-xedecrypt-direct-cold-consumers-v4` | `xe_decrypt` | `xe_decrypt_storage_v3` | 16 |

## Evidence

| Observation | Result |
| --- | --- |
| CE process/module identity and PE header | PID `34736`, 64-bit `TslGame.exe`; module base `0x7FF7D2810000`, module size `0x19C66000`, and PE timestamp `0x6A705790`, read earlier in this unchanged read-only session. |
| Bounded executable AOB match set | 14 executable sites, within the catalog ceiling of 16, at RVAs `0x0C6B318D`, `0x0CA0CDCB`, `0x0CCB7A65`, `0x0D005888`, `0x0D40F032`, `0x0D9727B9`, `0x0DB4B553`, `0x0DB9BDD1`, `0x0DC49FB6`, `0x0DE77340`, `0x0DE77758`, `0x0DE77C1B`, `0x0DE78033`, and `0x0DE797F8`. |
| Direct-cold instruction/dataflow | Every site starts with a RIP-relative `mov rax, [routine_storage]`, moves `rcx` to `rdx`, materializes the keyed first argument in `ecx`, makes an indirect `call rax`, preserves the result in `rdx`, and rejoins its caller by a relative branch. CE disassembly resolves every initial load to the same storage candidate. |
| Decoded storage accounting | The closed decoder produces 14 raw sites and one canonical routine-storage candidate. This canonicalization is instruction-derived; it is not a choice of site or key. |
| CE-selected Ghidra decompilation | Ghidra defined and decompiled five selected containing functions, confirming their consumers invoke the same routine in GObjects/object-lifecycle paths. It reported no defined function at the other nine selected sites. No Ghidra search, artificial function creation, or synthetic boundary was used. |
| Current fixture/replay | `current_20260805_xe_direct_consumers.hex` records all 14 CE-read 25-byte windows at their module RVAs, including the complete rejoin branch. `current_20260805_xe_direct_rejoins.hex` records each branch target's executable tail because the closed decoder requires it. `repository_xedecrypt_catalog_canonicalizes_every_current_direct_cold_consumer` requires exact accounting `(14 raw, 1 decoded)` and the test-only decoded-storage oracle. |
| Semantic closure | The accepted 2026-08-05 semantic capture is the only asserted ABI/inverse-pair/live selection result; this session did not execute, copy, or call target routines. |
| Decision | Retain the existing catalog grammar unchanged. No routine storage RVA, routine address, key, or transform becomes catalog configuration. |

## Decision rule

The direct-cold AOB enumerates all current code consumers. Its decoder requires
the RIP-relative routine load, Microsoft x64 argument movement, keyed call,
result retention, and consumer rejoin before it emits a storage candidate.
Equivalent candidates may canonicalize only after the existing live validator
proves identical routine-pair ABI and inverse semantics. Zero or multiple
distinct viable routine identities remains non-acceptance.

The current replay proves that all direct consumers decode consistently without
using scanner order. It does not replace the live validator's routine-prefix,
bounded-extent, keyed-pair, or inverse-semantics checks.
