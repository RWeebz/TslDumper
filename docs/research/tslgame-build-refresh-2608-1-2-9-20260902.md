# TslGame build refresh 2608.1.2.9 (2026-09-02)

Resume checkpoint for the whole-version refresh from pinned `2608.1.1.67`
(`0x6A79AC3D`) to the live build `2608.1.2.9` (`0x6A91588E`). Follow
`.agents/skills/refresh-tslgame-version/SKILL.md`. Keep Build-Pinned and
Current-Invocation Semantic authorities separate. Read-only research only.

## Scope and final state

- Target build: `v2608.1.2.9`, PE timestamp `0x6A91588E`.
- Capture date: 2026-09-02 (Asia/Jakarta).
- Requested authority models: both (Reviewed Build-Pinned SDK + Current-Invocation Semantic).
- Final state: **in progress** (AOB rescan done; semantic capture pass 02 running with updated catalog).
- Read-only live-inspection statement: Cheat Engine used only for process/module
  enumeration, PE reads, bounded AOB scans, disassembly, address/protection info,
  and bounded memory probes. No write, allocation, injection, Auto Assembler,
  debugger, pause, Lua, or code-execution capability used.
- Ghidra MCP: **unavailable** (no running instances). Static promotion blocked;
  evidence collection proceeds CE-only with explicit labeling.

| Milestone | Output/state path | Result | Blocker |
| --- | --- | --- | --- |
| Semantic SDK, dumps, and generated offsets | `output/2608.1.2.9/semantic-pass05` | **accepted** (exit 0; core_complete + runtime_enrichment_complete; 874 packages) | — |
| Reviewed build-pinned SDK | `output/2608.1.2.9/pinned-pass02` | **accepted** (exit 0; 874 packages; identical to semantic output) | — |
| Whole-version refresh | this note | in progress | fixtures/tests/graph pending |

## Build identity

Currently pinned (to be replaced): timestamp `0x6A79AC3D`, `SizeOfImage`
`0x1A3CB000`, `.text` RVA `0x1000` size `0x0F798000`, definition
`tslgame-build-pinned-6a79ac3d` (game `2608.1.1.67`).

New live build under refresh:

| Field | Value | Provenance |
| --- | --- | --- |
| Game-version text | `2608.1.2.9` | CE `get_file_version` (major 2608, minor 1, release 2, build 9) |
| PE timestamp | `0x6A91588E` | live mapped COFF `TimeDateStamp` (bytes `8E 58 91 6A`) |
| `SizeOfImage` | `0x1A019000` | dumper `pe-dump` reconstruction (process transport) and CE module size |
| `.text` RVA / VirtualSize | `0x1000` / `0x0F57B000` | reconstructed section header |
| `.text` SHA-256 | `87CD0431E8A435D902D09966CC028F79DDA34FADD0F07DCBFB4CD113727B0C2A` | computed from dump `.text` section bytes |
| Dump SHA-256 | `AEBC73EF1286B5B74342217FA5952CE1454E44966E2AE6F9F9E9225B83580A36` | full reconstructed image hash |
| Static program identity | `output/2608.1.2.9/TslGame_dump.exe` | dumper pe-dump |
| Live module identity | base `0x7FF66E8C0000`, PID 29512, 50 modules | CE `get_process_info` (ephemeral) |
| Live module path | `D:\SteamLibrary\steamapps\common\PUBG\TslGame\Binaries\Win64\TslGame.exe` | CE `enum_modules` |

NumberOfSections: 17. Machine: 0x8664 (x64). Characteristics: 0x0022.
ImageBase: 0x7FF66E8C0000 (ephemeral).

## MCP session and capability resolution

| Adapter | Instance/process | Program/module | Exact tool/capability | Status |
| --- | --- | --- | --- | --- |
| Cheat Engine MCP | PID 29512 | TslGame.exe | process/module enumeration | available |
| Cheat Engine MCP | PID 29512 | TslGame.exe | PE/section/address/protection reads | available |
| Cheat Engine MCP | PID 29512 | TslGame.exe | bounded AOB/search/disassembly | available |
| Cheat Engine MCP | PID 29512 | TslGame.exe | bounded read-only semantic probes | available |
| Ghidra MCP | none | — | bounded static function decompiler | **blocked** (no instances) |
| Driver transport | — | — | complete registry walk/bulk capture | not needed (process transport works) |
| Repository | — | — | decoder/validator/replay entry point | available |

Cheat Engine owned discovery, match enumeration, disassembly, bytes, and live
probes. Ghidra was not available; no Ghidra search, reference, instruction-listing,
memory-map, or byte-read tool was used. No Cheat Engine write, allocation,
injection, Auto Assembler, debugger, pause, code-execution, or Lua tool was used.

## Capture sessions and elevation

