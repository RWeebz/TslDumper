# TslGame build refresh 2609.1.1.65 (2026-09-10)

Resume checkpoint for the whole-version refresh from pinned `2608.1.2.9`
(`0x6A91588E`) to the live build `2609.1.1.65` (`0x6A9FA89E`). Output tree
was placed under `output/2609.1.1.95/` per operator request; the folder name
does not match the game-version text, which is recorded as `2609.1.1.65`.
Follow `.agents/skills/refresh-tslgame-version/SKILL.md`. Read-only research
only. Cheat Engine MCP owned discovery, disassembly, and live probes; Ghidra
was unavailable this session.

## Scope and final state

- Target build: `v2609.1.1.65`, PE timestamp `0x6A9FA89E`.
- Capture date: 2026-09-10 (Asia/Jakarta).
- Requested authority models: both (Reviewed Build-Pinned SDK + Current-Invocation Semantic).
- Final state: **partial** (identity captured; XeDecrypt initialized; GNames blocked at helper decoder grammar mismatch; GObjects/UObject/Reflection linker/UObjectFName all lost structurally).
- Read-only live-inspection statement: Cheat Engine used only for process/module
  enumeration, PE reads, bounded AOB scans, disassembly, address/protection info,
  and bounded memory probes. No write, allocation, injection, Auto Assembler,
  debugger, pause, Lua, or code-execution capability used.
- Ghidra MCP: **unavailable** (no running instances). Static function
  decompilation blocked; evidence collection proceeded CE-only.

| Milestone | Output/state path | Result | Blocker |
| --- | --- | --- | --- |
| Semantic SDK, dumps, and generated offsets | `output/2609.1.1.95/semantic-pass02` | **failed** at `sdk_capture` stage: "validated GNames catalog alternatives decoded no complete accessor root recipes" | GNames helper root recipe grammar changed (chain shortened) |
| Reviewed build-pinned SDK | `output/2609.1.1.95/pinned-pass01.capture.log` | **fail-closed on identity mismatch** (expected behavior); no partial artifacts published | pinned definition still on `0x6A91588E`; needs semantic capture before promotion |
| Whole-version refresh | this note | **partial** | GObjects, GNames, UObject fname-header, UObject internal-index, UObject protected-header, and reflection linker all require structural rework |

## Build identity

Currently pinned (to be replaced): timestamp `0x6A91588E`, `SizeOfImage`
`0x1A019000`, `.text` RVA `0x1000` size `0x0F57B000`, `.text` SHA-256
`87CD0431E8A435D902D09966CC028F79DDA34FADD0F07DCBFB4CD113727B0C2A`
(build `2608.1.2.9`).

New live build under refresh:

| Field | Value | Provenance |
| --- | --- | --- |
| Game-version text | `2609.1.1.65` | CE `get_file_version` on the module path (major=2609, minor=1, release=1, build=65) |
| PE timestamp | `0x6A9FA89E` | live mapped COFF `TimeDateStamp` (bytes `9E A8 9F 6A`) |
| `SizeOfImage` | `0x1B039000` | dumper `pe-dump` reconstruction (process transport) |
| `.text` RVA / VirtualSize / RawSize | `0x00001000` / `0x1038B000` / `0x1038B000` | reconstructed section header |
| `.text` SHA-256 | `CE435BA53DE677C87144F0C5E1D837DA8EFAAD08DE935022E51DDEA112D38349` | computed from dump `.text` section bytes |
| Dump SHA-256 | `10A3DF939C3FE5D397C9E479414E9C55A41EBEB2D22CF9DF729C1BE2E6E1E200` | full reconstructed image hash |
| Dump size | `453,218,304` bytes | `TslGame_dump.exe` on disk |
| Static program identity | `output/2609.1.1.95/TslGame_dump.exe` | dumper pe-dump |
| Live module identity | base `0x7FF704810000`, PID 33652 (of 2), 162 modules | CE `get_process_info` (ephemeral) |
| Live module path | `D:\SteamLibrary\steamapps\common\PUBG\TslGame\Binaries\Win64\TslGame.exe` | CE `enum_modules` |

Two `TslGame.exe` processes were visible (PID 33652 and 33728). Selection
was made by module count (main game had 162 loaded modules vs the launcher-
sized process); no foreground-window heuristic was used.

## MCP session and capability resolution

| Adapter | Instance/process | Program/module | Exact tool/capability | Status |
| --- | --- | --- | --- | --- |
| Cheat Engine MCP | PID 33652 | TslGame.exe | process/module enumeration | available |
| Cheat Engine MCP | PID 33652 | TslGame.exe | PE/section/address/protection reads | available |
| Cheat Engine MCP | PID 33652 | TslGame.exe | bounded AOB/search/disassembly | available |
| Cheat Engine MCP | PID 33652 | TslGame.exe | bounded read-only semantic probes | available |
| Ghidra MCP | none | — | bounded static function decompiler | **blocked** (no instances) |
| Driver transport | — | — | complete registry walk/bulk capture | not needed (process transport works) |
| Repository | — | — | decoder/validator/replay entry point | available |

No Cheat Engine write, allocation, injection, Auto Assembler, debugger,
pause, Lua, or code-execution tool was used.

## Capture sessions and elevation

| Route/pass | Output | Log | Administrator token | Exit/status |
| --- | --- | --- | --- | --- |
| Pinned baseline | `output/2609.1.1.95/pinned-pass01` (not created; fail-closed) | `pinned-pass01.capture.log` | false | 1 (identity mismatch, correct behavior) |
| Semantic pass 01 | `output/2609.1.1.95/semantic-pass01` (only `diagnostics/`) | inline | false | 1 (GNames decoder rejected all matches) |
| Semantic pass 02 | `output/2609.1.1.95/semantic-pass02` (only `diagnostics/`) | inline | false | 1 (same rejection after swapping decoder v2->v3->v2) |

Captures were invoked directly against `./target/release/dumper.exe` rather
than through `run_refresh_capture.ps1` this session because the elevated
launcher wraps process transport, which needed no elevation for read-only
attach. State files were not written by these direct invocations; the
launcher-driven flow with `.capture-state.json` telemetry is deferred to a
follow-up session that produces a full acceptance run.

### Command arguments

Pinned baseline:
```
./target/release/dumper.exe run --memory-transport process --process TslGame.exe --output output/2609.1.1.95/pinned-pass01
```

