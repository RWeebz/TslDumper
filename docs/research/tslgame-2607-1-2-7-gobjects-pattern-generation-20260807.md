# TslGame 2607.1.2.7 GObjects pattern-generation evidence

**Status:** Revalidated. The existing catalog locator is retained and now has a
direct current-fixture catalog replay. This is still candidate enumeration;
live semantic validation, not this note, accepts a GObjects recipe.

## Scope and identity

This record evaluates the existing closed `g_objects_storage_v1` generation
route. It is not an RVA, key, layout, or fallback proposal. Any accepted
catalog entry may enumerate only instruction-derived storage candidates; the
live GObjects validator remains the authority.

| Field | Value |
| --- | --- |
| User build label | `2607.1.2.7` |
| PE timestamp | `0x6A705790` |
| `SizeOfImage` | `0x19C66000` |
| Dump | `output/2607.1.2.7/TslGame_dump.exe` |
| Dump SHA-256 | `A0B60959D04DCDA6A3112C07AF2B02ACE319B421603A4A75A600A3722A9C5A97` |
| `.text` SHA-256 | `DB85F5F704A3581D01FFA750E8D06A350B6FDC9EBFF4F6B603FB9889F5421C91` |
| Ghidra program | `/current-6A705790/TslGame_dump.exe` |
| CE mode | Read-only; no write, allocation, injection, debugger, pause, Lua, or live-function execution |

## Proposed bounded locator

| Catalog ID | Target | Decoder | Match cap | AOB |
| --- | --- | --- | ---: | --- |
| `tslgame-gobjects-index-guard-and-storage-v3` | `g_objects` | `g_objects_storage_v1` | 1 | `4D 8B B6 B8 01 00 00 4D 85 F6 74 ?? 41 8B 46 20 8B F0 81 F6 ?? ?? ?? ?? C1 E0 ?? D1 CE 25 ?? ?? ?? ?? 33 F0 81 F6 ?? ?? ?? ?? 3B 35 ?? ?? ?? ?? 7D ?? 48 39 1D ?? ?? ?? ?? 48 8B 0D ?? ?? ?? ?? 75 ??` |

Fixed bytes preserve the object-item load, guard, decoder dataflow, count
comparison, guard load, and array-storage load. XOR/shift immediates,
RIP-relative displacements, and short conditional-branch displacements are
wildcards because they are operands or relocatable control-flow data rather
than stable instruction identity.

## Initial evidence row

| Observation | Result |
| --- | --- |
| CE process/module identity | PID `34736`, `TslGame.exe`, base `0x7FF7D2810000`, size `0x19C66000`, 64-bit; PE header reports timestamp `0x6A705790` |
| Bounded executable AOB match count and sites | One match (catalog cap 1): `0x7FF7D2AB65D3`, RVA `0x002A65D3` |
| Candidate storage/count instruction relationship | One consumer reads `[r14+0x20]`, bounds the decoded index with RIP-relative count RVA `0x11D622F0`, then loads array storage RVA `0x11D622E0` before the guarded Xe call |
| CE bytes agree with imported dump | The first 128 CE bytes exactly match the checked-in `current_20260805_gobjects.hex` replay fixture. The original dump file is not currently present on disk, so this pass did not repeat a direct file comparison. |
| Ghidra decompilation of each CE-selected containing function | One function: CE RVA `0x002A6538`, Ghidra `FUN_7ff77c776538` at imported-base RVA `0x002A6538`; it recovers the same guarded index, count, Xe array materialization, and `index * 0x18` item addressing |
| Distinct decoded storage recipes | One instruction-derived RIP-target family: guard `0x10565A00`, array `0x11D622E0`, count `0x11D622F0`; the closed semantic probe owns the final array/count/key recipe selection |
| Bounded live array/count/item probe | Storage, companion count, and guard are readable. The 24-byte read at array storage ends with count `0x376E4` (`227,044`); the array word remains encrypted and was not executed or decrypted through Cheat Engine. |
| Complete retained GObjects-walk closure | Existing accepted build capture recorded a complete 226,912-slot walk; the new catalog fixture replays the decoder, companion closure, equivalent-key canonicalization, and two-tuple ambiguity rejection. No second live registry walk was started for this AOB revalidation. |
| Decision | Retain `tslgame-gobjects-index-guard-and-storage-v3`; add a direct current-fixture catalog replay. No resolved address, key, count, or layout was added to YAML. |

## Read-only live disassembly

At the sole CE match, the fixed structure is present exactly as the catalog
requires:

```text
RVA +0x0C  mov eax,[r14+0x20]
RVA +0x2A  cmp esi,[module+0x11D622F0]
RVA +0x32  cmp [module+0x10565A00],rbx
RVA +0x39  mov rcx,[module+0x11D622E0]
RVA +0x49  mov ecx,0x483EC706
RVA +0x4E  call rax
RVA +0x95  lea rax,[rdx+rcx*8]  # after index * 3, this is index * 0x18
```

The preceding three RIP operands are deliberately preserved as decoded
candidates, not configured extraction offsets. The count and encrypted array
appear in the same control-flow path; the guard operand is a separate target
and is rejected as an array/count companion by the bounded semantic probe.

Ghidra was used only for the CE-selected function. Its decompilation keeps the
same ordering: it derives `uVar9` from the object item, rejects values against
the count global, invokes the guarded Xe routine on the array global, and adds
`uVar9 * 0x18` to the decoded item base.

## Replay binding

`pattern_catalog::tests::repository_gobjects_catalog_replays_the_current_ce_derived_consumer`
now feeds the checked-in current fixture through the actual YAML catalog and
requires one raw site at RVA `0x002A65D3`, one decoded candidate, and exactly
the three instruction-derived targets above. Focused validation also passed:

- catalog instruction-derived target test;
- pinned current-fixture array/count companion test;
- GObjects equivalent-key canonicalization replay; and
- GObjects two-complete-tuple ambiguity replay.

## Decision rule

The route is retained only if every bounded raw match is instruction-decoded,
the storage and count targets come from the same consumer, duplicate decoded
recipes canonicalize, and exactly one recipe closes through the existing
GObjects/UObject semantic validator. Zero or multiple viable recipes are
recorded as unsupported or ambiguous; catalog order and historic values do not
break a tie.
