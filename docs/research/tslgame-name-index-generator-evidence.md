# TslGame current-build name-index generator evidence

**Status:** Research only; current-build evidence for the PRD and ticket split, not production authority
**Observed build:** PE timestamp `0x6A59CC87`, `SizeOfImage = 0x19CE9000`
**Scope:** `OBJECT_ID`, the UObject FName comparison index and number programs, and the boundary with the external `decrypt_c_index`/`OBJECT_ID_2` concepts

## Result

The current attached build proves the following closed role map:

| Consumer concept | Current-build UObject field | Meaning | Decoder |
|---|---:|---|---|
| `OBJECT_ID` | `+0x24` | FName comparison index used to select one retained GNames entry | independent 32-bit `name_index` program |
| FName number | `+0x28` | FName instance number paired with that comparison index | independent 32-bit `name_number` program |
| InternalIndex | `+0x20` | GObjects slot used to close a UObject back to its `FUObjectItem` | independent 32-bit internal-index program |
| `OBJECT_ID_2` | **not established** | historical external alternate/fallback name concept | no current-build field or decoder accepted by this pass |

`OBJECT_ID_2` is not another name for the FName number at `+0x28`. The live
numbered-object cohort below distinguishes the roles: all six objects share one
comparison index and therefore one GNames entry, while their decoded `+0x28`
values vary from 6 through 1. No current-build consumer observed by this pass
uses `+0x28` as a second GNames index.

The `decrypt_c_index` expression in the external consumer is also not the
current name-index recipe. Its constants and rotations come from the current
**InternalIndex** program at `UObject + 0x20`, and the external expression moves
the mask across the combined shifted value, making even that implementation
non-equivalent to the live instructions. The two name programs have different
offsets, keys, rotations, masks, and immediate consumers.

The production implication is deliberately narrower than copying these values:
the Offset Generator may render `DecryptNameIndex` and `DecryptNameNumber` only
from a uniquely accepted current-invocation `UObjectLayout` evidence record.
Every address, offset, key, count, and sample below is research/test evidence for
this PE identity, not a production constant.

## Locked invocation identity

This pass queried both the Ghidra MCP and Cheat Engine MCP again rather than
relying only on the earlier notes.

Cheat Engine v12.0.0 was attached to PID `36544`, the main `TslGame.exe`
process. Module enumeration reported 171 modules and selected:

```text
D:\SteamLibrary\steamapps\common\PUBG\TslGame\Binaries\Win64\TslGame.exe
base: 0x7FF7D83A0000
module size: 0x19CE9000
```

Ghidra had exactly one open program, `TslGame_dump.exe`, at
`/current-6A59CC87/TslGame_dump.exe`, backed by the local PE Dump at
`output/TslGame_dump.exe`. Its image base was also `0x7FF7D83A0000`, its image
range was `0x7FF7D83A0000..0x7FF7F2088FFF`, and the analyzed program contained
76,420 functions. The local dump SHA-256 was
`17F13F0B9E100CEC5A02150604FFCC97477C7CBFCDCE606F62BCBD86045D9F20`.

Independent Ghidra and Cheat Engine reads returned identical DOS and PE-header
bytes. `e_lfanew` was `0x260`; the COFF timestamp bytes at image `+0x268` decoded
to `0x6A59CC87`, and the optional-header `SizeOfImage` bytes at image `+0x2B0`
decoded to `0x19CE9000`. They also returned identical bytes for both decoder
sites used below. This locks the static and live observations to the same image.