| Route/pass | Output | State file | Log | Administrator token | Exit/status |
| --- | --- | --- | --- | --- | --- |
| Pinned baseline | `output/2608.1.2.9/pinned-pass01` | `pinned-pass01.capture-state.json` | `pinned-pass01.capture.log` | false | running |
| Semantic pass 01 | `output/2608.1.2.9/semantic-pass01` | `semantic-pass01.capture-state.json` | `semantic-pass01.capture.log` | false | running |

### PlanOnly argument arrays

Semantic route:
```
run --memory-transport process --process TslGame.exe --output output/2608.1.2.9/semantic-pass01 --semantic-discovery --pattern-catalog pattern-catalog.yaml --generate
```

Pinned route:
```
run --memory-transport process --process TslGame.exe --output output/2608.1.2.9/pinned-pass01
```

## Baseline failures

| Route | Output | Result | Accounting |
| --- | --- | --- | --- |
| Pinned (default) | `output/2608.1.2.9/pinned-pass01` | **fail-closed on identity mismatch**; no output dir, no partial artifacts | expected `0x6A79AC3D`/`0x1A3CB000`/size `0x0F798000`; observed `0x6A91588E`/`0x1A019000`/size `0x0F57B000` |
| Semantic pass 01 | `output/2608.1.2.9/semantic-pass01` | **fail-closed at GObjects**; only `diagnostics/` written | XeDecrypt initialized OK (storage `data_rva=0x10905328`, keyed ABI); GNames traversal OK (element_count=1185222, chunk_count=72); then "validated GObjects catalog alternatives decoded no in-image array/count storage candidates" |

Bootstrap order confirmed: XeDecrypt (works) -> GNames (works) -> GObjects (first blocker) -> UObject -> Reflection.

## AOB rescan on live 2608.1.2.9 (read-only, no elevation)

Production `pattern-catalog.yaml` AOBs scanned against the attached module.
Match addresses are ephemeral; only cardinality is recorded.

| Family / catalog entry | Max | Live matches | Status |
| --- | ---: | ---: | --- |
| XeDecrypt `tslgame-xedecrypt-direct-cold-consumers-v4` | 32 | 8 | **survives** |
| GNames `tslgame-gnames-unreal-names-accessor-v2` | 8 | 2 | **survives** |
| GObjects `tslgame-gobjects-index-guard-and-storage-v4` | 512 | 0 | **broke** |
| GObjects `tslgame-gobjects-index-guard-and-storage-v5` | 512 | 0 | **broke** |
| UObject internal-index `...-v4` | 512 | 0 | **broke** |
| UObject internal-index `...-v5` | 512 | 511 | **survives** |
| UObject FName header `...-v5` | 8 | 0 | **broke** |
| UObject protected-header `...-v4` | 1 | 0 | **broke** |
| Reflection linker v7 | 1 | 0 | **broke** (mask changed 0x7FFF -> 0x3FFF) |
| Reflection native-dispatch v7 | 4 | 0 | **broke** (FunctionFlags +0xE8 -> +0xEC) |
| GWorld `tslgame-gworld-direct-store-v1` | 64 | 16 | **survives** |
| Projectile warning v1 | 1 | 0 | **broke** (offset-specific) |
| Last update velocity v1 | 1 | 1 | **survives** |
| Item definition v1 | 8 | 8 | **survives** |

### New patterns derived (CE-only, no Ghidra)

| New entry | Matches | Key change |
| --- | ---: | --- |
| `tslgame-gobjects-index-guard-and-storage-v6` | 2 | array load `mov [rsp+X],rcx` (was `mov [rsp+X],rax`); XeDecrypt call `mov ecx,r15d` (was `mov ecx,KEY`); inline decrypt shr8/shl18/or/sub/ror8/xor (two-word); flags test `test [rax+8],r12d` (was `test [rax+8],imm32`) |
| `tslgame-uobject-fname-header-consumer-v6` | 2 | FName moved to +0x0C (index) and +0x10 (number) from +0x18/+0x1C |
| `tslgame-reflection-ustruct-linker-v8` | 1 | embedded mask 0x3FFF (was 0x7FFF); Next +0x30, children/link +0xE0 stable; unique at RVA 0x5036C0 |
| `tslgame-reflection-ufunction-native-dispatch-v8` | 1 | FunctionFlags +0xEC (was +0xE8); Native flag 0x400, vtable +0x208/+0x210 stable |
| `tslgame-reflection-uenum-names-consumer-v1` | 1 | UEnum Names array consumer (Data +0x48, Count +0x50); provides missing 0x48 offset to reflection candidate envelope |

GObjects v6 decoded storage (both matches alias): array `0x122DD260`, count
`0x122DD268`, XeDecrypt storage `0x10905328`. Live count = 233,752 objects.
Array pointer is Xe-encrypted (raw `0x5FFFFFFFCFEE0490`).

UObject layout changes on this build: FName moved from +0x18/+0x1C to
+0x0C/+0x10. Class moved from +0x20 to +0x18. Outer moved from +0x10 to
+0x20. The protected-header consumer shape changed completely; no new
pattern derived yet.

