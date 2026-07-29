# TslGame build refresh evidence — `0x6A6366E0` — 2026-07-29

## Scope and current state

This record covers the refresh of both Current-Invocation Semantic Authority and
Reviewed Build-Pinned SDK Authority for TslGame build `2607.1.2.3`.

Current state: **semantic dump captured, but its generated GNames count-width
recipe is superseded; corrected semantic and pinned live acceptance remain
blocked pending live/static adapter reconnection and the Windows UAC handoff**.
XeDecrypt, GNames, GObjects, UObject layout, `UProperty::SetupOffset`, and
`UFunction::FunctionFlags` crossed independent static/live instruction gates.
Semantic pass 20 completed the SDK capture, generated offsets and provenance,
and accounted for all 226,912 GObjects slots. The reviewed pinned definition
and its frozen replays now carry the same verified build facts. The remaining
release gate is a default pinned live capture. Repeated Windows-sudo and
`RunAs` attempts stayed at the UAC boundary: no `dumper.exe` process started,
no output directory was created, and each exact stalled launcher was stopped.

Cheat Engine MCP remained strictly read-only. No write, allocation, injection,
Auto Assembler, debugger, pause, Lua, or protection-changing operation was used.
Ghidra analysis used the matching reconstructed image at:

```text
/current-6A6366E0/TslGame_dump.exe
```

The reconstructed local PE used for replay is:

```text
target/version-refresh-6A6366E0/TslGame_dump.exe
```

## Build identity

| Field | Accepted observation |
| --- | --- |
| Game version | `2607.1.2.3` |
| PE timestamp | `0x6A6366E0` |
| `SizeOfImage` | `0x19E44000` |
| `.text` RVA | `0x1000` |
| `.text` virtual size | `0x0F1E5000` |
| `.text` SHA-256 | `D65D4788CFBD12DA3D39FDF02626EA9E1A353714B6D4266A32956A7AF0E66EE2` |
| Live executable | `D:\SteamLibrary\steamapps\common\PUBG\TslGame\Binaries\Win64\TslGame.exe` |
| Observed PID/base | `45516` / `0x00007FF61BF60000` (ephemeral; never configuration) |

The default pinned route rejected this image before registry access because all
four reviewed identity coordinates changed from `0x6A59CC87`. The original
semantic route failed earlier with:

```text
validated XeDecrypt catalog alternatives decoded no in-image routine-storage targets
```

The required pre-edit surface snapshot is outside the repository at:

```text
%LOCALAPPDATA%\Temp\dumper-version-surfaces-before-20260729.json
```

## Accepted Pattern Catalog families

All accepted current locators below matched the same address in Ghidra static
analysis and Cheat Engine live module scanning. Absolute live addresses are
shown only where they aid reproducibility; production stores no address or
match order.

| Family / catalog ID | Static | Live | Decoded result |
| --- | ---: | ---: | --- |
| `tslgame-xedecrypt-uobject-index-consumer-v3` | 1 | 1 | routine-storage RVA `0x10530E28` |
| `tslgame-gnames-unreal-names-accessor-v2` | 2 aliases | 2 aliases | one canonical three-step root recipe |
| `tslgame-gobjects-index-guard-and-storage-v2` | 1 | 1 | array storage RVA `0x11E7ED68`, count at `+8` |
| `tslgame-uobject-internal-index-consumer-v2` | 1 | 1 | InternalIndex `+0x08` and 32-bit transform |
| `tslgame-uobject-coherent-role-consumer-v2` | 1 | 1 | coherent UObject roles |
| `tslgame-uobject-fname-pair-consumer-v2` | 1 | 1 | FName index/number at `+0x28/+0x2C` |
| `tslgame-uobject-outer-consumer-v2` | 1 | 1 | Outer `+0x10` and 64-bit transform |
| `tslgame-reflection-ustruct-linker-v4` | 1 | 1 | linker RVA `0x654840`; SetupOffset RVA `0x9E2CF0` |
| `tslgame-reflection-ufunction-native-dispatch-v4` | 1 | 1 | site RVA `0x33865C`; FunctionFlags `+0x100` |

Historical V3 reflection alternatives remain in the semantic catalog so frozen
old-build replay fixtures continue to prove cross-build grammar compatibility.
They have zero matches in this build and cannot nominate current facts.

### XeDecrypt

The new hot consumer branches to a far cold block. The V2 typed decoder follows
that branch and requires the contiguous routine load, keyed call, returned
pointer flow, and rejoin edge. It rejects the guard and other RIP operands.