The broader session identity and earlier GObjects/GNames roots are recorded in
[the current-index research](tslgame-current-index-and-world-path-research.md#session-and-build-identity).

## Ghidra consumer and data-flow evidence

### Repeated UObject FName consumers

Ghidra instruction search found the same adjacent role pair in multiple
independent functions:

| Function | Index load | Number load |
|---|---|---|
| `FUN_7ff7d88b2008` | `0x7FF7D88B2116: mov ecx,[rbx+0x24]` | `0x7FF7D88B2119: mov edx,[rbx+0x28]` |
| `FUN_7ff7d8991440` | `0x7FF7D89915DB: mov ecx,[rcx+0x24]` | `0x7FF7D89915BA: mov eax,[rcx+0x28]` |
| `FUN_7ff7d8bc2610` | `0x7FF7D8BC2BD8: mov ecx,[rdi+0x24]` | `0x7FF7D8BC2BDB: mov edx,[rdi+0x28]` |
| `FUN_7ff7e5117d00` | `0x7FF7E5117DA5: mov eax,[rcx+0x24]` | `0x7FF7E5117D84: mov eax,[rcx+0x28]` |

The first decompilation forms a qword from the two independently transformed
words and passes that qword to an FName-taking lookup. The second decompilation
shows the same word order explicitly: the `+0x24` result occupies the low dword
and the `+0x28` result occupies the high dword before the call at
`0x7FF7D8991606`.

At the second site, Ghidra and live Cheat Engine reads agreed byte-for-byte on
the complete 69-byte block beginning at `0x7FF7D89915BA`. Live disassembly was:

```text
mov eax,[rcx+0x28]
xor eax,0x88DDC39B
mov edx,eax
ror edx,8
shl eax,8
mov r8d,0xFFFF0000
and eax,r8d
xor edx,eax
xor edx,0x2D8059CE

mov ecx,[rcx+0x24]
xor ecx,0xF1A6D750
mov eax,ecx
ror eax,12
shl ecx,4
and ecx,r8d
xor eax,ecx
xor eax,0x48925E3D

mov [rsp+0x68],eax
mov [rsp+0x6C],edx
mov rdx,[rsp+0x68]
call 0x7FF7D87BCE1C
```

The immediate consumer therefore preserves FName orientation; adjacency alone
is not being used to infer the two roles.

### Exact current-build programs

With 32-bit wrapping semantics, the comparison-index program is:

```text
name_index(raw):
    x = raw ^ 0xF1A6D750
    return ror32(x, 12)
         ^ ((x << 4) & 0xFFFF0000)
         ^ 0x48925E3D
```

The independent number program is:

```text
name_number(raw):
    y = raw ^ 0x88DDC39B
    return ror32(y, 8)
         ^ ((y << 8) & 0xFFFF0000)
         ^ 0x2D8059CE
```

These observations reproduce the programs in
[the reflection-name research](tslgame-reflection-name-decoder-research.md#current-build-live-uobject-closure), now with a same-invocation static/live byte comparison and a non-zero number cohort.

## Cheat Engine live semantic closure

### Comparison index closes through retained GNames

Cheat Engine re-read the six retained UObjects from the earlier bounded cohort.
Each `+0x24` word decoded through `name_index`, remained below the retained
GNames element count `1,146,000`, and selected the recorded entry from the
coherent GNames geometry:

| GObjects slot | UObject | raw `+0x24` | decoded comparison index | retained GNames entry | raw `+0x28` | decoded number |
|---:|---:|---:|---:|---|---:|---:|
| 0 | `0x18198D10000` | `0xC417C668` | 1,324 | `/Script/CoreUObject` | `0xC6840DEF` | 0 |
| 1 | `0x18180560880` | `0x4443463C` | 100 | `Object` | `0xC6840DEF` | 0 |
| 2 | `0x1818F2B8700` | `0x14481637` | 209 | `Interface` | `0xC6840DEF` | 0 |
| 100 | `0x1818F8E8180` | `0x326B3014` | 25,315 | `Visual` | `0xC6840DEF` | 0 |
| 4,688 | `0x18190A69A40` | `0x70BE72C1` | 20,407 | `World` | `0xC6840DEF` | 0 |
| 182,158 | `0x18306C430D0` | `0x66BCE4C3` | 536,478 | `TslLobby_Persistent_Main` | `0xC6840DEF` | 0 |

The live chunks table remained at `0x181804E0010` with chunk size `0x41C8`.
Chunk slots 0, 1, and 31 led to the entry-pointer slots for the names above;
Cheat Engine then read their narrow payloads at entry `+0x10` and returned the
exact strings shown. The chunk boundary was also coherent: chunk slot 68 held a
canonical non-null pointer and slot 69 was null. The validation therefore closes
through retained registry geometry, not through string printability alone.

### Non-zero number behavior

A bounded read-only scan of the accepted GObjects array found a decisive
numbered cohort at slots 62,033 through 62,038. Every object had the same raw
index word `0x7DFF7F81`, which decoded to comparison index `1,088,423`. That
index closed through GNames chunk 64 to the retained entry
`Txt_KeyGuideSide`. Only the `+0x28` word varied:

| GObjects slot | UObject | raw `+0x28` | decoded number |
|---:|---:|---:|---:|
| 62,033 | `0x181996D8DE0` | `0xC0840BEF` | 6 |
| 62,034 | `0x181996D8E80` | `0xC38408EF` | 5 |
| 62,035 | `0x181996D8F20` | `0xC28409EF` | 4 |
| 62,036 | `0x181996D8FC0` | `0xC5840EEF` | 3 |
| 62,037 | `0x181996D9060` | `0xC4840FEF` | 2 |
| 62,038 | `0x181996D9100` | `0xC7840CEF` | 1 |

Two other independently found objects also decoded to non-zero numbers:
GObjects slot 5,774 resolved comparison index 20,375 to
`GCObjectReferencer` with number 1, and slot 61,789 resolved comparison index
1,088,329 to `WebView` with number 1.

This same-base/varying-companion behavior, together with the code site's qword
orientation, proves the FName-number role for `+0x28`. Interpreting 1 through 6
as alternate GNames comparison indices would contradict the shared base-name
consumer behavior. It still does not prove any relationship to `OBJECT_ID_2`.

## Why external `decrypt_c_index` is not `DecryptNameIndex`

The external source currently defines `decrypt_c_index` at
[`external/src/game/decrypt.rs`](../../../external/src/game/decrypt.rs#L221) with
the same XOR key, rotate count, shifts, and final XOR used by this build's
InternalIndex consumer. Ghidra decompiled that consumer in
`FUN_7ff7d87380e8`; live disassembly beginning at `0x7FF7D873811E` was:

```text
mov edx,[r9+0x20]
xor edx,0x1FB091F3
mov eax,edx
mov ebx,edx
shr eax,4
and eax,0x0FFF0000
shl edx,28
or eax,edx
ror ebx,20
xor eax,0x70AC6872
xor ebx,eax
cmp ebx,[current GObjects count]
```

The exact internal-index program is therefore:

```text
x = raw ^ 0x1FB091F3
internal_index = ror32(x, 20)
               ^ (((x >> 4) & 0x0FFF0000) | (x << 28))
               ^ 0x70AC6872
```

The external function instead masks the whole combined shifted expression:

```text
(((x << 28) | (x >> 4)) & 0x0FFF0000)
```

That erases the high nibble produced by `x << 28`. For the six retained
UObjects, the instruction-preserving program returned their exact GObjects
slots `0`, `1`, `2`, `100`, `4,688`, and `182,158`; the external grouping
returned `0x60000000`, `0x60000001`, `0x60000002`, `0x60000064`,
`0x70001250`, and `0xA002C78E`. Applying the external function to the six raw
`+0x24` words also returned values from 141,546,952 upward, all beyond the live
GNames count.

Consequently:

1. The constants identify an attempted current-build **InternalIndex** recipe.
2. The current external implementation is not instruction-equivalent even for
   that role because its mask grouping is wrong.
3. It supplies no evidence for either `DecryptNameIndex` or
   `DecryptNameNumber`.

This role separation agrees with the earlier
[internal-index negative check](tslgame-current-index-and-world-path-research.md#internal-index-is-not-a-name-index-recipe).

## `OBJECT_ID_2` must remain separate

The external address table currently declares `OBJECT_ID = 0x8` and
`OBJECT_ID_2 = 0x10` at
[`external/src/game/address.rs`](../../../external/src/game/address.rs#L64).
One external name consumer reads only `OBJECT_ID` and tries two decoder
functions against that same raw word
([`external/src/game/mod.rs`](../../../external/src/game/mod.rs#L1187)); another
batch path reads the two aliases into separate storage
([`actor_store.rs`](../../../external/src/game/engine/actor_store.rs#L388)).
Those historical consumer shapes do not establish the aliases' current-build
semantics.

The Dumper's detached generator currently maps `name_index_offset` to
`OBJECT_ID` and `name_number_offset` to `OBJECT_ID_2`
([`offset_generator.rs`](../../src/offset_generator.rs#L657)). That second
mapping would conflate the now-proven FName number with the still-unproven
alternate external concept. It must not be treated as accepted current-build
behavior. `OBJECT_ID_2` should be omitted or remain explicitly unsupported
until an independent current-invocation consumer and GNames semantic closure
prove its field, decoder, and fallback/selection behavior.

The evidence schema already has separate `name_index_decoder` and
`name_number_decoder` fields
([`sdk_snapshot.rs`](../../src/sdk_snapshot.rs#L375)), but the current semantic
tuple exporter writes no number decoder
([`bootstrap_discovery.rs`](../../src/bootstrap_discovery.rs#L1432)), and the
current probe initially aliases the number offset to the index offset
([`bootstrap_discovery.rs`](../../src/bootstrap_discovery.rs#L1569)). Those are
implementation gaps for the spec/ticket update; they are not reasons to reuse
`OBJECT_ID_2` for the number.

## Production acceptance boundary

The repository classifies FName/core UObject layouts as Bootstrap Discovery,
not ordinary Runtime Semantic Discovery
([`CONTEXT.md`](../CONTEXT.md#runtime-semantic-discovery)). ADR 0010 requires the
Pattern Catalog to enumerate a code site while Rust derives typed facts from
the current instructions and selects exactly one complete candidate by live
semantics
([ADR 0010](../adr/0010-pattern-assisted-bootstrap-discovery.md)).

For the requested generator output, the accepted `UObjectLayout` evidence must
therefore carry at least:

- the comparison-index field offset and exact 32-bit decoder program;
- the FName-number field offset and exact, independently typed 32-bit decoder
  program;
- code-site/data-flow evidence that fixes low/high dword orientation;
- bounded GNames closure over zero-number and non-zero-number samples;
- adversarial rejection of raw identity, the InternalIndex program, swapped
  roles, mutated mask/rotate operations, and two surviving layouts; and
- separate candidate accounting for any future `OBJECT_ID_2` role.

The detached Offset Generator may then render `OBJECT_ID`,
`DecryptNameIndex`, and `DecryptNameNumber` from that accepted evidence with
bijective provenance. It must not embed the research offsets or immediates from
this note, derive either name decoder from external `decrypt_c_index`, emit
`OBJECT_ID_2` from `name_number_offset`, or attach to the live process itself.