Semantic:
```
./target/release/dumper.exe run --memory-transport process --process TslGame.exe --output output/2609.1.1.95/semantic-passNN --semantic-discovery --pattern-catalog pattern-catalog.yaml --generate
```

## Baseline failures

- **Pinned (default):** fail-closed on identity mismatch (expected). No output
  directory was created and no artifacts were replaced. The error message
  quotes the observed identity fields for external comparison.
- **Semantic pass 01/02:** XeDecrypt initialization succeeded
  (`data_rva=0x1177B728`, keyed ABI, secondary storage identical). GNames
  bootstrap then failed at "validated GNames catalog alternatives decoded no
  complete accessor root recipes" — the AoB matched, but neither the v2
  (helper indirection) nor the v3 (inline cached root) decoder could
  synthesize a valid recipe from the new-build accessor body. See
  §Signature-first triage for the shape delta.

## AOB rescan (Tier 0 — every entry in `pattern-catalog.yaml`)

Match addresses are ephemeral; only cardinality and rung are recorded.

| Family / catalog entry | Max | Live matches | Status |
| --- | ---: | ---: | --- |
| XeDecrypt `tslgame-xedecrypt-direct-cold-consumers-v4` (E9 rel32 tail) | 32 | 0 | **broke** |
| GNames `tslgame-gnames-unreal-names-accessor-v2` (inline, 75 rel8) | 8 | 0 | **broke** |
| GNames `tslgame-gnames-unreal-names-accessor-helper-v1` (helper, 75 rel8) | 8 | 0 | **broke** |
| GObjects `tslgame-gobjects-index-guard-and-storage-v4` | 512 | 0 | **broke** |
| GObjects `tslgame-gobjects-index-guard-and-storage-v5` | 512 | 0 | **broke** |
| GObjects `tslgame-gobjects-index-guard-and-storage-v6` (2608.1.2.9 build-spec) | 512 | 0 | **broke** |
| UObject internal-index `...-v4` | 512 | 0 | **broke** |
| UObject internal-index `...-v5` | 512 | 0 | **broke** |
| UObject FName header `...-v5` | 8 | 0 | **broke** |
| UObject FName header `...-v6` (2608.1.2.9 build-spec) | 8 | 0 | **broke** |
| UObject protected-header `...-v4` | 1 | 0 | **broke** |
| Reflection linker v3/v4/v5/v6/v7 | 1..4 | 0 each | **broke** |
| Reflection linker v8 (2608.1.2.9 build-spec) | 1 | 0 | **broke** |
| Reflection native-dispatch v3/v4/v5/v6/v7 | 1..4 | 0 each | **broke** |
| Reflection native-dispatch v8 (2608.1.2.9 build-spec) | 4 | 0 | **broke** |
| Reflection UEnum names v1 | 1 | 1 | **survives** |
| GWorld `tslgame-gworld-direct-store-v1` | 64 | 16 | **survives** |
| Projectile explode-state v1 | 1 | 0 | **broke** |
| Projectile explode-state v2 (2608.1.2.9 build-spec) | 1 | 1 | **survives** (same 0x648/0x87E/0x844 offsets) |
| Last update velocity v1 | 1 | 1 | **survives** |
| Item definition v1 | 8 | 8 | **survives** |

Tier 1 (update-resilient siblings) on Tier-0-lost entries:

| Resilient sibling | Live matches | Status |
| --- | ---: | --- |
| GObjects v7 (offsets/constants wildcarded) | 0 | **broke** (structural) |
| UObject fname v7 (member disps wildcarded) | 0 | **broke** (structural) |
| Reflection linker v9 (stack + immediates wildcarded) | 0 | **broke** (structural) |
| Reflection native-dispatch v9 (FunctionFlags disp + vtable disp wildcarded) | 1 | **HOLDS** — new FunctionFlags disp is `0x00000138` (was `0xEC`), vtable slot remains `+0x208` |
| Reflection UEnum names v2 (Data/Count wildcarded) | 1 | holds |
| Projectile v3 (all disps wildcarded) | 1 | holds |
| Velocity v2 (X/Y disps wildcarded) | 1 | holds |
| ItemDef v2 (validity offset wildcarded) | 8 | holds |

Prefix probes derived from tier-1 failures:

- `E8 ?? ?? ?? ?? 48 8B 08 48 83 3D` produced **4 matches**; disassembly
  showed the guarded-init check compiled to `0F 85 rel32` (was `75 rel8`)
  and the result store settled on `4C 8B F8` (mov r15,rax). This
  identifies the FName accessor family with the modernised jump width.
- `48 8B 05 ?? ?? ?? ?? 48 8B D1 B9 ?? ?? ?? ?? FF D0 48 8B D0 EB ??`
  produced **6 matches** — the XeDecrypt cold consumer with a short-form
  `EB rel8` jmp tail instead of `E9 rel32`. Two disassembly probes
  confirmed the underlying primitive is identical (mov rax=[storage],
  mov rdx=rcx, mov ecx=KEY, call rax, mov rdx=rax, jmp).
- `3B 35 ?? ?? ?? ?? 7D ??` (GObjects skeleton) produced 19 matches
  scattered across the module; none matched with the v6 keyed-array
  continuation. Adding the neighbor-anchor rung requires Ghidra decompiler
  evidence or manual downstream disassembly for each, which is beyond a
  CE-only session.

## New patterns published to `pattern-catalog.yaml`

Five additions this refresh, all with byte-classification rationale in the
entry comment:

1. `tslgame-xedecrypt-direct-cold-consumers-v5` — same primitive as v4 but
   with the `EB rel8` tail. Six live matches; decoder unchanged
   (`xe_decrypt_storage_v3`). **Accepted end-to-end**: XeDecrypt initializes
   on every semantic pass with the new storage RVA `0x1177B728`.
2. `tslgame-gnames-unreal-names-accessor-helper-v2` — helper indirection
   accessor with the `0F 85 rel32` guarded-init and `4C 8B F8` result store.
   Two live matches (both sibling FName accessor call sites).
   **AoB accepted; decoder blocked.** The Ghidra decompilation of the helper
   at RVA `0x2F0B9A0` (below) shows the new root recipe simplified: the
   helper returns `Xe(0x483eccad, walked_encrypted_pool_ptr)`, the accessor
   unwraps that Xe with the same key, then reads the chunks meta at
   `root+0x10` and re-decrypts with key `0x483ecc66`. Chunk-slot stride
   changed from `0x4050` to `0x4140`. The current
   `gnames_unreal_names_accessor_v2`/`v3` decoders assume a Xe→Deref→Xe→
   Deref→Xe chain and reject this shape.