Live initialization closed on:

```text
routine storage RVA = 0x10530E28
routine address     = 0x00007FF49722239D
ABI                 = keyed
```

The routine and key addresses are invocation-specific. Only the storage RVA and
typed instruction recipe are build facts.

### GNames

The two wrapper aliases converge on one helper-owned root recipe:

| Step | Key | Dereference after |
| ---: | ---: | --- |
| 1 | `0x483ECE78` | yes |
| 2 | `0x483ECE93` | yes |
| 3 | `0x483ECEAA` | no |

The bounded live walk reports 1,146,001 names in 71 chunks.

#### Count-width follow-up

The semantic artifact emitted `count_width = 8` because
`select_gnames_recipe` collapsed behaviorally identical 4-byte and 8-byte
probes by choosing the wider read. That rule did not prove a 64-bit field: a
32-bit count followed by zero padding produces the same observation.

The detached contract now defines GNames count width as the narrowest sufficient
read. The reviewed recipe uses 4-byte element/chunk counts at root offsets
`+0x00` and `+0x10`; the root-walk checkpoint at `inner_storage_rva =
0x12146EC0` remains a separate fact. Frozen replay writes nonzero adjacent
dwords and proves the 4-byte recipe completes while an accidental 8-byte read
fails by exceeding `u32`.

The local red/green regression is:

```text
cargo test gnames_recipe_uses_the_narrow_count_width_when_a_wider_read_only_adds_padding
cargo test current_pinned_gnames_reads_dword_counts_without_consuming_padding
```

At the follow-up attempt, the Cheat Engine bridge was unreachable and the
Ghidra bridge had no connected program. Re-run the Ghidra operand-width trace,
Cheat Engine low/high-dword reads, semantic capture, and default pinned capture
before restoring whole-build acceptance.

### GObjects

The current hot InternalIndex consumer proves the array/count pair:

```text
array storage RVA = 0x11E7ED68
count delta       = +0x08
item stride       = 0x18
object offset     = 0
object pointer    = raw
```

The live array resolved to `0x0000025294AD0000`. Passes 13 and 14 both walked
all 226,912 slots with complete accounting.

## UObject layout

The coherent current tuple is:

| Role | Offset / program |
| --- | --- |
| UObject size | `0x30` |
| InternalIndex | `+0x08` |
| Outer | `+0x10` |
| Class | `+0x20` |
| FName index | `+0x28` |
| FName number | `+0x2C` |

The recovered programs are instruction-derived:

- InternalIndex: XOR `0x9E2E6EF0`, ROR 10, SHL 6 / mask `0xFFFF0000`,
  terminal XOR
  `0x64865594`.
- FName index: XOR `0x9E2E6EF0`, ROR 8, SHL 8 / mask `0xFFFF0000`,
  terminal XOR `0x64865594`.
- FName number: XOR `0xDA165C72`, ROR 12, SHL 4 / mask `0xFFFF0000`,
  terminal XOR `0xDEF012EA`.
- Class: XOR `0x40E4BAC587B710D9`, ROR 20, SHL 12, left mask
  `0xFFFFFFFF00000000`, terminal XOR `0xE6BB2E5127773FAC`.
- Outer: XOR `0xF552128CACBB5E02`, ROR 62, SHL 34, SHR 30 / mask
  `0x0000000300000000`, terminal XOR `0xC3240D98615AE6DE`.

A live Outer sample decoded to the exact pointer stored in its indexed GObjects
slot. `None` remains the existing XeDecrypt fallback; it was not reinterpreted
as raw storage.

## Reflection ABI recovery

### SetupOffset

Ghidra function `FUN_7ff61c942cf0` and live bytes agree on a new direct-object
cipher layout. The generalized bounded VM decodes:

```text
selector address     = property + 0x80
selector modulus     = 50
cipher bytes, LE     = +0x5A, +0x59, +0x48, +0x58
PropertiesSize read  = owner + 0xC0
code-derived operand A = +0x38
code-derived operand B = +0x68
live semantic ArrayDim = +0x68
live semantic ElementSize = +0x38
```

The compiler mirrors the four scattered object bytes into `[rbp+0x48..0x4B]`
before the inverse switch. The VM now models bounded signed RBP locals and
instruction-derived constant initializers, including the encoder-to-decoder
`R8D = 0x4BB0` state used by selector three. Every one of the 50 selector paths
has executed successfully in offline replay. Because `ArrayDim * ElementSize`
is commutative in the helper tail, code proves the pair of operands but does not
name their source-level roles. Read-only Cheat Engine samples close exactly the
swapped semantic orientation: representative properties report `ArrayDim = 1`
at `+0x68` and valid strides at `+0x38`.

