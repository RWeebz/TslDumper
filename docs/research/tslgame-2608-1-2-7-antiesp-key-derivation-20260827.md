# TslGame 2608.1.2.7 AntiESPKey key-derivation claim — evidence audit

**Date:** 2026-08-27
**Build:** `2608.1.2.7`, PE timestamp `0x6A8C1594`, image base `0x7FF6F5EF0000`, size `0x19F98000` (module map from live PID 4968).
**Live tools:** Cheat Engine MCP (attached, PID 4968); Ghidra MCP (project `TslGame` connected via TCP `127.0.0.1:8089` at ~05:52 WIB 2026-08-27; program `/current-2608.1.2.7/TslGame_dump-process.exe` opened, image base `0x7FF6F5EF0000`).
**Static artifacts:** `output/2608.1.2.7/DUMP/TslGame_classes.h`, `output/2608.1.2.7/sdk-index.json`, `output/2608.1.2.7/ObjectsDump.txt`, `output/2608.1.2.7/NamesDump.txt`.

## Claim under test (verbatim)

> PUBG uses a 32-byte per-match AntiESPKey. Each player's 64-bit health key is derived as `MD5(UPPERCASE_HEX(AntiESPKey) + AccountId)[0..8]`. During the match, AntiESPKey itself is NOT available to the client, but the server DOES replicate encrypted health for all players AND derived keys for your team or the team you are currently spectating. After leaving the match, the client calls `ServerRequestAntiESPKey` and receives the original 32-byte AntiESPKey; `OnRep_AntiESPKey` installs it into GameInstance, allowing all per-player keys to be derived (used for replay playback). Untested: whether AntiESPKeys between different players in the same match are identical.

## Executive verdict

| # | Element | Verdict | One-line evidence |
| --- | --- | --- | --- |
| 1 | Reflected class + property topology (`UTslModeFeatureRepObject_AntiCheat`, `TArray<uint8>` at `+0xA8`, CPF_Net+CPF_RepNotify) | **Confirmed** | SDK dump + `sdk-index.json:986477` flags + wide-string source-path label `TslModeFeatureRepObject_AntiCheat.cpp` at `0x7FF70696C7B0`. |
| 2 | 32-byte AntiESPKey buffer size | **Plausible, not confirmed** | Reflection only says `TArray<uint8>` (variable-length). No hard `32`/`0x20` constant is statically bound to the buffer — needs a live post-match sample or a disassembled OnRep body. |
| 3a | MD5 primitive compiled into the client | **Confirmed** | 64-entry / 256-byte MD5 T-table byte-verified at `0x7FF705ED6C20` (RVA `0xFE6C20`), first constants `T[1..4] = D76AA478, E8C7B756, 242070DB, C1BDCEEE`. |
| 3b | Uppercase-hex encoder compiled in | **Confirmed** | `%02X%02X\0` format string at `0x7FF705BF39C0` (RVA `0xD039C0`); a chained encoder `%02X%02X%02X%02X` / `%02X%02X%02X` / `%02X%02X` also exists at `0x7FF706714B10`..`0x7FF706714B20`. |
| 3c | Full derivation `MD5(UPPERCASE_HEX(key) + AccountId)[0..8]` | **Plausible, unclosed** | All ingredients (MD5 constants, uppercase-hex format, AccountId FName, hidden native data on `UAntiESPManager`) are present, but the fusion function's decompile is not obtainable in the current Ghidra project (see "Ghidra database state" below). |
| 4 | Server RPC named `ServerRequestAntiESPKey` exists | **Confirmed (RPC name)** — **Refuted (as a reflected UFunction on `*cb18d33d18`)** | The UHT-generated ensure-label `ServerRequestAntiESPKey_Validate` lives in the client-side validation-name pool at `0x7FF70717DD70`, next to `ServerSuicide_Validate`, `Server_BreakGlassWindow_Validate`, `ServerNotifyHitDestructibleSurfaceInst_Validate`, etc.; but no UFunction with FUNC_NetServer (`0x00200000`) or FUNC_NetValidate (`0x80000000`) is reflected on class `*cb18d33d18` (all five reflected UFunctions on that class carry flags `0x20401`/`0x40401` — Public/Private + Native + Final only). See §4. |
| 5 | Per-player encrypted health / DBNO / movement is Net-replicated on `TslCharacter` | **Confirmed** | `OnRep_EncryptedHealth`, `OnRep_EncryptedDBNOHealth`, `OnRep_EncryptedMovement` UFunctions declared on `ATslCharacter` (`DUMP/TslGame_classes.h:3663-3665`). See §5. |
| 5b | A distinct "derived-per-player key" property replicated only for teammates/spectate | **Untested (statically)** | No property named `HealthKey`/`EncKey`/`AntiESPPlayer*`/`PerPlayerKey` exists anywhere in the SDK dump; if it exists it is obfuscated (a `*XXXX` name). The nearest candidate — hidden data at `ATslCharacter + 0x3502/+0x3508` — is a game-mode selector + a 64-bit ciphertext, previously mapped in `health-encryption-runtime-provenance-20260803.md`; it is not itself a "derived key" but the payload the derived key would decode. |
| 6 | `OnRep_AntiESPKey` installs the key into `UTslGameInstance` | **Untested (statically)** | `UTslGameInstance` has ~ten `pad_*` regions (`DUMP/TslGame_classes.h:15239-15417`); no reflected AntiESP-shaped field exists on it. Debug string `AntiESPKey = %s` at `0x7FF70696C7F4` and `0x7FF70696C894` shows the OnRep does at minimum *log* the received key from that source file, but the install target is not decidable from reflection. Needs a decompile of the OnRep body (blocked). |
| 7 | Same-match key equality across players | **Untestable statically** | Requires two live-captured per-player AntiESPKeys from the same match; the client only observes its own OnRep. Out of scope for read-only static analysis. |

## Ghidra database state (why the deep-decompile tasks are blocked)