Still stale (no new pattern derived yet): UObject protected-header v4,
projectile warning v1.

### Accepted semantic Core Offset Catalog (2608.1.2.9)

```
XENUINE_DECRYPT = 0x10905328
UWORLD          = 0x1231C808   (GWorld storage RVA)
CHUNK_SIZE      = 0x4050       (16464 FNameEntry ptr slots/chunk; was 0x3F00)
GNAMES: storage 0x125ADC20, inner 0x125ADC00 (resume op 4),
  ops [Xe(0x483ECDBD), Deref, Xe(0x483ECDD4), Deref, Xe(0x483ECDEF)],
  chunks_member +0x0, element_count +0x10, chunk_count +0x8, count_width 8
GOBJECTS: array 0x122DD260, count 0x122DD268 (After +0x8), array Xe key 0x1,
  item stride 0x18, object ptr +0x0 Raw
UObject: size 0x30, InternalIndex +0x28, Class +0x20 (BitMix64),
  FName index +0x0C / number +0x10 (BitMix32), Outer +0x18 (BitMix64)
Reflection linker RVA 0x5036C0; Next +0x30, children/link +0xE0;
  UFunction FunctionFlags +0xEC, native dispatch vtable +0x208/+0x210
RUNTIME_ENRICHMENT = Some(): GameInstance +0x418, LocalPlayers +0xE0
```

### Pinned definition update (2608.1.2.9)

Updated `src/pinned_sdk.rs` with the new identity conjunction, GObjects v6 AOB,
corrected UObject layout (Class/Outer swapped from prior assumption), new
BitMix64/BitMix32 transforms, UStruct PropertiesSize +0xD8 / MinAlignment +0xB0,
UProperty ArrayDim +0x3C / ElementSize +0x8C, UFunction FunctionFlags +0xEC,
reflection linker RVA 0x5036C0, and game version `build-pinned-6A91588E`.

GNames pinned locator switched from `decode_gnames_inline_root_recipe_candidates`
to `decode_gnames_helper_root_recipe_candidates` because the accessor uses a
helper function indirection on this build.

## Surface inventory

Pre-edit snapshot: `output/2608.1.2.9/surfaces-before.json`

| Surface | Before | After | Classification | Evidence |
| --- | --- | --- | --- | --- |
| Pinned definition | pending | | | |
| Pattern Catalog/decoders | pending | | | |
| Non-AOB envelopes/ABI | pending | | | |
| Canonical catalog | pending | | | |
| Offset selectors/layout | pending | | | |
| Fixtures/research oracles | pending | | | |
| Capture safety policy | pending | | | |

## Pattern-family evidence

(pending AOB rescans against new build)

| Entry/family | Candidate AOB | CE matches | Ghidra decompiled functions | Decoder result | Viable identities | Decision |
| --- | --- | ---: | ---: | --- | ---: | --- |
| | | | | | | |

### Static recovery trace

| Entry/family | CE search/anchor | Ghidra-decompiled consumer/data flow | Rejection witness | CE byte window |
| --- | --- | --- | --- | --- |
| | | | | |

### Live semantic probes

| Candidate identity | CE reads performed | Bounds/sample | Invariants passed | Invariants failed | Decision |
| --- | --- | --- | --- | --- | --- |
| | | | | | |

## Non-AOB semantic closure

(pending)

## Build-pinned promotion

(pending)

## Canonical names and selectors

(pending)

## Duplicate-surface audit

(pending)

## Verification

| Gate | Command/tool | Result |
| --- | --- | --- |
| Formatting | `cargo fmt -- --check` | pending |
| Lints | `cargo clippy --all-targets -- -D warnings` | pending |
| Focused tests | | pending |
| Full tests | `cargo test --all-targets` | pending |
| CE bounded rescan | AOB/search limit 100 where supported | pending |
| Ghidra static decompilation | accepted/rejected containing functions | blocked (no instance) |
| Live read-only probes/driver capture | | pending |
| Surface snapshot diff | | pending |
| Temporary-probe cleanup | `rg -n "TEMP_REFRESH\|operator research output\|manual current-build.*research\|DEBUG-.*refresh" src tests` | pending |
| Semantic artifact set | capture state plus required files | pending |
| Pinned artifact set | capture state plus required files | pending |
| Graph update | `graphify update .` | pending |
| Final diff/oracle audit | | pending |

## Authorization and blockers

- Reviewed Build-Pinned SDK Authority for the new identity: **pending**
- Current-Invocation Semantic Authority for the new build: **pending**
- Presentation/selection publication for the new build: **pending**

Blockers:
- Ghidra MCP unavailable: static function decompilation cannot be performed.
  All Ghidra-dependent evidence gates are blocked. CE-only evidence collection
  proceeds with explicit labeling.