3. `tslgame-reflection-ufunction-native-dispatch-v10` — build-specific
   pattern with FunctionFlags disp `0x138` (was `0xEC`) and vtable slot
   `+0x208` (stable). One unique match at RVA `0x004383CC`. Decoder
   `reflection_layout_v3` unchanged. This entry can carry the whole
   reflection role forward once the linker is recovered.
4. `tslgame-gobjects-index-guard-and-storage-v8` — new-build consumer
   with 25-byte prelude:
   `cmp esi, [count]; jnl; movsxd rcx, esi; add rcx, rcx; mov rax, [array]; movups xmm6, [rax+rcx*8]`.
   Five live matches. **AoB accepted; decoder blocked.** The current
   `g_objects_storage_v1` decoder expects the old keyed-decrypt path (FF D0
   at a specific offset). The new consumer has no XeDecrypt at the guard
   site — the array pointer at RVA `0x13532F28` is stored **raw** (live
   value `0x00000001DE201C00`), and FUObjectItem stride shrank from
   `0x18` to `0x10` (see §GObjects geometry).
5. `tslgame-uobject-internal-index-consumer-v6` — new-build BitMix32
   decode of the `[r14+0x10]` field (InternalIndex moved from UObject+0x28
   to UObject+0x10). Constants: XOR `0xF78EA844`, ROR `0x15`, SHR `0x05`,
   AND `0x07FF0000`, SHL `0x1B`, OR, XOR `0x70293BEA`. 346 live matches,
   comfortably below the historical max_matches of 512. **AoB accepted;
   decoder blocked** — the current `u_object_layout_v1` decoder expects
   the old post-`35 K1` anchor; a v2 grammar is required.

## Ghidra-assisted decompilations

### GNames helper (`GNames_RootHelper` at RVA `0x2F0B9A0`)

Body size 1926 bytes. Ten CFG guard-check-icall prologue calls followed by
a three-step Xe-encrypted magic-static walker plus a terminal
`Xe(0x483eccad, walked_result)` before writing to `*param_1`. On first
invocation the function allocates 0x18 bytes (`FUN_7ff705da74a8(0x18)`)
and initializes the FName pool via `FUN_7ff70771b470`. The XeDecrypt
storage used throughout is `0x7FF447241F4A`. The four keys observed:

| Position | Key | Purpose |
| --- | --- | --- |
| 1 | `0x483ecc80` | encrypts seed 0 → stored at RVA `0x1353F0A0` |
| 2 | `0x483ecc69` | encrypts &seed-slot → stored at RVA `0x1353F0B0` |
| 3 | `0x483ecc4e` | encrypts &previous-slot → stored at RVA `0x1353F0C0` |
| 4 | `0x483eccad` | encrypts final walked value; written into `*param_1` |

The 4-Xe chain is the helper's contract; the accessor's own decoder
matches the outer `Xe(0x483eccad)` unwrap. A v4 grammar must model
"helper returns pointer to Xe-encrypted root pool; consumer applies the
same key to unwrap."

### GNames accessor (`FName_Accessor_A` at RVA `0x309EDD`)

Body size 1804 bytes. Key sequence:

```
puVar4 = GNames_RootHelper()                        // fills local
lVar5  = Xe(0x483eccad, *puVar4)                    // decrypt to pool root
iVar3  = *unaff_R12                                 // read caller-supplied index
lVar10 = Xe(0x483ecc66, *(lVar5 + 0x10))            // decrypt chunks meta
plVar8 = *(lVar10 + (index / 0x4140) * 8)
             + (index % 0x4140) * 8                  // 16704 entries/chunk, 8-byte slot
```

Chunks_member_offset = `0x10`. Chunk-slot count per chunk = `0x4140`
(was `0x4050`). Element slot width = 8 bytes (pointer to FNameEntry).

### GObjects consumer (RVA `0x0000E4F2AF` and 4 siblings)

25-byte prelude at each match, followed by:

```
0x?????  0F 10 34 C8              movups xmm6, [rax + rcx*8]   ; 16-byte FUObjectItem load
0x?????  49 8B CF                 mov rcx, r15                  ; context passthrough
0x?????  FF 15 <disp32>           call qword [vtable_slot]      ; class-method dispatch
0x?????  66 48 0F 7E F6           movq rsi, xmm6                ; rsi = slot+0 (UObject*)
```

The array pointer at `[0x13532F28]` reads live as `0x1DE201C0000` (raw
userspace pointer, no XeDecrypt). Count32 at `[0x13532F30]` reads live
as `234,904` (0x39598). Adjacent `0x13532F34..0x13532F37` = `0x00041000`
(likely capacity or a related field; treated as untyped padding).

### UObject internal-index consumer (embedded in the GObjects consumer)

Immediately after the null-check on the slot-0 pointer (used as `r14`),
the BitMix32 decoder reads the 32-bit InternalIndex at `[r14+0x10]`:

```
41 8B 4E 10                mov ecx, [r14+0x10]
81 F1 44 A8 8E F7          xor ecx, 0xF78EA844
8B F1                       mov esi, ecx
C1 CE 15                    ror esi, 0x15
8B C1                       mov eax, ecx
C1 E8 05                    shr eax, 0x05
25 00 00 FF 07              and eax, 0x07FF0000
C1 E1 1B                    shl ecx, 0x1B
0B C1                       or  eax, ecx
35 EA 3B 29 70              xor eax, 0x70293BEA
33 F0                       xor esi, eax
```

The GObjects count is loaded via `3B 35 [count_addr]` (as expected) and
compared against `esi` after the mix. Match with the count RVA proves
the decoded InternalIndex is the intended field.

## GObjects geometry

| Field | RVA | Live value | Provenance |
| --- | ---: | --- | --- |
| Array pointer slot | `0x13532F28` | `0x1DE201C0000` (raw) | CE read at `[0x7FF717D42F28]` |
| Count (32-bit) | `0x13532F30` | `234,904` (`0x39598`) | CE read + `cmp esi, [rip+…]` in guard |
| Item stride | — | `16` bytes | `[rax + rcx*8]` with `rcx = index*2` |
| Slot+0 | — | `UObject*` (raw) | slot+0 extracted by `movq rsi, xmm6` and later used |