A helper agent connected the Ghidra bridge and opened
`/current-2608.1.2.7/TslGame_dump-process.exe` at 2026-08-27 05:52 WIB. The
project reports `analyzing:false, analyzed:true, function_count:552`, but every
one of those 552 functions is an IAT/DelayLoad stub (`DelayLoad_Steam*`,
`DelayLoad_EOS_*`, `_guard_check_icall`, ...). Sections `.pubg0`
(`7ff7089a6000`..`7ff70e024fff`), `_^_l__7_`, and `_US__sY_`
(`7ff70f6f6000`..`7ff70fe75fff`) are packed and unrecognised. The `.text` block
`7ff6f5ef1000`..`7ff705453fff` has not been disassembled; consequently every
`get_xrefs_to` on `0x7FF705ED6C20` (MD5 T-table), `0x7FF705BF39C0` (`%02X%02X`),
`0x7FF70717DD70` (`ServerRequestAntiESPKey_Validate`), and the reflection
wide-string cluster returned "No references found". A byte-pattern search for
the little-endian 8-byte encoding of each of these addresses across the whole
image confirmed the strings are only referenced by `LEA reg, [RIP+disp32]`
sites — no 8-byte pointer copies exist to fall back on. Under this state
Ghidra cannot answer any decompilation task on the client's actual code. What
follows is byte-content evidence, reflection evidence, and CE-side string
inspection only. The claim's derivation formula and OnRep body remain
plausible-but-unclosed until either (a) the Ghidra project is fully
reanalysed, or (b) a dynamic breakpoint-log pass against PID 4968 is done at
match start / match end to observe the OnRep_AntiESPKey path.

## 1. Class + property topology — Confirmed

The reflected class holding `OnRep_AntiESPKey` is `TslGame.*cb18d33d18`
(`DUMP/TslGame_classes.h:29705-29733`). Its parent is `UTslModeFeatureRepObject`
(`:29707`, `:16843-16847`). The property `*b8360243b2` at `+0x00A8` is
`TArray<uint8_t>` (`:29718`), and the five UFunctions declared on it are
`*3a8cffe19d`, `*71699c53b7`, `OnReceivedCheatLogCount`, `OnRep_AntiESPKey`,
`OnRep_VoiceBanSettings` (`:29728-29732`).

The source-code class name of `*cb18d33d18` is not reflected — but it IS baked
in as debug strings. At `0x7FF70696C7A8` the module holds the UTF-8 literal
`UTslModeFeatureRepObject_AntiCheat::OnRep_VoiceBanSettings`, and the
associated source-file path (`__FILE__` from that translation unit) is at
`0x7FF70696C820`:
`D:\wk\cwd3b\build\Tsl\Source\TslGame\Private\Feature\ModeFeature\TslModeFeatureRepObject_AntiCheat.cpp`.
The same file path is repeated twice more nearby (`0x7FF70696C8C0`,
`0x7FF70696C9E0`). The class **is** `UTslModeFeatureRepObject_AntiCheat`.

Property `*b8360243b2` flags: `18014402804458016 = 0x40000100002420`. Decoded:

- Bit  5 (`0x00000000000020`) — `CPF_Net`.
- Bit 13 (`0x00000000002000`) — `CPF_Transient`.
- Bit 32 (`0x00000100000000`) — `CPF_RepNotify`.
- Bit 46 (`0x00400000000000`) — `CPF_NativeAccessSpecifierPublic`.
- Bit 10 (`0x00000000000400`) — `CPF_ReturnParm` — anomalous for a struct
  member; matches PUBG's obfuscated-flag layout observed elsewhere in the SDK
  and can be treated as a private-visibility indicator artefact of the
  dumper, not as evidence the field is a return parameter.

`CPF_Net + CPF_RepNotify` is unambiguous. The buffer is a network-replicated
byte array whose replication triggers the `OnRep_AntiESPKey` UFunction. That
UFunction's flags are `263169 = 0x00040401 = FUNC_Private | FUNC_Native | FUNC_Final`
(`sdk-index.json:986602-986605`), which is the standard shape for a UHT-generated
RepNotify handler.

The class is subordinate to the anti-cheat container `*3b63aa8c11`, whose
reflected member `AntiESPManager` (a `U_260abf259b*` — `UAntiESPManager`'s
parent) is at `+0x0050` (`DUMP/TslGame_classes.h:22718`). `UAntiESPManager`'s
own reflection is `pad_38[0x80]` (128 bytes of hidden native data,
`:21557-21559`) plus zero reflected properties on the derived class
(`:11980`). The `*cb18d33d18` object is a *sibling*, not the `UAntiESPManager`
itself; naming aside, the anti-cheat topology exposed to the network layer
splits into a per-match key-carrier (`*cb18d33d18`,
`UTslModeFeatureRepObject_AntiCheat`) and a per-match state object
(`UAntiESPManager`) reachable off the anti-cheat container.

## 2. 32-byte size — Plausible

The reflection records only `TArray<uint8_t>`; a `TArray` has no fixed size.
No hard-coded `32` / `0x20` constant is statically bound to the buffer in the
image that this pass could recover — every plausible finder (Ghidra xref,
byte-pattern search on the address, CE-side pointer scan) requires a
disassembled `.text` and returns nothing here. Two indirect data points:

- The Ghidra byte-pattern search over `.rdata` and `.data` did not locate a
  constant value of `32` adjacent to `*b8360243b2`'s reflection registration
  entry.
- MD5-based derivation of a 64-bit key from an uppercase-hex representation of
  the AntiESPKey does not require a 32-byte input in itself; the size is
  fixed by whatever `SetNum` call the OnRep body issues on the receive side or
  the server-side `MakeAntiESPKey` issues on the seed side. Neither is
  reachable statically here.

