# TslGame 2607.1.2.7 GNames pattern-generation evidence

**Status:** Revalidated for wrapper enumeration and recipe canonicalization.
This record evaluates the closed `gnames_unreal_names_accessor_v2` grammar. The
two wrapper sites enumerate candidate root recipes; bounded GNames geometry and
name anchors select a candidate only at runtime.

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
| `tslgame-gnames-unreal-names-accessor-v2` | `g_names` | `gnames_unreal_names_accessor_v2` | 8 |

## Evidence

| Observation | Result |
| --- | --- |
| CE process/module identity and PE header | PID `34736`, 64-bit `TslGame.exe`; module base `0x7FF7D2810000`, module size `0x19C66000`, and PE timestamp `0x6A705790`, read earlier in this unchanged read-only session. |
| Bounded executable AOB match set | Two sites, within the catalog ceiling of eight, at RVAs `0x02ADFF20` and `0x02AE0311`. |
| Wrapper/accessor instruction evidence | Both sites make the same relative call to the accessor, load the accessor result, test the same RIP-relative guard, use the same `rdx <- rcx` / keyed-`ecx` wrapper with a RIP-relative routine load, call through `rax`, and retain the result in `rsi`. Stack slots differ, which is correctly outside the AOB's semantic identity. |
| CE-selected Ghidra decompilation | Ghidra decompiled both CE-selected containing functions at translated addresses `0x7FF77EFAFF20` and `0x7FF77EFB0311`; both are keyed wrapper/accessor consumers. No Ghidra search, artificial function creation, or substitute locator was used. |
| Decoded root-recipe accounting | The closed decoder resolves the two wrappers through the same accessor/helper family but emits two distinct complete ordered root recipes. The accepted semantic capture then leaves one live-viable identity; code-site resemblance cannot collapse them before that probe. |
| Current fixture/replay | Existing first-consumer, accessor, and helper fixtures are paired with the new CE-read second wrapper fixture. `repository_gnames_catalog_preserves_both_current_unreal_names_recipes` requires accounting `(2 raw, 2 decoded)` and two typed root recipes. |
| Semantic closure | The accepted 2026-08-05 semantic capture is the only asserted root/geometry/name-anchor selection result; this session did not run a GNames walk. |
| Decision | Retain the existing catalog grammar unchanged. No root storage RVA, key, count, chunk geometry, or observed name becomes catalog configuration. |

## Decision rule

The catalog evaluates both wrapper sites and decodes their relative accessor
calls, guarded keyed wrapper form, and bounded helper-owned three-step root
recipe. Complete recipes can canonicalize only when every ordered step agrees.
The live validator must then prove exactly one readable registry with coherent
counts/chunks and independent name anchors including `None`; wrapper order and
an intermediate storage cell cannot choose it.

The replay demonstrates that differing wrapper stack layouts remain visible as
two instruction-derived recipes. It does not make the wrapper's routine-slot
load a root location, and it does not replace the live name-registry validator
that distinguishes viable from rejected recipes.