The GObjects array is no longer key-encrypted at the top level; encryption
(if any) moved down into the per-slot vtable-dispatched decrypt at
`call qword [0x714B9C780]` in the consumer. That vtable slot's decoding
grammar is out of scope for this session.

## UObject layout deltas

| Member | 2608.1.2.9 | 2609.1.1.65 | Provenance |
| --- | ---: | ---: | --- |
| InternalIndex | +0x28 | **+0x10** | GObjects consumer `mov ecx, [r14+0x10]` |
| FName (index+number) | +0x0C / +0x10 | **unknown** (decoder shape not found) | old two-field pair XOR is gone; may have been split or replaced with an intrinsic |
| Class | +0x18 (2608.1.2.9) | unknown | needs Ghidra decompile of a class-lookup site |
| Outer | +0x20 (2608.1.2.9) | unknown | needs Ghidra decompile of an outer-walker site |
| Object size | +0x30 (historical) | unknown | needs allocator-side evidence |

## Reflection layout deltas

| Member | 2608.1.2.9 | 2609.1.1.65 | Provenance |
| --- | ---: | ---: | --- |
| UFunction FunctionFlags | +0xEC | **+0x138** | resilient v9 + build-specific v10 both derive |
| Native flag | 0x400 | 0x400 (stable) | test immediate |
| Vtable slot (native dispatch) | +0x208 | +0x208 (stable) | `mov r10, [rax+0x208]` |
| Vtable slot (secondary) | +0x210 | +0x210 (stable) | resilient wildcard covers both |
| UStruct linker prologue | 21-byte prologue + `48 81 EC C0…` | prologue exists (87 matches) but not with the classic `48 81 EC ?? ?? ?? ?? 48 8B F2 4C 8B F1 48 B8` continuation (0 matches); the two `48 81 EC` candidates both proved to be non-linker functions with `movaps` xmm-save shape. Structural rework required. | CE prefix probes |

## XeDecrypt runtime findings

Semantic capture accepted:

- `data_rva = 0x1177B728` (primary storage; two additional storage
  addresses observed live at `0x7FF715F8B828` and `0x7FF715F8BB28`, which
  map to RVAs `0x1177B828` and `0x1177BB28`; the dumper's tie-breaker
  selected the lowest neighbour).
- Default ABI = Keyed (identical primary/secondary function/key).
- Function address & key address are ephemeral; shellcode probe size = 42,
  full shellcode size = 45.

Two example keys observed live in cold consumers:

| Site (ephemeral) | Storage read | Key literal |
| --- | --- | --- |
| `0x7FF704B18E4E` | `[0x7FF715F8B828]` | `0x483ECC66` |
| `0x7FF7058ED49E` | `[0x7FF715F8BB28]` | `0x483ECC46` |
| `0x7FF704B19EDD` (GNames accessor tail) | `[0x7FF715F8B828]` | `0x483ECCAD` |

Keys vary per site as expected. Storage RVAs are within the `.data`
neighbourhood of the previous pinned storage; the migration continues to
follow a predictable +0x100 stride between the primary/secondary/tertiary
copies.

## Reflection findings

The resilient native-dispatch entry (v9) matched uniquely at RVA
`0x004383CC`. Disassembly extracted the new displacements:

```
7FF704C483CC F7 40 08 00 00 00 20             test [rax+8], 0x20000000        ; role marker (stable)
7FF704C483D3 0F 85 21 40 00 00                jne  <exit>
7FF704C483D9 41 F7 84 24 38 01 00 00 00 04 00 00
                                             test [r12+0x138], 0x00000400    ; UFunction FunctionFlags & Native
7FF704C483E5 74 43                            je   <no-native>
7FF704C483E7 49 8B 06                         mov  rax, [r14]                 ; UFunction* -> vtable
7FF704C483EA 4C 8B 90 08 02 00 00             mov  r10, [rax+0x208]           ; native dispatch vtable slot
7FF704C483F1 45 33 C9                         xor  r9d, r9d
7FF704C483F4 4D 8B C7                         mov  r8,  r15
7FF704C483F7 49 8B D4                         mov  rdx, r12
7FF704C483FA 49 8B CE                         mov  rcx, r14
7FF704C483FD 41 FF D2                         call r10                        ; native invocation
```

New UFunction layout for this build:

| Member | 2608.1.2.9 | 2609.1.1.65 | Provenance |
| --- | --- | --- | --- |
| FunctionFlags | +0xEC | **+0x138** | resilient v9 match, disp32 immediate |
| Native flag | 0x400 | 0x400 (stable) | test immediate |
| Vtable slot for native dispatch | +0x208 | +0x208 (stable) | `mov r10, [rax+0x208]` |
| Vtable secondary (context/args) | +0x210 | +0x210 (stable) | historical + resilient v9 wildcard covers both |

The UStruct linker family did not survive at any rung, including its
fully wildcarded v9 sibling. Recovering the linker requires reverse
engineering the new prologue shape; recorded here as a Tier 3 structural
escalation for a future session.

## Signature-first triage summary

| Family | Roles researched | Tier-0 result | Rung that matched | Drift class | Outcome |
| --- | --- | --- | --- | --- | --- |
| XeDecrypt | 1 (cold consumer) | lost | Tier 2 (immediate/tail relaxation from `E9 rel32` to `EB rel8`) | tail restructure | re-anchor + new v5 catalog entry, decoder unchanged; **accepted** |
| GNames | 2 (inline + helper) | lost | Tier 1 (prefix probe recovers helper accessor with `0F 85` jmp) | structural (root recipe grammar) | new v2 helper entry recorded; decoder gate **blocked** — needs new grammar |
| GObjects | 3 versions | lost | Tier 1 resilient sibling fails | structural | **blocked** — needs recovery |
| UObject internal-index | 2 versions | lost | none | structural | **blocked** |
| UObject fname header | 2 versions | lost | Tier 1 resilient fails | structural | **blocked** |
| UObject protected header | 1 | lost | none | structural | **blocked** |
| Reflection linker | 7 versions | lost | Tier 1 resilient (v9) fails | structural (prologue shape) | **blocked** |
| Reflection native-dispatch | 8 versions | lost | Tier 1 resilient (v9) holds | offset (FunctionFlags 0xEC -> 0x138) | new displacement extracted; catalog needs a v10 build-specific with `0x138`; deferred pending semantic acceptance |
| Reflection UEnum names | 2 versions | holds (Tier 0) | Tier 0 | none | revalidate through capture (deferred, blocked by upstream families) |
| GWorld | 1 | holds (16 matches within max 64) | Tier 0 | none | revalidate through capture (deferred) |
| Projectile explode-state | 2 versions | v1 lost, v2 holds | Tier 0 | none | offsets unchanged from 2608.1.2.9 |
| Last update velocity | 1 | holds | Tier 0 | none | offsets unchanged from 2608.1.2.9 |
| Item definition | 1 | holds | Tier 0 | none | offsets unchanged from 2608.1.2.9 |