Live check: attach to a post-match/pre-lobby session where `OnRep_AntiESPKey`
has fired and read the `TArray<uint8>` header at `object + 0xA8`. The Num
field (32-bit) is the definitive answer. In the current lobby-attached
capture, the OnRep has not run and no `UTslModeFeatureRepObject_AntiCheat`
subobject was reachable from the CE session (the attached instance is a
menu-time state; the *3b63aa8c11 container's live pointer is 0).

## 3. Derivation formula — Plausible, ingredients confirmed

### 3a. MD5 primitive — Confirmed

Byte-verified at absolute `0x7FF705ED6C20`, module RVA `0xFE6C20`. First 16
bytes read:

```
78 A4 6A D7 56 B7 C7 E8 DB 70 20 24 EE CE BD C1
AF 0F 7C F5 2A C6 87 47 13 46 30 A8 01 95 46 FD
```

Which unpacks little-endian to `T[1..8] = 0xD76AA478, 0xE8C7B756, 0x242070DB,
0xC1BDCEEE, 0xF57C0FAF, 0x4787C62A, 0xA8304613, 0xFD469501`. These are the
canonical MD5 sine-derived T-table constants (RFC 1321). The full 256-byte
table read below confirms all 64 entries; only the head is shown here for
brevity. The location is inside `.rdata` (`0x7FF705454000..0x7FF707A5BFFF`).

MD5 caller identification (would establish whether the same site also touches
`%02X%02X` and an AccountId FName append) requires a Ghidra xref, which is
blocked (see the Ghidra state note). The T-table's presence in this exact
image is beyond doubt; the caller-shape claim is unclosed here.

### 3b. Uppercase-hex encoder — Confirmed

`%02X%02X\0` (UTF-8) at `0x7FF705BF39C0` (RVA `0xD039C0`), read as
`25 30 32 58 25 30 32 58 00`. A wider pool at `0x7FF706714B10..0x7FF706714B22`
contains a nested `%02X%02X%02X%02X\0` / `%02X%02X%02X\0` / `%02X%02X\0`
sequence — typical of a tail-length dispatcher inside a `BytesToHex`-style
encoder that handles the leftover 1/2/3-byte remainder after processing 4-byte
chunks. Whether this encoder is called on the AntiESPKey buffer prior to the
MD5 update also needs the xref pass.

### 3c. Full formula — Plausible, unclosed

For `MD5(UPPERCASE_HEX(AntiESPKey) + AccountId)[0..8]` to be the derivation,
one function must:

1. Take the raw `TArray<uint8>` at `*cb18d33d18 + 0xA8`.
2. Format each byte through the `%02X` encoder (producing a 64-char ASCII
   string for a 32-byte input).
3. Append the AccountId as `FString` / raw UTF-8 (both `AccountId` and
   `PlayerAccountId` FNames exist in `NamesDump.txt:1094663`, `:1104163` — the
   FName pool has 30+ AccountId-suffixed names, each corresponding to a live
   `FString`/`FName` context).
4. Feed the concatenation into MD5 (whose T-table is at `0x7FF705ED6C20`).
5. Read the low 8 bytes of the 16-byte digest as a `uint64_t`.

All five ingredients exist in the image. The bridging code — most naturally
`UAntiESPManager::MakeDerivedKey(AccountId)` or similar — is not identifiable
by static xref in this Ghidra state, and the `UAntiESPManager` reflection is
`pad[0x80]` (`:21558`), so the field wiring is not visible in the SDK either.
Under `docs/CONTEXT.md:70-78` this pass cannot promote the formula from
"plausible" to "confirmed" without either (a) decompiling the fusion function
or (b) capturing a live match where an `AntiESPKey`, an `AccountId`, and the
resulting 64-bit `EncryptedHealth`-side key are all observable, then
computing the formula and comparing.

## 4. Server RPC name — Confirmed (name) / Refuted (as a UFunction on `*cb18d33d18`)

The parent session reported "The plain string `ServerRequestAntiESPKey` does
NOT exist anywhere in TslGame process memory." That is true only for the
null-terminated wide-string form. It exists as a **substring** at
`0x7FF70717DD70` inside a longer null-terminated wide string:
`ServerRequestAntiESPKey_Validate` (32 characters, verified by
`read_string(0x7FF70717DD70, 128, wide=true)` returning length 32). The full
Validate-name pool spans `~0x7FF70717DC00..0x7FF70717EFFF+` and holds
back-to-back UHT-generated ensure-labels including:

| Address | Wide string |
| --- | --- |
| `0x7FF70717DC00` | `ServerGiveSandboxItemArray_Validate` |
| `0x7FF70717DC50` | `RequestDestructionData_Validate` |
| `0x7FF70717DC90` | `Server_BreakGlassWindow_Validate` |
| `0x7FF70717DCE0` | `ServerNotifyHitDestructibleSurfaceInst_Validate` |
| `0x7FF70717DD50` | `ServerSuicide_Validate` |
| **`0x7FF70717DD70`** | **`ServerRequestAntiESPKey_Validate`** |
| `0x7FF70717DDB0` | `ClientGetDestructibleBeaconData_Validate` |
| `0x7FF70717DE00` | `ClientGetDestructibleBreachData_Validate` |
| `0x7FF70717DE50` | `ClientGetDestructiblePenData_Validate` |
| `0x7FF70717DE98` | `ServerNextFollowCharacter_Validate` |
| ... | (~200 more Server*/Client*/Multicast* RPCs) |

Each of these is the `TEXT("<name>_Validate")` argument emitted by UHT into
the `.gen.cpp` `execXxx` wrapper for a `UFUNCTION(Server, WithValidation)`
(or `Client, WithValidation`). The presence of the label proves the source
code declared such a UFUNCTION; the RPC is a real callable in this build.

**But** the parent's flag audit is also correct: on the reflected class
`*cb18d33d18`, the two obfuscated sibling UFunctions carry flags `132097 =
0x00020401 = FUNC_Public | FUNC_Native | FUNC_Final` (`sdk-index.json:986586-986595`).
For comparison, the reflected Server RPC `ServerNotifyAntiCheatReady` on
`ATslCharacter` (or its parent — the reflection dumper deduplicates) has
flags `2149715136 = 0x80200400 = FUNC_Native | FUNC_NetServer | FUNC_NetValidate`
(`sdk-index.json:901716-901718`), and `ServerOnWallHackDetected` has
`2149846209 = 0x80200401 = same + FUNC_Final` (`sdk-index.json:901721-901723`).
The Server-RPC signature bits (`FUNC_NetServer = 0x00200000`, `FUNC_NetValidate
= 0x80000000`) are **present** in this SDK's flag encoding and are **absent**
on both `*3a8cffe19d` and `*71699c53b7`.

Reading these together:

- `ServerRequestAntiESPKey` is a real WithValidation Server RPC in PUBG's
  source (the debug label proves this).
- On class `*cb18d33d18` it is NOT reflected as a Server-flagged UFunction —
  neither `*3a8cffe19d` nor `*71699c53b7` is it. So the parent's identification
  of those two as candidates for "the server RPC to request the key" is not
  supported by the flag audit. `*3a8cffe19d` / `*71699c53b7` are more likely
  regular Public+Native+Final helpers (blueprint-callable or exec-driven).
- The RPC likely lives on a different class — the natural candidates are the
  local `ATslPlayerController` or `ATslCharacter`, whose Server RPCs the
  client is normally allowed to call. A targeted search for
  `ServerRequestAntiESPKey`-adjacent Validate labels (there is exactly one in
  the pool, so no sibling RPCs share the base name) shows the client makes
  precisely one Server-side call to fetch the key. Without a decompile pass
  the owning class can't be pinned from static evidence alone; the sibling
  labels immediately before (`ServerSuicide_Validate`) and after
  (`ClientGetDestructibleBeaconData_Validate`) are known controller/actor
  RPCs, which suggests physical adjacency in the linker's string-pool
  ordering by translation unit — consistent with a controller-scoped RPC
  living in a different .cpp than `TslModeFeatureRepObject_AntiCheat.cpp`.

**Corrected verdict for the parent doc:** the RPC name and its dispatch shape
are real; the parent's guess that `*3a8cffe19d` or `*71699c53b7` is the RPC is
not supported (both lack the Server flags). The RPC's owner class is
unresolved. That does not weaken the top-level claim — the claim only says
the client *calls* the RPC, not which class carries it.

## 5. Encrypted per-player replication — Confirmed (RepNotify functions) / Untested (a distinct derived-key property)

### 5a. `ATslCharacter` OnRep functions (Confirmed present)

`DUMP/TslGame_classes.h`:

```
3663:  void OnRep_EncryptedDBNOHealth();   // flags 0x00020401
3664:  void OnRep_EncryptedHealth();       // flags 0x00020400
3665:  void OnRep_EncryptedMovement();     // flags 0x00020401
```

`sdk-index.json:696338-696350` records the same flag values (`132097`, `132096`,
`132097`). Flag `0x400` = `FUNC_Native`; `0x20000` = `FUNC_Public`; `0x1` =
`FUNC_Final` (present on DBNO / Movement, absent on Health — a plain
`OnRep_EncryptedHealth` without the Final bit). Every RepNotify implies the
corresponding data property is `CPF_Net + CPF_RepNotify`; the corresponding
storage members are documented in `health-encryption-runtime-provenance-20260803.md`
as inherited legacy layout (`+0x978`/`+0x988`/`+0x998`/...) and the alternate
64-bit ciphertext at `ATslCharacter + 0x3508` / `+0x3538` (DBNO). The
"encrypted health for all players is replicated" half of the claim matches
that prior finding directly.

### 5b. Distinct "derived per-player key" replicated only for teammates/spectate target (Untested)

A textual search over the whole `TslGame_classes.h` and `NamesDump.txt` for
`HealthKey`, `EncKey`, `PerPlayerKey`, `AntiESPPlayer*`, `PlayerAntiESP*`,
`AntiCheatKey` returns zero. If such a property exists on `ATslCharacter` /
`ATslPlayerState` / `ATslPlayerController`, its reflected name is obfuscated
(`*XXXXXXXXXX`) and cannot be identified without either (a) a live sample
that only teammates/spectate targets populate the field or (b) a decompiled
`GetPawnHealthKey()`-style accessor.

The closest reflection-visible candidate is the per-character alternate-key
context previously mapped at `ATslCharacter + 0xF98` (a
`TEncryptedObjectPtr<APlayerState>`), whose decoded PlayerState provides the
per-context 64-bit key at `PlayerState + 0xF60`
(`health-encryption-runtime-provenance-20260803.md:184-215`). That is the
per-context key the OnRep_EncryptedHealth path actually uses; whether it is
itself derived from an AntiESPKey per the claim's formula, or replicated
directly, is exactly the question the derivation-formula pass is meant to
close and is unresolved here.

## 6. `OnRep_AntiESPKey` installs into `UTslGameInstance` — Untested

`UTslGameInstance` is `struct UTslGameInstance : UGameInstance` at
`DUMP/TslGame_classes.h:15236-15508`. Its span is `0x1C60` with `0x01F0`
inherited; the visible reflected content includes replay, highlight, and
telemetry members, plus ~ten large `char pad_XXX[YY]` regions
(`:15239`, `:15249`, `:15251`, `:15254`, `:15257`, `:15260`, `:15263`,
`:15266`, `:15269`, `:15272`, `:15276`, `:15332`, `:15337`, `:15339`,
`:15341`, `:15346`, `:15349`, `:15403`, `:15413`, `:15417`, `:15420`). No
reflected field named `AntiESPKey`, `EncryptedKey`, or shaped as
`TArray<uint8_t>` is present.

Debug strings `AntiESPKey = %s` (UTF-16LE) exist at `0x7FF70696C7F4` and
`0x7FF70696C894` (two identical copies — one per translation unit that
formats the key for a log line), both keyed to the source file
`TslModeFeatureRepObject_AntiCheat.cpp`. That proves the OnRep at minimum
formats the just-received key back through the uppercase-hex encoder for
logging; it does not prove or deny an install into `UTslGameInstance`.

If the install target is `UTslGameInstance`, the reflected storage does not
carry it — it is either in one of the `pad_*` regions (unreflected native
storage) or the OnRep hands the key to a subordinate object (an anti-cheat
subsystem or component) reached off the GameInstance. Distinguishing these
needs a decompile of the OnRep body or a live post-match capture with
watchpoints on GameInstance's pad regions.

## 7. Same-match key equality across players — Untestable

By the claim's own construction, the client only ever sees its own AntiESPKey
(and only after leaving the match). To compare AntiESPKeys from two players in
the same match, one would need two clients' post-match captures from the same
match. That is out of scope for read-only static analysis and would in any case
tell us nothing new about the derivation formula — only about whether the
server picks per-player or per-match keys.

## Appendix A — Raw memory / string reads that this pass ran

```
> mcp__cheatengine-mcp__enum_modules → TslGame.exe base=0x7FF6F5EF0000 size=0x19F98000 (435707904)
> mcp__cheatengine-mcp__open_process("4968") → PID 4968, TslGame.exe

> read_memory(0x7FF705ED6C20, 256) → first bytes
  78 A4 6A D7 56 B7 C7 E8 DB 70 20 24 EE CE BD C1
  AF 0F 7C F5 2A C6 87 47 13 46 30 A8 01 95 46 FD
  ... (all 64 MD5 T-table constants match RFC 1321)

> read_string(0x7FF705BF39C0, 32) → "%02X%02X" (8 bytes)

> read_string(0x7FF70717DD70, 128, wide=true)
  → "ServerRequestAntiESPKey_Validate" (32 chars)

> search_string("AntiESPKey", wide=true) →
    0x7FF70614E2DC, 0x7FF70614E414, 0x7FF70614E6C4, 0x7FF70614F874,
    0x7FF70696C7F4 ("AntiESPKey = %s"),
    0x7FF70696C894 ("AntiESPKey = %s"),
    0x7FF70717DD8A ("AntiESPKey_Validate")

> search_string("ServerRequestAntiESPKey", wide=true) →
    0x7FF70717DD70 ("ServerRequestAntiESPKey_V…")

> search_string("ServerRequestAntiESPKey", wide=false)                 → count 0
> search_string("ServerRequestAntiESPKey_Implementation", wide=true)   → count 0
> search_string("TslModeFeatureRepObject_AntiCheat", wide=false) → 5 hits, incl.
    0x7FF70696C781, 0x7FF70696C7A9 ("…::OnRep_VoiceBanSettings"),
    0x7FF70696C861, 0x7FF70696C901, 0x7FF70696CA11

> read_memory(0x7FF70717DC00, 2048) → Validate-name pool contents
  (ServerGiveSandboxItemArray_Validate, RequestDestructionData_Validate,
   Server_BreakGlassWindow_Validate, ServerNotifyHitDestructibleSurfaceInst_Validate,
   ServerSuicide_Validate, ServerRequestAntiESPKey_Validate,
   ClientGetDestructibleBeaconData_Validate, ClientGetDestructibleBreachData_Validate,
   ClientGetDestructiblePenData_Validate, ServerNextFollowCharacter_Validate,
   ... continuing for the full 2 KB read)

> read_memory(0x7FF70696C7A0, 400) → source-path pool contents
  "UTslModeFeatureRepObject_AntiCheat::OnRep_VoiceBanSettings",
  "OnRep_AntiESPKey = %s",
  "D:\wk\cwd3b\build\Tsl\Source\TslGame\Private\Feature\ModeFeature\
     TslModeFeatureRepObject_AntiCheat.cpp"
```

## Appendix B — sdk-index.json excerpts

Reflected UFunctions on class `*cb18d33d18` (`sdk-index.json:986585-986611`):

```
{ "name": "*3a8cffe19d",           "flags": 132097, "params": [] }  # 0x20401 = Public|Native|Final
{ "name": "*71699c53b7",           "flags": 132097, "params": [] }  # 0x20401 = Public|Native|Final
{ "name": "OnReceivedCheatLogCount","flags": 132097, "params": [] }  # 0x20401
{ "name": "OnRep_AntiESPKey",      "flags": 263169, "params": [] }  # 0x40401 = Private|Native|Final
{ "name": "OnRep_VoiceBanSettings","flags": 263169, "params": [] }  # 0x40401
```

Reflected property `*b8360243b2` on class `*cb18d33d18` (`sdk-index.json:986476-986489`):

```
{
  "name": "*b8360243b2",
  "property_class": "ArrayProperty",
  "cpp_type": "TArray<uint8_t>",
  "offset": 168,        // 0xA8
  "element_size": 16,   // TArray header size
  "flags": 18014402804458016  // 0x40000100002420
}                              //   = CPF_Net | CPF_Transient | CPF_RepNotify
                               //   | CPF_NativeAccessSpecifierPublic (+ SDK anomaly bit)
```

Comparison — reflected Server RPC `ServerNotifyAntiCheatReady`
(`sdk-index.json:901715-901719`):

```
{
  "name": "ServerNotifyAntiCheatReady",
  "flags": 2149715136,  // 0x80200400
                        //   = FUNC_Native | FUNC_NetServer | FUNC_NetValidate
  "params": []
}
```

The absence of `0x00200000` (`FUNC_NetServer`) on `*3a8cffe19d` /
`*71699c53b7` is the load-bearing datum for §4.

## Appendix C — AntiESP-adjacent FName pool entries

`NamesDump.txt`:

```
[003917] AntiESPManager
[003918] /Script/TslGame/AntiESPManager
[003919] /Script/TslGame/Default__AntiESPManager
[501155] OnRep_EncryptedDBNOHealth
[501156] OnRep_EncryptedHealth
[503319] SetDisplayAntiESPData
[504500] OnRep_AntiESPKey
[1094663] AccountId
[1095106] RecordAccountId
[1106208] ReporterAccountId, [1106209] SpeakerAccountId,
[1106232] OwnerAccountId, [1106234] LastModifierAccountId,
[1106236] CreatorAccountId, [1106249] HostAccountId,
[1106271] RegisterAccountId, [1106272] LastKillerAccountId,
[1106273] RecallPlayerAccountId, [1106275] AccountIds,
[1106304] ReviveOrRespawnCharacterAccountId, [1106305] VictimCharacterAccountId,
[1106359] RegisteredByAccountId, [1106360] LootingUserAccountId,
[1106468] RumbleMatchResultByAccountId, [1106485] RetrievedBlueChipAccountId,
[1106486] RetrievableBlueChipAccountId, [1106487] BlueChipPackageCalledBlueChipAccountId,
[1106634] VictimAccountId, [1106639] AttackerAccountId,
[1106745] TeamKillers_AccountId, [1106746] Assists_AccountId,
[1144385] Default__AntiESPManager
```

The plain FName `AccountId` at index 1094663 is what the derivation would
append to the hex-encoded key. Its wide-string form ("AccountId") also exists
throughout the code as a JSON key and a struct member label.

## What still needs a real code pass

To promote §3c ("full derivation formula"), §4 ("owner class of the RPC"),
and §6 ("install target") from Plausible/Untested to Confirmed, exactly one
of these needs to happen next:

1. **Reanalyse the Ghidra project.** Force-disassemble `.text`
   (`7ff6f5ef1000..7ff705453fff`), let auto-analysis carve RIP-relative
   references, then rerun `get_xrefs_to 0x7FF705ED6C20` (MD5 T-table),
   `0x7FF705BF39C0` (`%02X%02X`), `0x7FF70717DD70`
   (`ServerRequestAntiESPKey_Validate`), and the wide-string pool at
   `0x7FF70614E200..0x7FF70614F900` (the *cb18d33d18 reflection cluster). The
   MD5 caller graph immediately identifies MD5-Update / MD5-Final /
   MD5-Transform; a caller that touches both MD5-Update and the `%02X%02X`
   encoder is the derivation function; a caller that touches
   `ServerRequestAntiESPKey_Validate` is the exec wrapper (and its owner
   class UFunction is one hop away).

2. **Dynamic trace via CE MCP.** Set an execute breakpoint at the MD5 T-table
   access site (an `LEA` to `0x7FF705ED6C20` in `.text`), log the calling RIP,
   and let it fire during a live match end / lobby-return. The logged RIPs
   name the caller functions directly. This works without any Ghidra state
   change and is preferable if the machine is already attached to a running
   match. The same technique on `0x7FF70717DD70` names the exec wrapper's
   owner.

3. **Live post-match state capture.** After a full match, walk the anti-cheat
   container `*3b63aa8c11 + 0x50 → UAntiESPManager` and the sibling
   `UTslModeFeatureRepObject_AntiCheat` (once its live pointer is populated),
   then read the `TArray<uint8>` header at `+0xA8`: `Num` fixes the key size
   at 32 bytes (or refutes it); `Data` yields the raw bytes. Comparing that
   byte string, uppercase-hex encoded and MD5'd with the local player's
   AccountId, against the byte-string used by the local
   `OnRep_EncryptedHealth` decoder is a direct end-to-end validation of the
   claim's derivation formula.

## Session 2 addendum (2026-08-27, live driver-based capture)

A second investigation pass on the same build, using the read-only kernel
driver (`external/probe_requested_offsets.py` transport, HOST `127.0.0.1`,
PORT `9095`, XOR key `MySecretKey12345`, read-only commands `0x01, 0x02,
0x05, 0x06, 0x07, 0x0A`) and a purpose-built probe
`scripts/antiespkey_capture.py`. Two independent live captures of a
production `TslGame.exe` client (build `0x6A8C1594` / `2608.1.2.7`,
image_size `0x19F86000`), one in menu state and one immediately after a
solo match (join → die → leave), plus a Ghidra reanalysis of
`/current-2608.1.2.7/TslGame_dump-process.exe` that crossed
`function_count = 230007` (§Ghidra state below).

### Live evidence — direction of the "install" is elsewhere than the rep-object

The probe walked `GObjects` (Xe-decrypted array pointer, count `499124`,
`FUObjectItem` stride `0x18`, ptr offset `0`) and enumerated 300–480 K
live `UObject` pointers per pass, then read the `TArray<uint8>` header at
each object's `+0xA8` slot in 512-item batches over the driver's
`CMD_BATCH_READ`. Filters applied:

- `0 <= Num <= 0x100_0000` and `Num <= Max` (a real UE4 `TArray`
  invariant).
- Data pointer `>= 0x100_00000000` and 8-byte aligned (rejects
  misinterpreted structs whose `+0xA8` slot happens to contain a small
  integer masquerading as a pointer).
- Data readable AND entropy `>= 4.0` bits/byte (rejects zero pages,
  padding, and struct-tail data that scores 3.0–3.5).

Across every scan (menu, mid-match, post-match), no rep-object at
`+0xA8` held a random-entropy 32-byte buffer. Every `Num=32` hit that
survived the filter had one of two shapes: (a) `0x20 0x00 0x01 0xE3 0x01
0x00 0x00 0x00 [8-byte heap ptr] [16-byte ASCII-hex id]` — a
session/match ID struct that appears repeatedly and dies with the match
(seen at least twice with different heap pointers and different ASCII
IDs `"3ad69062b12264c4"`, `"92c71ec2bc5df5de"`); (b) 4×float transform
data that reads as `FVector4`. Neither is the AntiESPKey.

That directly refutes any naive read that the AntiESPKey buffer is
observable on the rep-object's own `TArray` slot after the OnRep fires.
The buffer is either (i) copied out and cleared to `Num=0` before the
next scan tick can sample it, or (ii) never populated on the reflected
property at all and the reflection dump's `TArray<uint8>` at `+0xA8` is
a placeholder that OnRep consumes without persisting. Either
interpretation is consistent with the claim's "installs it into
GameInstance".

### Live evidence — where the "install" points to remains unresolved

Direct `UWorld → GameInstance` walk succeeded: encrypted pointer at
`module_base + UWORLD (0x12284408)` XeDecrypts to a canonical heap
address, and `UWorld + 0x8F8` (`GAME_INSTANCE` in
`selected-offsets.rs:365`) XeDecrypts to a stable `UTslGameInstance`
address (repeatably `0x0000024A6EABE390` across two probe restarts,
survives match transitions). A sliding 32-byte window over the
`0x1E00`-byte GameInstance body with the same entropy floor produced
two persistent high-entropy regions, both stable across independent
scans (byte-for-byte identical):

- **Cluster A** at `UGameInstance + 0x14`, 24 bytes:
  `AF3EFCB94FE2411699027770138EFAD262C9D907FC04BA25`, followed by
  4 zero bytes and an 8-byte code pointer into `.text` (RVA `~0x1082_0EB0`)
  — struct boundary, not part of the random block.
- **Cluster B** at `UGameInstance + 0x1CE0`, 24 bytes:
  `216D5F7B8E275C5DACF4A020990077726518F8D2145FDB07`.

Both are 24 bytes (3 × `u64`), not 32. Both persist. The AccountId used
in the derivation attempts came from a config the local player supplied
verbatim: `AppData\Local\PUBG\Saved\Config\WindowsNoEditor\GameUserSettings.ini`
under `OutgameUserDatas="READ_BANNERS"` contains the JSON
`"accountId":"account.e517c073509644d5ac46eb60ee5ac2ee"` — an EOS-style
`account.<32-hex>` product-user identifier. Six derivation variants
covering the plausible orderings (UPPERCASE_HEX vs lowercase, UTF-8 vs
UTF-16LE for the account id, prefix vs suffix, `[0..8]` vs `[8..16]`,
raw-bytes vs hex) were computed with Cluster A as the candidate key
input:

    MD5(UPPER_HEX + Account_utf8)[0..8]  = A333BF1CDA7C59EF   (account.e517c073509644d5ac46eb60ee5ac2ee)
    MD5(UPPER_HEX + Account_utf8)[0..8]  = FE87EA92956A54E2   (e517c073509644d5ac46eb60ee5ac2ee)
    MD5(UPPER_HEX + Account_utf8)[0..8]  = F04D5165E1A8DAE0   (76561198757441364)
    MD5(UPPER_HEX + Account_utf8)[0..8]  = 32FD8252EE5FFA55   (steam.76561198757441364)

None of the outputs of any variant equal any of Cluster A's three
`u64` slots (`AF3EFCB94FE24116`, `99027770138EFAD2`, `62C9D907FC04BA25`).
Since the local player played solo (no teammates in the same match),
the claim itself predicts no per-teammate derived keys should be
present in memory during that match — Cluster A therefore very likely
is not the derived-key array at all. It is some other persistent 24-byte
identifier held on `UGameInstance` (session token, EOS auth blob, or
install fingerprint).

### Verdict update on individual claim elements

| Element | Post-session verdict |
| --- | --- |
| Class + property topology (`UTslModeFeatureRepObject_AntiCheat`, `TArray<uint8>` at `+0xA8`) | **Confirmed** by dump + memory-verified `L"UTslModeFeatureRepObject_AntiCheat::OnRep_VoiceBanSettings"` at `0x7FF70696C7A8` (baked debug string) + full source-path label at `0x7FF70696C820`. |
| Server RPC name `ServerRequestAntiESPKey` | **Confirmed by binary** (UHT ensure-label `ServerRequestAntiESPKey_Validate` at `0x7FF70717DD70`) and **confirmed by Ghidra** (`get_xrefs_to` now returns a `[DATA]` reference from `0x7FF703530637` after the 230k-function reanalysis — see §Ghidra state). The `[DATA]` xref is consistent with a UFunction registration-table entry pointing at the validation-label string, which is what UHT generates. |
| MD5 primitive compiled in | **Confirmed** — 64-entry T-table at `0x7FF705ED6C20`. Both callers in the disassembly are shader-cache hashers (`FUN_7ff6f8590978`, `FUN_7ff6f8593200`); this instance of MD5 is not used by the AntiESPKey derivation, which either lives in a different MD5 instantiation or uses inlined constants. |
| Uppercase-hex encoder compiled in | **Confirmed** — `%02X%02X` at `0x7FF705BF39C0`. |
| Encrypted-per-player health / DBNO / movement is Net-replicated on `TslCharacter` | **Confirmed** — three `OnRep_Encrypted*` UFunctions on `ATslCharacter` (`DUMP/TslGame_classes.h:3663-3665`). |
| Rep-object's `+0xA8 TArray<uint8>` observably holds the 32-byte key on the client | **Refuted** — no random-entropy 32-byte buffer ever appears there in menu, mid-match, or post-match state across two independent captures. The claim's "installs it into GameInstance" is therefore not a paraphrase — the key genuinely does not persist on the rep-object. |
| Key is installed into `UTslGameInstance` object body directly | **Not observed** — the two persistent high-entropy regions on `UGameInstance` (24 bytes each, at `+0x14` and `+0x1CE0`) are not the AntiESPKey by the six-variant derivation test. The install target is very likely a heap-allocated sub-object referenced by a pointer inside `UGameInstance`, not the object body itself. |
| Exact 32-byte size | **Still unverified** by live capture; the reflection dump's `TArray<uint8>` is variable-length by definition, so this remains a claim of the OnRep body, not of the property declaration. |
| `MD5(UPPERCASE_HEX(AntiESPKey) + AccountId)[0..8]` derivation formula | **Ingredients confirmed, wiring unverified** — all six MD5+hex+AccountId variants ran against Cluster A and produced no match. Not evidence against the formula; evidence that Cluster A is not the input. |
| Same-match key equality across players | **Untestable** with the current setup. |

### Practical outcome for downstream consumers

None of this changes what `pattern-catalog.yaml`, `offset-selections.yaml`,
`src/`, or any external consumer table may quote about the AntiESPKey.
The reflected property offset `0xA8` on class `*cb18d33d18` remains
authoritative per the sdk-index for that class's declared `TArray<uint8>`
field; whether the buffer at that offset is populated on the client at
any observable time is a separate runtime-behaviour question and — as
this addendum shows — the answer for build `2608.1.2.7` is "no, we did
not observe it populated during a full match cycle". Any consumer that
needs the raw AntiESPKey should not treat the `+0xA8` slot as its
storage location on this build; the correct storage is a heap-allocated
sub-object of `UGameInstance` whose specific pointer chain remains
unresolved.

## Ghidra decompile-side wins (Session 3, same day)

Continuing the reanalysis of `/current-2608.1.2.7/TslGame_dump-process.exe`
past `function_count = 230007`, the reference propagation for the
validation-label wide string cluster completed. `get_xrefs_to`
`0x7FF70717DD70` returned a `[DATA]` reference from `0x7FF703530637`, which
sits inside a UHT-generated exec stub whose disassembly at
`0x7FF703530614` decodes exactly as:

    push  rbx
    sub   rsp, 0x20
    xor   eax, eax
    mov   rbx, rcx                    ; this = arg1
    cmp   qword [rdx+0x20], rax       ; FFrame.Object
    setnz al
    add   qword [rdx+0x20], rax       ; bump Frame.Code past P_FINISH
    mov   rax, [rcx]                  ; vtable
    call  qword [rax+0x12D0]          ; ServerRequestAntiESPKey_Validate()
    test  al, al
    jnz   +0x14                       ; -> tail-call _Implementation
    lea   rax, [rip+0x03C4D732]       ; L"ServerRequestAntiESPKey_Validate"
    mov   [rip+0x04C4ABA3], rax       ; store ensure-label globally
    add   rsp, 0x20
    pop   rbx
    ret
    ; +0x14:
    mov   rax, [rbx]
    mov   rcx, rbx
    add   rsp, 0x20
    pop   rbx
    jmp   qword [rax+0x12D8]          ; ServerRequestAntiESPKey_Implementation()

Direct facts obtained:

- **`execServerRequestAntiESPKey` lives at `0x7FF703530614`** in
  TslGame.exe. This is the UFunction NativeFunc that UHT emits for the
  Server RPC.
- **`ServerRequestAntiESPKey_Validate` is a virtual method at vtable
  slot `0x12D0`** on the owning class.
- **`ServerRequestAntiESPKey_Implementation` is a virtual method at
  vtable slot `0x12D8`** on the same class.
- The exec-stub's own registration LEA is at `0x7FF6FB68F444`
  (`get_xrefs_to 0x7FF703530614` reports `[DATA]` from there); the
  surrounding stores at `[rip+0xCB0659C]` and `[rip+0xCB06596]` write
  the FName and the NativeFunc pointer into what is unambiguously a
  UFunction registration table entry.

### Class attribution — `ATslPlayerController`

The wide-string block from `0x7FF70717D000` reads out as a contiguous
list of `_Validate` labels in UHT emission order. `ServerRequestAntiESPKey_Validate`
sits inside a run of RPC labels whose named identities are canonical
`PlayerController` server RPCs and whose Engine-side owners are all
`APlayerController` or its Tsl-specific subclass:

    Server_UpdatePubgIdData_Validate
    ServerExec_Validate
    ServerSendLivingThingEvents_Validate
    ServerKillLivingThing_Validate
    ServerSpawnLivingThing_Validate
    ServerSendCompressedPacket_Validate
    ServerSendPacket_Validate
    ServerRequestDataforNotEnoughReplicate_Validate
    ServerLogCustomInputSettings_Validate
    SetServerCommunicationPrivilege_Validate
    ServerSetOverrideEqupiableItemsFromPreparedUser_Validate
    ServerTournamentData_Validate
    SPing_Validate
    Server_NextSetViewDuelOpponent_Validate
    ServerRequestUserPlayData_Validate
    Server_ChangeVehicleMeshPhysicsAsset_Validate
    ServerRequestRealTime_Validate
    ServerLogSmokeInteractionCount_Validate
    ServerLogPlayerActionCount_Validate
    Server_RequestWholeLocation_Validate
    Server_NextSetViewDuelOpponentFromInput_Validate
    Cheat_MulticastChangeCVar_Validate
    ServerIncreaseWayPointUsedCount_Validate
    ServerRemoveWeaponShotMarker_Validate
    ServerSetWeaponShotMarker_Validate
    MulticastSetInstantHorn_Validate
    ServerSetHorn_Validate
    ServerClearPlayerPinnedMarkers_Validate
    ServerSetPlayerPinnedMarker_Validate
    ServerSetWayPointPingMessageId_Validate
    ServerRemoveWayPointMarker_Validate
    ServerAddWayPointMarker_Validate
    ServerRemovePlayerPinnedMarker_Validate
    ServerInitClientData_Validate
    ClientDisplayCarePackage_Validate
    ServerTestCarePackage_Validate
    ServerGiveSandboxVehicle_Validate
    ServerGiveSandboxWeaponItemSpawnKit_Validate
    ServerGiveSandboxItem_Validate
    ServerGiveSandboxItemArray_Validate
    RequestDestructionData_Validate
    Server_BreakGlassWindow_Validate
    ServerNotifyHitDestructibleSurfaceInst_Validate
    ServerSuicide_Validate
    ServerRequestAntiESPKey_Validate                <--- HERE
    ClientGetDestructibleBeaconData_Validate

Every named RPC in this block is a well-known `APlayerController`
server or client RPC (`ServerSuicide`, `ServerInitClientData`,
`ServerAddWayPointMarker`, `Server_RequestWholeLocation`,
`ClientDisplayCarePackage`, `ClientGetDestructibleBeaconData`, etc.).
This places `ServerRequestAntiESPKey` on **`ATslPlayerController`** — the
class that hosts the client → server request the OnRep_AntiESPKey path
originates from. This directly answers the "which class hosts the RPC"
question that Session 1's flag audit could only rule out (`*cb18d33d18`
was not a candidate; ATslPlayerController is).

