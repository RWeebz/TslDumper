# TslGame FunctionFlags locator refresh — 2026-07-27

**Status:** Accepted current-build locator and offline semantic replay. A fresh
end-to-end live SDK capture is still required before release acceptance.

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

## Semantic closure

The detached current-build replay uses three retained `Function` objects:

| Cohort member | Flags at `+0xE8` | Required distinction |
| --- | ---: | --- |
| `Invoke` | `0x00000400` | native |
| `DirectInvoke` | `0x40002000` | non-native, static, const |
| `BoundInvoke` | `0x00100000` | non-native, delegate |

The unrelated `+0x124` words are deliberately plausible small values `1`, `2`,
and `3`. Code-site classification nominates only `+0xE8`, and the varied
retained cohort closes that candidate while rejecting `+0x124`. The full
reflection replay then selects one complete 16-role legacy UObject-backed
layout. The focused reflection suite passed 27 tests with two operator-only
diagnostics ignored.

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
- Data signatures and direct RVA selection remain forbidden.
- The live tools proved one matching current-invocation code site and exact
  byte agreement. They did not replace the production exactly-one retained
  semantic selector, and this refresh did not claim a complete live SDK
  capture. Release acceptance remains contingent on that later capture.