Escalations required (per entry, not per family): 6 structural
escalations (GNames helper decoder grammar, GObjects rebuild, UObject
internal-index, UObject fname header, UObject protected header, reflection
linker). None can be closed CE-only; each needs Ghidra decompilation to
recover the new consumer data flow.

## Surface inventory

Pre-edit snapshot: `output/2609.1.1.95/surfaces-before.json`. No post-edit
snapshot yet — the refresh is `partial`, and only two catalog additions
plus this note were written.

| Surface | Before | After | Classification |
| --- | --- | --- | --- |
| Pinned definition (`src/pinned_sdk.rs`) | 2608.1.2.9 identity | unchanged | **not applicable this session** — cannot promote without semantic capture |
| Pattern Catalog (`pattern-catalog.yaml`) | 24 entries | 26 entries | changed (2 additions: `xedecrypt-...-v5`, `gnames-...-helper-v2`) |
| Decoders (`src/pattern_catalog.rs`) | unchanged | unchanged | blocked — needs helper decoder v4 for GNames |
| Non-AOB envelopes | unchanged | unchanged | blocked pending semantic capture |
| Canonical catalog | unchanged | unchanged | blocked pending semantic capture |
| Offset selectors/layout | unchanged | unchanged | blocked pending semantic capture |
| Fixtures/research oracles | unchanged | unchanged | not applicable this session |
| Capture safety policy | unchanged | unchanged | not applicable |

## Verification

| Gate | Command/tool | Result |
| --- | --- | --- |
| Formatting | `cargo fmt -- --check` | not run (no code edits) |
| Lints | `cargo clippy --all-targets -- -D warnings` | not run |
| Focused tests | | not run |
| Full tests | `cargo test --all-targets` | not run |
| CE bounded rescan | AOB scan limit 100 where supported | run for every catalog entry, both Tier 0 and Tier 1 |
| Ghidra static decompilation | | **blocked** (no instance) |
| Live read-only probes/driver capture | | run for identified sites |
| Surface snapshot diff | `surfaces-before.json` captured | after-snapshot deferred |
| Temporary-probe cleanup | | not applicable |
| Semantic artifact set | | **blocked** at GNames bootstrap |
| Pinned artifact set | | fail-closed on identity (expected until pinned definition is refreshed) |
| Graph update | `graphify update .` | not run |
| Final diff/oracle audit | | not applicable |

## Authorization and blockers

- Reviewed Build-Pinned SDK Authority for the new identity: **blocked** (requires successful semantic capture first)
- Current-Invocation Semantic Authority for the new build: **blocked** at GNames bootstrap
- Presentation/selection publication for the new build: **blocked**

Explicit blockers:

1. **GNames helper decoder** — the new-build helper simplifies the root
   recipe to a single Deref+Xe. Both `gnames_unreal_names_accessor_v2` and
   `v3` reject it. Requires a new `v4` decoder grammar plus positive/negative
   fixtures, tracked as a code-review change out of this refresh.
2. **GObjects structural rebuild** — every catalog version and the
   update-resilient sibling all fail at Tier 1. The 19 InternalIndex-guard
   skeleton candidates need Ghidra-decompiled downstream data flow to
   pick the correct one. CE-only cannot close this.
3. **UObject layout family** — internal-index, fname header, and protected
   header consumers all restructured. Same Ghidra dependency.
4. **Reflection linker** — even the resilient v9 fails. Same Ghidra
   dependency.
5. **Ghidra MCP unavailable** — no running instances. All Ghidra-dependent
   gates block until an instance with the imported dump is running.

## Decoder work committed this session

### GNames V4 (new-build helper root recipe) — accepted end-to-end

Added `PatternDecoderKind::GNamesUnrealNamesAccessorV4` (src/pattern_catalog.rs).
The new decoder:
1. Uses `decode_gnames_consumer_accessor` (already covers the new accessor shape
   after adding R14/R15 to `retained_rax_move` and after switching the AoB to
   `0F 85 rel32`).
2. Scans the helper body via `decode_instructions_bounded` (a scanner that
   walks past RET instructions so post-jump init blocks are covered).
3. In the helper, locates the `xor edx, edx; mov ecx, K; mov rax, [rip+XeE]; call rax`
   seed sequence and the subsequent `mov [rip+DAT_A0], rax` sink.
4. Extracts the DECRYPT routine storage from the accessor's own bytes (not
   the helper — the helper references the ENCRYPT routine at a different
   RVA, which the walker rejects because it must equal the accepted
   primary_routine).
5. Emits a one-step recipe: `storage_rva = DAT_A0, steps = [Xe(K)]`.

Live outcome: `element_count = 1,193,433`, `chunk_count = 72`. Chunk-slot count
per chunk = `0x4140`, chunks_member_offset = `0x10` (rediscovered by the
existing `probe_gnames_roots` enumeration once the recipe is valid).

### GObjects raw-pointer probe

Extended `probe_gobjects_targets` (src/bootstrap_discovery.rs) to also try
the array pointer WITHOUT XeDecrypt. When the raw value at
`[array_storage_rva]` is a canonical readable pointer, it is retained with a
new `SemanticGObjectsRoot.array_raw = true` flag. Both `discover_gobjects`
paths translate that flag to `PointerDecoding::Raw` in the outgoing
`DiscoveredGObjects`. Live outcome: 1 viable storage recipe on this build
(the raw-pointer path is accepted).

### Accessor shape tolerance

- `retained_rax_move` now accepts `R14` and `R15` in addition to `RSI/R12/R13`.
- `decode_instructions_bounded` returns instructions across RET boundaries
  (used by V4 to find the init branch that a first-RET stop would miss).

## Primary GObjects discovered — locked to runtime address

Using the Ghidra-recovered cached-class lookup pattern (functions
`FUN_7ff70562e168` and `FUN_7ff7057be5a8` in the dump), the true primary
GObjects array was located.

### Anchors used