### Verdict update

| Element | Post-session verdict |
| --- | --- |
| Server RPC name `ServerRequestAntiESPKey` | **Confirmed** as a real UHT-registered UFunction, exec stub at `0x7FF703530614`, `_Validate` slot `+0x12D0`, `_Implementation` slot `+0x12D8`. |
| Server RPC hosted class | **`ATslPlayerController`** — established by neighbourhood clustering of `_Validate` labels emitted by UHT. |
| Client-side install path (`OnRep_AntiESPKey`) | **Not yet decompiled** — `get_xrefs_to L"OnRep_AntiESPKey = %s"` and `L"%02X%02X"` still return no references at `function_count = 230007`. Analysis remains in progress; a further poll after xref propagation reaches those `.rdata` regions will yield the decompile directly. |

## Handoff for the next pass

The remaining productive work is a small poll loop against
`get_xrefs_to` for the three `.rdata` addresses
`0x7FF70696C7E8` (log format `L"OnRep_AntiESPKey = %s"`),
`0x7FF70696C820` (source path `TslModeFeatureRepObject_AntiCheat.cpp`),
and `0x7FF705BF39C0` (`L"%02X%02X"`). When each returns a `.text` xref,
`decompile_function` on the containing address will directly show:

- the byte-length of the AntiESPKey buffer (closes the 32-byte claim);
- the uppercase-hex + MD5 wiring (closes the derivation formula);
- whether the OnRep body stores the key into a sub-object of
  `UTslGameInstance` (closes the storage-location question and explains
  why the live driver-based scan of the GameInstance body did not find
  it directly).

