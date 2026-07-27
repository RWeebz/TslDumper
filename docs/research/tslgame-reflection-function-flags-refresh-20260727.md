# TslGame FunctionFlags locator refresh — 2026-07-27

**Status:** Accepted current-build locators and offline semantic replay for the
role-nomination correction. A fresh end-to-end live SDK capture is still
required before release acceptance.

## Target and build identity

- Catalog family: `ReflectionLayout`
- Semantic role: `UFunction::FunctionFlags`
- PE timestamp: `0x6A59CC87`
- `SizeOfImage`: `0x19CE9000`
- Exact dump SHA-256:
  `17F13F0B9E100CEC5A02150604FFCC97477C7CBFCDCE606F62BCBD86045D9F20`
- Static tool/program: Ghidra MCP, project `TslGame`, program
  `/current-6A59CC87/TslGame_dump.exe`, sourced from
  `output/TslGame_dump.exe`
- Live tool/program: Cheat Engine MCP attached read-only to `TslGame.exe`

The Ghidra program and the live module both reported the same image size. The
accepted instruction bytes agreed exactly between the static dump and live
memory. Tool load addresses were used only to calculate the build-scoped RVA
below and are not production configuration.

This correction applies the runtime semantic-authority policy in
[ADR 0009](../adr/0009-runtime-semantic-offset-authority.md), the pattern-site
provenance boundary in
[ADR 0010](../adr/0010-pattern-assisted-bootstrap-discovery.md), and the
exactly-one complete-layout requirement in
[ADR 0012](../adr/0012-schema-6-complete-layout-evidence.md).

## Accepted consumer and AOB

The role-relevant consumer is a native-dispatch branch. In semantic form it:

1. rejects a separate object-state condition;
2. tests `dword ptr [UFunction + 0xE8]` with `0x400`
   (`FUNC_Native`); and
3. on the native branch, loads the invocation vtable entry at `+0x208` and
   dispatches it with the retained function object as an argument.

The reviewed catalog locator is:

```text
F7 40 08 00 00 00 20
0F 85 ?? ?? ?? ??
41 F7 87 E8 00 00 00 00 04 00 00
74 43 49 8B 06 4C 8B 90 08 02 00 00
```

Only the `JNZ rel32` target is wildcarded because it relocates with surrounding
control-flow layout. The opcodes, ModR/M bytes, object-state operand, member
displacement `0xE8`, Native mask `0x400`, conditional branch shape, vtable load,
and dispatch-slot displacement are fixed because together they define the
semantic consumer. The catalog persists none of the observed addresses.

Ghidra and Cheat Engine each found exactly one match. Both normalized to RVA
`0x2D0AA9`. The decoded role candidate is `+0xE8`; the raw-site count,
normalized-alias count, distinct viable identity count, and accepted count are
all one.

## Semantic closure and rejected linker evidence

The detached current-build replay uses three retained `Function` objects:

| Cohort member | Flags at `+0xE8` | Required distinction |
| --- | ---: | --- |
| `Invoke` | `0x00000400` | native |
| `DirectInvoke` | `0x40002000` | non-native, static, const |
| `BoundInvoke` | `0x00100000` | non-native, delegate |

The earlier unrelated `+0x124` words remain deliberately plausible small values
`1`, `2`, and `3`. The current regression additionally retains the complete
UStruct linker window. That window contains two `test dword ptr [rdx+0x170]`
instructions whose immediates are `0x10000080` and `0x400`. Both overlap bits
used by `EFunctionFlags`, but the surrounding code links UStruct fields; it does
not load a UFunction invocation vtable, pass the same tested UFunction into a
native dispatch, or otherwise consume the member as FunctionFlags.

Read-only live inspection of the failed capture's retained Function cohort
confirmed why live mask heuristics cannot repair this nomination defect. Across
14,975 retained Functions, `+0xE8` had 253 distinct flag values spanning native,
non-native, static, const, and delegate roles. `+0x170` had 5,936 distinct
values, was zero for 8,737 Functions, and also held pointer-shaped data; at
least two observed qwords equaled their containing Function address. Incidental
flag bits in those heterogeneous values let both members close under the old
generic mask-and-cohort heuristic. The optional executable-Native closure
strengthened neither candidate in that invocation.

The corrected decoder records a typed FunctionFlags consumer fact only when a
bounded code site contains the complete native-dispatch data flow: a separate
object-state rejection, a 32-bit `FUNC_Native` member test and controlling
branch, an invocation-vtable dispatch load, and the same tested UFunction passed
into the dispatch call. The member displacement and register identities are
decoded from the current instructions. Generic `test`, `and`, `or`, or `bt`
mask overlap does not create that fact.

The principal offline replay makes `+0x170` adversarially pass the former live
cohort predicate, including a self-pointer-shaped value, while retaining both
current code-site shapes. Selection still closes one complete 16-role legacy
UObject-backed layout at the role-relevant member. A linker-only replay reports
`UFunction.FunctionFlags` missing; two distinct complete native-dispatch sites
remain ambiguous; equivalent sites normalize by decoded member identity. Code,
module-base, retained-Function, catalog, scanner, and object-order relocation or
permutation do not change the result.

The containing live/static function also reads `+0x124` as a 16-bit boundary
used by parameter-buffer initialization and copying. This supplies positive
rejection evidence that the old small-word candidate was not FunctionFlags.

## Rejected locators and limitations

- `tslgame-reflection-member-zeroer-v3` was removed. Its four stores merely
  zeroed `+0x120..+0x12C` in an unrelated large structure. It was never a
  UFunction consumer and may not nominate a semantic role.
- A generic `TEST [register + 0xE8], 0x400` signature was rejected as
  over-broad: the analyzed image contains multiple such instructions. The
  surrounding native-dispatch grammar is required for uniqueness and meaning.
- The retained `tslgame-reflection-ustruct-linker-v3` locator remains valid and
  unique for the aggregate/link/property roles it proves. Its `+0x170` masks are
  explicitly rejected as FunctionFlags evidence; removing the linker locator or
  preferring the native-dispatch catalog entry would conceal the decoder defect.
- Data signatures and direct RVA selection remain forbidden.
- The live tools proved one matching current-invocation code site and exact
  byte agreement. They did not replace the production exactly-one retained
  semantic selector, and this refresh did not claim a complete live SDK
  capture. Release acceptance remains contingent on that later capture.