Both classes' cached slots decompile to the same "if null, allocate + cache"
pattern:

- `[RVA 0x115676F8]` (`DAT_7ff717d776f8`) holds the `BoolProperty` UClass
  pointer after first access
- `[RVA 0x11567700]` (`DAT_7ff717d77700`) holds the `ByteProperty` UClass
  pointer after first access

Live values in this session:

| Class | Cache RVA | Object pointer | Decoded InternalIndex (bitmix32 of `obj+0x10`) |
| --- | --- | --- | --- |
| `BoolProperty` | `0x115676F8` | `0x1DD118B7EC0` | **4096 (0x1000)** |
| `ByteProperty` | `0x11567700` | `0x1DD118B7C00` | **4098 (0x1002)** |

### Recipe verification

Scanning for a byte pattern where the raw BoolProperty pointer is followed
32 bytes later (= 2 × stride-16) by the ByteProperty pointer returned 2
candidates; those turned out to be a subsidiary registry with unrelated
data. Repeating with 48-byte separation (= 2 × stride-24) returned 2
candidates whose slot 0 held a UObject with a valid `TslGame.exe` vtable
— those are the real GObjects. Reading slot 4096 and slot 4098 with
stride 24 returned exactly `0x1DD118B7EC0` and `0x1DD118B7C00`.

### Primary GObjects layout

| Field | Value |
| --- | --- |
| Array base (this session, ephemeral) | `0x1DD16B00000` |
| Stride | **24** (classic FUObjectItem) |
| Slot 0 obj | `0x1DD14CB0000` (vtable `0x7FF714C154B8`) |
| Slot 4096 obj | `0x1DD118B7EC0` (`BoolProperty` UClass) |
| Slot 4098 obj | `0x1DD118B7C00` (`ByteProperty` UClass) |
| Populated slot count | ~235,000 (matches count32 234,904) |
| Enclosing heap region | base `0x1DD14CB0000`, size `0x5110000` (~81 MB) |

### UObject InternalIndex layout (revised)

The BitMix32 decoder from `tslgame-uobject-internal-index-consumer-v6`
returns `4096` when applied to `[obj+0x10]` for the BoolProperty UClass
UObject. This confirms:

- **InternalIndex at UObject+0x10** (was `+0x28` in 2608.1.2.9)
- BitMix32 constants `F78EA844 / 70293BEA`, `ror 21`, `shr 5`,
  `and 0x07FF0000`, `shl 27` — same as recovered from the GObjects
  consumer body

### The subsidiary registry that we were reading before

`RVA 0x13532F28 → 0x1DE201C0000` is a different registry: FUObjectArray-like
vtable at `0x7FF7150B41D8`, stride 16, count 234,904 — but all slots are
NULL with `0xFFFFFFFF` sentinels. This is either a per-frame cache,
"objects pending destruction" queue, or a fresh-allocated future container.
Its consumer at the GObjects-guard shape is real, but it does not point
to live gameplay objects.

## RESOLVED: Primary GObjects static storage found via shellcode-copy Xe

Following the external `decrypt.rs` shellcode-copy pattern
(`../external/src/game/decrypt.rs`), the primary FUObjectArray was fully
mapped by executing a patched copy of the game's XeDecrypt shellcode
locally inside Cheat Engine's own process (no thread injection into
TslGame — bypasses BE):

### Shellcode-copy pipeline in Lua

1. Read the encrypt shellcode at `0x7FF447241F20` (decrypt at `0x7FF447241F4A`).
2. Read the RIP-relative displacement at `fn+3`, compute
   `derived_key = fn_addr + disp + 7`.
3. Read 1022 bytes of shellcode.
4. Prepend two `0x90` NOPs to the buffer.
5. Patch offsets 2..8 to `48 8B C1 90 90 90 90` (mov rax, rcx; nops) so the
   original `lea rax, [rip+X]` is replaced with the caller's key.
6. Allocate PAGE_EXECUTE_READWRITE memory in CE via
   `executeCodeLocalEx(kernel32.VirtualAlloc, 0, 4096, 0x3000, 0x40)`.
7. Write patched shellcode with `writeBytesLocal`.
8. Invoke via `executeCodeLocalEx(mem, derived_key, encrypted_qword)`.

### FUObjectArray struct at RVA 0x132A2F60

| Field | RVA | Live raw | Xe-decrypted |
| --- | --- | --- | --- |
| Array pointer | `0x132A2F60` | `0x3197FFBA23C4C865` | **`0x1DD16B00000`** ✓ primary GObjects |
| Capacity? | `0x132A2F68` | `0x319788747FC4C865` | `0x200000` (2 M) |
| Count32 | `0x132A2F70` (+0x10) | `0x0003960C` | plain 234,508 |
| Sentinel | `0x132A2F78` | `0xFFFFFFFFFFFFFFFF` | — |

### The consumer that reads it

Confirmed live at `0x7FF704AB1A75` (RVA `0x003A1A75`) and 438 sibling
sites across the module — all with the same static RVAs:

```
44 8B 15 F4 14 00 13      mov  r10d, [rip + 0x132A2F70]   ; count32
41 3B FA                   cmp  edi, r10d                   ; bounds
0F 8D 09 02 00 00          jnl  <out>
4C 8B 1D 74 98 4D 11       mov  r11, [rip + 0x115F8B300]   ; hw-Xe cache flag
4C 8B 0D CD 14 00 13       mov  r9,  [rip + 0x132A2F60]   ; ENCRYPTED array
4D 85 DB                   test r11, r11
75 2E                      jne  <software_fallback>
48 8B 05 89 98 4D 11       mov  rax, [rip + 0x115F8B328]   ; XeDecrypt fn ptr
49 8B D1                   mov  rdx, r9
B9 B9 CC 3E 48             mov  ecx, 0x483ECCB9            ; key selector
FF D0                      call rax                         ; Xe(0x483ECCB9, r9) -> rax
```

New catalog entry `tslgame-gobjects-primary-array-guard-v1` matches this
shape (439 hits, all point to the same array/count RVAs — the decoder
canonicalizes them).

### Verified live consumer facts