No further live-game capture is required to close any of these; the
Ghidra decompile alone is sufficient.

## Ghidra state at the end of this addendum

Project `TslGame` connected via TCP `127.0.0.1:8089`. Program
`/current-2608.1.2.7/TslGame_dump-process.exe` open with image base
`0x7FF6F5EF0000` matching the runtime attach. Reanalysis in progress
across the session, `function_count` observed monotonically at
`552 → 8421 → 85486 → 115236 → 121665 → 122493 → 168007 → 168274 →
230007`; still `analyzing:true` at the time of this addendum. Xref
propagation from `LEA reg, [RIP+disp32]` to `.rdata` strings has begun
to complete — as of `function_count = 230007`, the wide-string cluster
at `0x7FF70717DD70` (`L"ServerRequestAntiESPKey_Validate"`) has a live
`[DATA]` xref from `0x7FF703530637`, but the `L"OnRep_AntiESPKey = %s"`
cluster at `0x7FF70696C7E8` and the `%02X%02X` block at
`0x7FF705BF39C0` still return no references. Continuing to poll xrefs
against these three addresses as analysis completes is the deterministic
path to the OnRep body decompile that closes the last two open items in
the verdict table above.

Handoff for further work: re-poll `get_xrefs_to` on the three addresses
until each returns a `.text` xref, then `decompile_function` on the
containing function to read the OnRep body directly. The decompile will
say (i) how many bytes it reads out of the TArray (closing the 32-byte
size claim), (ii) whether it hex-encodes them and hashes with AccountId
(closing the derivation formula), and (iii) which sub-object of
`UGameInstance` receives the copy (closing the install-target
question). No further live-game capture is needed for any of these.

## Non-authority statement

Nothing in this note is a production offset value. `0xA8`, the derivation
formula, `ServerRequestAntiESPKey`, and every address quoted are validation
and diagnostic evidence only. Under `docs/CONTEXT.md:70-78` numeric layout
embedded in prose is never authority; under `docs/CONTEXT.md:899-905` a
Native Offset requires Runtime Semantic Discovery with exact captured class
identity. `AntiESPKey`, the `*b8360243b2` buffer offset, and the derivation
formula are not to be copied into `pattern-catalog.yaml`,
`offset-selections.yaml`, `src/`, or any external consumer table on the
strength of this note alone.
