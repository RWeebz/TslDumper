# TslGame 2607.1.2.7 GWorld pattern-generation evidence

**Status:** Revalidated for candidate enumeration and replay. This record
evaluates the existing closed `g_world_direct_store_v1` enumerator. A direct
store identifies a storage candidate only; retained `UWorld` identity remains
the acceptance authority.

## Build and scope

| Field | Value |
| --- | --- |
| User build label | `2607.1.2.7` |
| PE timestamp | `0x6A705790` |
| `SizeOfImage` | `0x19C66000` |
| Imported Ghidra program | `/current-6A705790/TslGame_dump.exe` |
| CE mode | Read-only; no write, allocation, injection, debugger, pause, Lua, or live-function execution |

The evaluated catalog entry is:

| Catalog ID | Target | Decoder | Bounded match ceiling |
| --- | --- | --- | ---: |
| `tslgame-gworld-direct-store-v1` | `g_world` | `g_world_direct_store_v1` | 64 |

## Evidence

| Observation | Result |
| --- | --- |
| CE process/module identity and PE header | PID `34736`, 64-bit `TslGame.exe`; module base `0x7FF7D2810000`, module size `0x19C66000`, and PE timestamp `0x6A705790`. |
| Candidate execution protection | The four candidate regions covering all 16 sites are `PAGE_EXECUTE_READ`; the bounded scan also requested `+X`. |
| Bounded executable AOB match set | 16 matches, below the catalog ceiling of 64: RVAs `0x001B1ACE`, `0x001B1B1E`, `0x001B1B6E`, `0x001B7B7E`, `0x001B7BCE`, `0x0026605E` through `0x0026632E` in 0x50-byte steps, and `0x0026CD4E`. |
| Direct-store instruction evidence | Each 45-byte candidate has a RIP-relative `mov [target], rax`, return, encrypted-zero stack materialization, reload, and a second RIP-relative `mov [target], rax`. In every site CE disassembly showed the two stores resolve to the same module storage target. The immediate encrypted-zero words and RIP displacements are fixture bytes, not fixed pattern operands. |
| CE-selected Ghidra decompilation | Ghidra defined and decompiled functions at the CE-selected sites `0x001B7B7E`, `0x0026605E`, `0x0026623E`, and `0x0026628E`; each is a keyed indirect routine call with key/value `(key, 0)` whose result populates the corresponding global. Ghidra reported no function at the other 12 selected direct-store sites. No Ghidra search, artificial function creation, or substitute locator was used. |
| Decoded storage-target accounting | The closed decoder retains 16 raw sites and 16 distinct storage candidates. This is candidate accounting only; no scanner order or target value selects a storage. |
| Current fixture/replay | `current_20260805_gworld_direct_stores.hex` preserves all 16 CE-read 45-byte windows at their module RVAs. `repository_gworld_catalog_replays_every_current_ce_derived_direct_store` requires raw/decoded accounting `(16, 16)` and 16 decoded direct-store targets. |
| Semantic closure | The accepted 2026-08-05 current-invocation capture is the only asserted retained-World semantic result: it validated one storage-to-retained-`/Script/Engine.World` identity after pointer decoding. This read-only session does not invoke decryptors or rescan live object registries. |
| Decision | Retain the existing catalog grammar unchanged. No storage RVA, encrypted value, key, or live object address is production configuration. |

## Decision rule

Every direct-store match is decoded through the closed `g_world_direct_store_v1`
grammar and canonicalized by storage candidate before any runtime read. The
runtime validator must combine those candidates with the retained exact
`/Script/Engine.World` instance set, apply its already accepted pointer-decoding
recipes, and leave exactly one storage-to-World identity. A raw unique match,
catalog order, or a previously observed RVA cannot choose a candidate.

The replay is deliberately an enumeration contract, not semantic closure. It
prevents accidental narrowing, loss of the fallback store, or target
canonicalization by scanner position while leaving live retained-object
validation as the only source of an accepted GWorld Storage RVA.