The prior selector required `PropertiesSize` to overlap a cipher byte. Pass 14
proved that assumption stale: this build reads owner `+0xC0` while its cipher
bytes occupy different UProperty members. Selection now consumes the explicit
`mov source32,[owner+member] ... add accumulator,source32` data flow instead.
The historical build replay still selects its prior complete layout.

### FunctionFlags

The current native-dispatch sequence is unique at RVA `0x33865C`:

```text
test dword [object-state + 0x08], 0x20000000
jne  reject
test dword [UFunction + 0x100], 0x400
je   non-native
mov  vtable, [receiver]
mov  dispatch, [vtable + 0x208]
...
call dispatch
```

Both tools found one exact match. The complete def-use grammar, not the
displacement or mask alone, nominates `UFunction::FunctionFlags = +0x100`.
The exact bytes are frozen in
`tests/fixtures/reflection_layout/current_build_20260729_function_flags.hex`.

## Capture progression

| Pass | Last proven boundary | Outcome |
| --- | --- | --- |
| 13 | complete 226,912-slot GObjects walk | failed before reflection: no SetupOffset program |
| 14 | complete walk plus decoded SetupOffset program | failed at `UStruct.PropertiesSize` because of the obsolete overlap rule |
| 15–19 | instruction-derived `PropertiesSize`, cross-half VM state, and operand-role closure | each exposed the next bounded reflection invariant; no publication |
| 20 | complete semantic SDK plus eager runtime discovery | passed; SDK, dumps, index, `offsets.rs`, provenance, and report published under `target/version-refresh-semantic-6A6366E0-pass20` |

No failed pass published or replaced an SDK artifact set.

## Verification to date

| Gate | Result |
| --- | --- |
| Ghidra/CE XeDecrypt exact rescan | 1 / 1 |
| Ghidra/CE current linker exact rescan | 1 / 1 |
| Ghidra/CE current native-dispatch exact rescan | 1 / 1 |
| Current SetupOffset all-selector replay | 50 / 50 passed |
| Historical complete reflection replay | passed |
| Focused UObject current regressions | 4 passed |
| Full Rust suite | 508 passed / 0 failed / 4 intentional ignored |
| Elevated semantic SDK + offsets | passed in semantic pass 20 |
| Semantic registry accounting | 1,146,001 names reported / 1,145,557 accepted / 444 empty; 226,912 objects accepted |
| Reviewed pinned frozen route | 18 pinned tests passed |
| Reviewed pinned live route | blocked before launch at Windows UAC handoff; no partial artifacts |
| `graphify update .` | passed; 4,827 nodes / 12,769 edges / 320 communities |

Formatting and the full Rust suite pass in the cleaned state. The semantic
acceptance artifacts are complete and usable under
`target/version-refresh-semantic-6A6366E0-pass20`. Build-pinned release
certification remains intentionally incomplete until an interactive
administrator session accepts UAC and the default pinned route produces its
managed SDK artifact set for parity comparison with semantic pass 20.

## Version-sensitive surface diff

The deterministic post-edit snapshot is outside the repository at:

```text
%LOCALAPPDATA%\Temp\dumper-version-surfaces-after-20260729.json
```

Comparison with the pre-edit snapshot accounts for every changed
version-sensitive surface:

- `pattern-catalog.yaml` changed from 9 to 12 entries. Current XeDecrypt,
  GNames, GObjects, UObject, linker, and FunctionFlags locators were promoted;
  historical V3 reflection alternatives remain for frozen compatibility.
- `canonical-name-catalog.toml` advanced to
  `tslgame-canonical-names-2026-07-29-v1` and added the exact
  `0x6A6366E0` / `0x19E44000` scope. The alias count remains two.
- `src/pinned_sdk.rs`, `src/pattern_catalog.rs`,
  `src/bootstrap_discovery.rs`, `src/reflection_layout.rs`, and
  `src/canonical_names.rs` changed to carry the reviewed identity, typed
  decoders, recovered layouts, and exact build scope.
- Eight current-build frozen fixtures were added: five pinned bootstrap
  fixtures and three reflection fixtures.
- `offset-selections.yaml` is semantically identical to the pre-edit manifest; the
  selected publication contract was not silently changed.
