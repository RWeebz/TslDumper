# TslGame 2607.1.2.7 reflection pattern-generation evidence

**Status:** Revalidated. The current v5 reflection patterns retain their
complete bounded match accounting and now have a direct YAML-fixture replay.
This does not promote RVAs, member offsets, transforms, keys, or a reflection
ABI into `pattern-catalog.yaml`.

## Scope and build binding

This pass revalidates the two current `reflection_layout_v3` alternatives that
turn a retained GObjects/GNames snapshot into reflection-layout candidates. The
closed decoder and retained-state semantic selector remain the acceptance
authority.

| Field | Value |
| --- | --- |
| User build label | `2607.1.2.7` |
| PE timestamp | `0x6A705790` |
| `SizeOfImage` | `0x19C66000` |
| Imported Ghidra program | `/current-6A705790/TslGame_dump.exe` |
| CE mode | Read-only; no write, allocation, injection, debugger, pause, Lua, or live-function execution |

## Candidate families

| Catalog ID | Decoder | Cap | Purpose |
| --- | --- | ---: | --- |
| `tslgame-reflection-ustruct-linker-v5` | `reflection_layout_v3` | 1 | Enumerates the bounded `UStruct::Link` region and its direct `SetupOffset` helper path. |
| `tslgame-reflection-ufunction-native-dispatch-v5` | `reflection_layout_v3` | 1 | Enumerates the bounded native-dispatch consumer used only to nominate reflection member facts. |

Historical v3/v4 alternatives remain review-visible but are expected to be
zero-match for this build; they are not deleted or used as fallback.

## Initial evidence row

| Observation | Result |
| --- | --- |
| CE process/module identity and PE header | PID `34736`, 64-bit `TslGame.exe`, base `0x7FF7D2810000`, size `0x19C66000`; PE timestamp read as `0x6A705790` |
| Complete bounded match count for every v3/v4/v5 reflection alternative | Linker: v3 `0`, v4 `0`, v5 `1` at RVA `0x0064F2C0`. Native dispatch: v3 `0`, v4 `0`, v5 `1` at RVA `0x002CC186`. |
| v5 linker bytes/disassembly and direct helper relationship | CE confirms the v5 prologue, the child head at `+0xB0`, field successor at `+0x30`, aggregate `+0xC0/+0x98` stores, and the in-function direct call to the bounded helper. |
| v5 dispatch bytes/disassembly and member-use relationship | CE confirms the two flag guards and a tested `+0xE8` member before the native virtual dispatch. The member use is an enumerated fact; retained-function semantics assign the `UFunction::FunctionFlags` role. |
| Ghidra decompilation of every CE-selected containing function | The v5 linker decompiled at Ghidra RVA `0x0064F2C0` and preserves child-chain, class/outer, and helper call flow. The imported program has no recovered function at the v5 dispatch site or its CE-confirmed prologue, so Ghidra decompilation returned `No function found`; no Ghidra search, disassembly, or synthetic function was used. |
| Fixture comparison | The CE linker and dispatch byte prefixes match their checked-in `current_build_20260805_*` fixtures. The original PE dump is not currently on disk, so this pass did not repeat a direct live-to-file comparison. |
| Catalog decoder/replay outcome | New repository-catalog replay proves v3/v4 remain `(0 raw, 0 decoded)` and both v5 IDs are `(1 raw, 1 decoded)`. Existing refreshed replay also closes one `SetupOffset` program and the native-dispatch fact. |
| Decision | Retain both v5 entries and the historical zero-match alternatives. Add the direct YAML replay; add no resolved value to the catalog. |

## Current code-site evidence

The v5 linker begins at the CE-selected RVA `0x0064F2C0`. Its early live
instructions read the child head at `+0xB0`, traverse the successor at `+0x30`,
initialize aggregate members at `+0xC0` and `+0x98`, and derive class/outer
values before calling its bounded helper. The permitted Ghidra decompilation of
that same function independently expresses the same child traversal and
owner/property checks.

The v5 native-dispatch AOB begins at RVA `0x002CC186`, in the CE-confirmed
enclosing code region beginning at RVA `0x002CBCEC`. Its initial instructions
test object state, test the `+0xE8` bitfield, and invoke the native dispatch
slot. This is deliberately insufficient to select FunctionFlags by itself:
the current reflection selector must still require one coherent retained
function cohort.

Ghidra's current imported analysis lacks a function record for both dispatch
addresses. That is a tool-analysis limitation, not a reason to substitute an
RVA or broad Ghidra search. The catalog and replay remain based on the exact CE
byte evidence and the closed decoder/semantic contract.

## Replay binding

`pattern_catalog::tests::repository_reflection_catalog_replays_current_v5_and_retains_historical_zero_matches`
now runs all six reflection alternatives from the checked-in YAML against the
current linker, helper, and dispatch fixtures. It requires exactly the live
CE accounting above. The following focused checks also passed:

- `reflection_layout::tests::refreshed_reflection_sites_recover_setup_offset_and_function_flags`;
- `reflection_layout::tests::current_build_replay_selects_one_complete_reflection_layout`; and
- the new repository-catalog accounting test.

The first uses the refreshed v2607.1.2.7 fixtures to decode one SetupOffset
program and exactly the `+0xE8` native-dispatch fact. The complete-layout replay
continues to prove that declared layout roles require retained snapshot
semantics, not AOB cardinality.

## Decision rule

Every matching site is decoded by the closed `reflection_layout_v3` grammar;
the Ghidra output is only an independent static check. A final layout is
acceptable only when the retained GNames/GObjects snapshots leave exactly one
complete semantic reflection result. Zero and multiple survivors remain typed
non-acceptance outcomes, and neither catalog order nor historical data breaks a
tie.