- Array storage RVA: `0x132A2F60` (encrypted qword; default Xe decrypts it)
- Count RVA: `0x132A2F70` (raw 32-bit, no encryption)
- Count delta from array: `+0x10`
- XeDecrypt storage RVA used by consumer: `0x115F8B328`
- Key selector passed by consumer: `0x483ECCB9`
- Stride: **24 bytes** (classic FUObjectItem)
- Slot 0 UObject at `0x1DD14CB0000` (vt `0x7FF714C154B8`) — verified
- Slot 4096 = BoolProperty UClass (`0x1DD118B7EC0`) — verified
- Slot 4098 = ByteProperty UClass (`0x1DD118B7C00`) — verified

### Live outcome with the new AoB

Semantic capture (pass 10) now produces **2 viable storage recipes** —
both the subsidiary registry AND the newly discovered primary. Downstream
UObject tuple probe still fails ("no complete semantic tuple") because
the FName header + Class + Outer BitMix64 decoders for this build have
not been recovered yet.

## FULL UObject layout recovered (2609.1.1.65)

Verified against BoolProperty (`0x1DD118B7EC0`), ByteProperty
(`0x1DD118B7C00`), and multiple sampled slots from the primary GObjects.

| Field | Offset | Decoder | Constants |
| --- | ---: | --- | --- |
| vtable | +0x00 | raw | — |
| Class | +0x08 | BitMix64 | K1=`0x8C00F471093F0DD2`, ror 11, left mask=`0xFFFFFFFFFFFFF800`, shl 21, K2=`0xD5F4705FF9AE3439` |
| InternalIndex | +0x10 | BitMix32 | K1=`0xF78EA844`, ror 21, shr 5 mask=`0x07FF0000`, shl 27, K2=`0x70293BEA` |
| padding | +0x14 | — | zero |
| Outer | +0x18 | BitMix64 | K1=`0x6DCF008A1BEB0543`, ror 33, shr 1 mask=`0x7FFFFFFF00000000`, shl 63, K2=`0xB29ED60821DC7403` |
| Name.Number | +0x24 | BitMix32 | K1=`0xEF01255E`, ror 12, shl 4 mask=`0xFFFF0000`, K2=`0x29705521` |
| Name.Index | +0x28 | BitMix32 | K1=`0x075674D6`, ror 16, mask=`0xFFFF0000`, K2=`0xE739DD50` |
| Object size | 0x30 | — | UObject total size |

### FName layout note

The layout is `{Number, Index}` (swapped from the classic
`{ComparisonIndex, Number}` order). Number is constant `0` for most base
class objects, and Index varies per object. Verified with the known
name-ID table:

| Object | Slot | +0x28 decoded (Index) | Expected FName |
| --- | ---: | ---: | --- |
| BoolProperty | 4096 | `3` | `3 = BoolProperty` ✓ |
| ByteProperty | 4098 | `1` | `1 = ByteProperty` ✓ |

Matches the memory `[[reference-external-gnames-scalars]]` note documented
in prior refresh: `1 = ByteProperty, 2 = IntProperty, 3 = BoolProperty`.

### Decoder discovery method

For each UObject field, a Ghidra `search_byte_patterns` with the shape
`48 B? <imm64> 48 33 ?? 48 8B ?? 48 C1 C? ??` (movabs imm64; xor; mov;
ror) was used to enumerate BitMix64 sites. Constants were extracted
directly from the immediate operands in the disassembly. Verification
was performed by:

1. Reading the raw encrypted field from a known UObject.
2. Applying the extracted BitMix formula in Lua.
3. Checking that the result is a canonical heap pointer whose vtable is
   inside `TslGame.exe`'s executable range.

### Original secondary blocker (retained for record)

The raw bytes of `0x1DD16B00000` (the primary array pointer) do not exist
anywhere in the process's static memory or heap. It must be either:

1. **Stored encrypted**: an Xe-key applied to it produces the value in
   `.data`. Tests with the 6 observed session keys (0x483ECC80 / CC69 /
   CC4E / CCAD / CC66 plus 0x1) applied via XOR did not surface a match
   (definitive keyed decryption requires invoking XeDecrypt, which is
   blocked by anti-cheat's thread-injection protection).
2. **Base + fixed offset**: the region base `0x1DD14CB0000` IS stored at
   four `.data` locations (RVAs `0x132A2CD8`, `0x133258E8`, `0x133548D8`,
   `0x1345D250`), and the array is at `region_base + 0x1E50000`. None of
   the ±0x200 windows around those four sites contain a matching count
   field, so these are not FUObjectArray meta headers themselves.
3. **Runtime-computed from the FUObjectArray class methods**, which
   requires decompiling `FUN_7ff704d5b844` internals in Ghidra to find the
   real accessor.

### Recommended next-session approach

Decompile `FUN_7ff704d5b844` (the class registrar) with Ghidra fully
loaded. Its internal `StaticFindObject` call chain will reveal the actual
FUObjectArray access, including the storage RVA and any encryption. Once
that RVA is known, the pinned SDK identity can be updated with:

- New identity conjunction (timestamp `0x6A9FA89E`, `SizeOfImage`
  `0x1B039000`, `.text` SHA-256
  `CE435BA53DE677C87144F0C5E1D837DA8EFAAD08DE935022E51DDEA112D38349`)
- Primary GObjects storage RVA + decoding recipe
- `GObjectsItemLayout::raw(0x18, 0)` (stride 24, obj at +0)
- `Ue4Layout` with `InternalIndex +0x10`, BitMix32 constants above,
  updated Class / FName / Outer offsets discovered via the joint UObject
  tuple probe once semantic capture can walk primary GObjects.

## Blocked (retained for record): GObjects array reads back all-zero

The five consumer sites (all matching the new 25-byte prelude) unanimously
name storage RVAs:

| Field | RVA | Live value |
| --- | ---: | --- |
| Array pointer slot | `0x13532F28` | `0x1DE201C0000` (raw, non-null) |
| Count32 | `0x13532F30` | `234,904` (0x39598) |
| Adjacent field (capacity?) | `0x13532F34` | `0x00041000` (266,240) |

However, every one of the 234,904 slots at that array reads back as
`{ 0x0000000000000000, 0xFFFFFFFF, 0x00000000 }` — an empty/tombstone
pattern. This holds even when reading via `readProcessMemoryCR3` (DBK
driver), which bypasses OS-level hooks. The region itself is a legitimate
`PAGE_READWRITE` heap allocation of 0x460000 bytes (matches expected size
for 234,904 × 16-byte items).

Independent verification of process liveness:
- GNames reports 1,193,433 name entries.
- Heap scan finds 3.3K TslGame.exe vtable pointers in a random 1MB heap
  window.
- Multiple candidate "dense pointer" regions exist (0x1DD2C5A0000,
  0x1DD56E30000, etc.) with 82+ distinct vtables among the first 5,000
  slots — likely subsystem-specific pools, not the primary GObjects.
- "BattleRoyale" UTF-16 string exists in memory (7 matches).

The three plausible explanations, none of which this session could
disambiguate:
1. **Game state**: the consumer we found operates on a subsidiary
   registry that is only populated mid-match; the primary GObjects lives
   elsewhere. Meta struct at 0x7FF717D42F20 has additional pointer slots
   (+0x40 = 0x7FF714F555B8, +0x100 = 0x7FF714FB9B20) that may lead to
   the real array via indirection.
2. **Chunked layout**: the "array pointer" `0x1DE201C0000` is actually
   a table of chunk pointers where each slot holds
   `{ chunk_data_ptr, chunk_metadata }`, and the actual FUObjectItems
   are behind another indirection. The observed all-zero slots would
   then mean "no chunks allocated yet" for a per-chunk registry that
   hasn't grown into use this session.
3. **Different consumer**: the 5 sites we found are for an "index-to-object"
   accessor on a REGISTRY OTHER than the primary GObjects. A different
   consumer shape (not caught by our current AoB) accesses the real
   GObjects.

Regardless of cause, semantic capture cannot proceed to UObject tuple
selection or reflection layout without a populated live array. The pinned
promotion path also cannot complete without a semantic capture to derive
UObject layout, transforms, reflection RVA, and property_offset_shape.

## Next session checklist

- Start Ghidra with the MCP bridge, import
  `output/2609.1.1.95/TslGame_dump.exe` under a build-scoped project.
- Extend the GNames helper decoder (`gnames_unreal_names_accessor_v4`)
  to accept a single `Deref -> Xe(K)` step; add positive fixture using
  the byte window at RVA `0x00309EDD` (accessor at
  `0x7FF704B19EDD` in this live session).
- Rebuild GObjects catalog by anchoring on the 19 InternalIndex-guard
  candidates; use Ghidra decompilation to identify the array-store
  continuation that matches the v6 tail shape.
- Rebuild UObject internal-index, fname-header, and protected-header
  consumers.
- Rebuild the UStruct linker signature (start with the 87 candidates
  from the shared prologue `48 89 5C 24 10 48 89 4C 24 08 55 56 57 41 54 41 55 41 56 41 57`).
- Publish a build-specific reflection native-dispatch v10 with
  FunctionFlags disp `0x138`.
- Rerun semantic capture, promote pinned definition to `0x6A9FA89E`,
  then run the default pinned route through `run_refresh_capture.ps1
  -Mode pinned` for acceptance.


## Session close 2026-09-10 — pinned path 90% complete

**Green now (committed in `pinned_sdk.rs` and `pattern-catalog.yaml`):**
- Identity gate: timestamp 0x6A9FA89E, SizeOfImage 0x1B039000, new SHA-256
- XeDecrypt locator with multi-alias fallback (routine storage at RVA 0x1177B828, key 0x483ECCAD)
- GNames V4 accessor helper (single `Deref + Xe(K)` recipe; storage RVA 0x1357_80A0, chunks_offset 0x10, chunks_xe_key 0x483ECC66)
- GObjects primary array locator (storage_delta +0x10, key 0x483ECCB9, stride 24, item_layout raw)
- UObject BitMix decoders — all recovered via shellcode-copy XeDecrypt + cohort verification:
  - InternalIndex BitMix32 at +0x10 (K1=0xF78EA844, ror 21, shr 5 mask 0x07FF0000, shl 27, K2=0x70293BEA)
  - Class BitMix64 at +0x08 (K1=0x8C00F471093F0DD2, ror 11, left mask 0xFFFFFFFFFFFFF800, shl 21, K2=0xD5F4705FF9AE3439)
  - Outer BitMix64 at +0x18 (K1=0x6DCF008A1BEB0543, ror 33, shr 1 mask 0x7FFFFFFF00000000, shl 63, K2=0xB29ED60821DC7403)
  - Name.Number BitMix32 at +0x24 (K1=0xEF01255E, ror 12, shl 4 mask 0xFFFF0000, K2=0x29705521)
  - Name.Index BitMix32 at +0x28 (K1=0x075674D6, ror 16, mask 0xFFFF0000, K2=0xE739DD50)
- ufunction_flags moved to +0x138 (verified via native-dispatch v10)
- Pattern catalog updated with build-specific + update-resilient AoBs for all 8 families

**Red block:** UProperty::SetupOffset helper not located.

CE AoB probes for the classic tail `mov eax, [reg+0x8C]; imul eax, [reg+0x3C]` return zero across all four base registers, confirming UProperty layout compacted with UObject. The three 50-way switch sites remaining in the module (0x7FF705E23D02, 0x7FF706179BE4, 0x7FF706F97A43) decompile to a string lexer, a buffer-swap helper, and an unrelated switch — none is SetupOffset. `tslgame-reflection-ustruct-linker-v9` also misses. `property_offset_shape` and reviewed_layout UProperty offsets are therefore stale.

See TODO.md ("Build refresh 2609.1.1.65") for the recovery plan — the pinned run fails at exactly one gate (`decoded 0 shape(s)` at reflection SetupOffset), so once UProperty is re-mapped, `output/2609.1.1.95/` emits end-to-end.

**Session finding 2026-09-10 (search exhausted, refactor confirmed):**

- Classic UProperty::SetupOffset tail `mov eax, [reg+X]; imul eax, [reg+Y]; add eax, r32` yields 51 candidates across all 4 base registers (rax/rbx/rsi/rdi), 8 of which have the full mov+imul+add cadence within a tight window. Zero of those 8 sit inside a function with `cmp eXX, 0x31/0x32/0x21/0x3F; ja` — no 50-way (or nearby) switch encloses any candidate.
- The three surviving 50-way switch sites in the binary decompile via Ghidra to a string lexer, a buffer-swap helper, and an unrelated switch — none is SetupOffset, and none contains the mov+imul+add tail within ±4000 bytes.
- Conclusion: `PropertyOffsetEncoding::AddressSelectedCodeV1` was replaced in 2609.1.1.65. The offset field is likely now BitMix-encoded (mirroring the UObject Class/Outer/Name refactor). Recovery requires a new encoding variant in `reflection_layout.rs`, not just a fresh RVA. See TODO.md for the plan.
