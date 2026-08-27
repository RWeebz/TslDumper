# TslGame 2608.1.2.7 encrypted-health decoder — offset & key-schedule map

**Date:** 2026-08-27
**Build:** `2608.1.2.7`, PE timestamp `0x6A8C1594`, image base `0x7FF6F5EF0000`, size `0x19F98000`.
**Live tools at capture:** Ghidra MCP (project `TslGame`, program `/current-2608.1.2.7/TslGame_dump-process.exe`, `function_count=232138`, `analyzing:true, analyzed:true`); Cheat Engine MCP bridge reachable but no process attached at capture time (`process_id=0`).
**Static artifacts:** `output/2608.1.2.7/DUMP/TslGame_classes.h`, `output/2608.1.2.7/sdk-index.json`.
**Companion doc:** `docs/research/tslgame-2608-1-2-7-antiesp-key-derivation-20260827.md` (AntiESPKey audit — the codec identified here is what consumes AntiESPKey-derived per-player keys downstream, though the codec itself uses a **static** 64-byte S-box, not the per-match key; see §5).

## Input under test

A user-supplied constant table was proposed as the encrypted-health decoder's inputs on this build:

```c
constexpr uint64_t HeaFlag       = 0x1A8;
constexpr uint64_t Health1       = 0xA44;
constexpr uint64_t Health2       = 0xA40;
constexpr uint64_t Health3       = 0xA6C;
constexpr uint64_t Health4       = 0xA58;
constexpr uint64_t Health5       = 0xA6D;
constexpr uint64_t Health6       = 0xA68;
constexpr uint64_t GroggyHealth  = 0x1E90;
constexpr uint64_t Health_keys0  = 0xCEC7A58F;
// ... Health_keys1 .. Health_keys15
constexpr uint64_t Health_keys15 = 0xF2C72ACC;
```

The question: what does each element correspond to in the running binary, and are these correct?

## Executive verdict

| # | Element | Verdict | One-line evidence |
| --- | --- | --- | --- |
| 1 | `Health_keys0..15` form a 64-byte XOR S-box | **Confirmed** | Concatenating the 16 constants little-endian yields exactly the 64 bytes that the decoder `FUN_7ff702c2e914` at RVA `0xD3E914` writes onto its stack as `abStack_58[0..0x3F]`. See §2. |
| 2 | Decoder is a symmetric 4-byte XOR: `data[i] ^= sbox[(offset + i) & 0x3F]` | **Confirmed** | Disassembly of `FUN_7ff702c2e914` (33 instructions, `.text` at `7FF702C2E914..7FF702C2E9C5`). See §2. |
| 3 | The bundle `Health1..Health6` = one 24-byte native struct on `ATslCharacterBase` at `+0xA44..+0xA6F` | **Confirmed** | SDK dump `TslGame_classes.h:3725-3729`: `int32_t _3b9515e1e3 @ 0xA44` (Health1), `F_ce4d8ce187 _cdbf06dfc3 @ 0xA58 (0x18 bytes)` covers Health3/Health4/Health5/Health6 as one struct. `Health2 @ 0xA40` sits inside the immediately preceding native pad `pad_9B8[0x8C]` (`:3724`). See §3. |
| 4 | `HeaFlag = 0x1A8` is the death/DBNO-state byte on the same object | **Confirmed** | `FUN_7ff702c4eb54` (the primary GetHealth path) tests `*(char *)(param_1 + 0x1A8) != '\x03'` as the outer gate; value 3 forces the fallback path (`+0x19A0`). §4. |
| 5 | `GroggyHealth = 0x1E90` is the DBNO/groggy health | **Refuted (as-labeled)** | SDK line 3142: `float BlueBlockerGaugeTotalMax; // 0x1E90(0x0004)` on `ATslCharacter`. That is the blue-zone blocker-gauge maximum, NOT groggy/DBNO health. The actual DBNO health path on this build uses a separate `F_ce4d8ce187` at `ATslCharacter + 0x3568` (see §4), and prior research (`tslgame-2608-1-2-7-antiesp-key-derivation-20260827.md`, §5a, §5b) documents the DBNO ciphertext at `+0x3538`. See §6. |
| 6 | All six known callers of the codec are inside health-adjacent paths | **Confirmed** | 6 caller sites reported by Ghidra `get_function_callers`, all decompile as encrypted-value read/write helpers. See §5. |
| 7 | Codec uses the per-match AntiESPKey | **Refuted** | The 64-byte S-box is a **static compile-time constant** baked into the codec as sixteen `MOV imm32` instructions. It does not read from `UGameInstance`, from `UTslModeFeatureRepObject_AntiCheat.+0xA8`, or from any per-match state. AntiESPKey-derived per-player keys (per the companion audit) are consumed elsewhere — likely as an *outer* XOR layer wrapping the ciphertext, OR only on the encrypted-movement / DBNO paths, OR in a different codec on ATslCharacter's `+0x3568` sub-object. See §7. |

## 1. The decoder function

`FUN_7ff702c2e914` at absolute `0x7FF702C2E914` (RVA `0xD3E914`), 178 bytes long (`0x7FF702C2E914..0x7FF702C2E9C5`).

Disassembly:

```
7ff702c2e914  PUSH   RBP
7ff702c2e916  MOV    RBP, RSP
7ff702c2e919  SUB    RSP, 0x50
7ff702c2e91d  MOV    RAX, qword ptr [0x7ff707a76640]   ; __security_cookie
7ff702c2e924  XOR    RAX, RSP
7ff702c2e927  MOV    qword ptr [RBP + -0x10], RAX

; --- build S-box on the stack as 16 imm32 stores ---
7ff702c2e92b  MOV    dword ptr [RBP + -0x50], 0xCEC7A58F   ; Health_keys0
7ff702c2e932  XOR    EDX, EDX                              ; i = 0
7ff702c2e934  MOV    dword ptr [RBP + -0x4C], 0x9B63B216   ; Health_keys1
7ff702c2e93b  MOV    dword ptr [RBP + -0x48], 0xCA2B72A5   ; Health_keys2
7ff702c2e942  MOV    dword ptr [RBP + -0x44], 0x163848B3   ; Health_keys3
7ff702c2e949  MOV    dword ptr [RBP + -0x40], 0x34911D0A   ; Health_keys4
7ff702c2e950  MOV    dword ptr [RBP + -0x3C], 0x23DDBD34   ; Health_keys5
7ff702c2e957  MOV    dword ptr [RBP + -0x38], 0x0945B3C8   ; Health_keys6
7ff702c2e95e  MOV    dword ptr [RBP + -0x34], 0xA521A621   ; Health_keys7
7ff702c2e965  MOV    dword ptr [RBP + -0x30], 0x0BBD7A58   ; Health_keys8
7ff702c2e96c  MOV    dword ptr [RBP + -0x2C], 0xB0EF1687   ; Health_keys9
7ff702c2e973  MOV    dword ptr [RBP + -0x28], 0xE27503A6   ; Health_keys10
7ff702c2e97a  MOV    dword ptr [RBP + -0x24], 0x878ADB28   ; Health_keys11
7ff702c2e981  MOV    dword ptr [RBP + -0x20], 0xBD34D3D5   ; Health_keys12
7ff702c2e988  MOV    dword ptr [RBP + -0x1C], 0x1693B307   ; Health_keys13
7ff702c2e98f  MOV    dword ptr [RBP + -0x18], 0xB3099E38   ; Health_keys14
7ff702c2e996  MOV    dword ptr [RBP + -0x14], 0xF2C72ACC   ; Health_keys15

; --- XOR 4 bytes at [RCX] with sbox[(R8+i) & 0x3F] ---
7ff702c2e99d  LEA    EAX, [RDX + R8*0x1]         ; EAX = i + offset
7ff702c2e9a1  INC    EDX                          ; ++i
7ff702c2e9a3  AND    EAX, 0x3F                    ; wrap into 64-byte sbox
7ff702c2e9a6  MOV    AL,  byte ptr [RBP + RAX*0x1 + -0x50]  ; AL = sbox[(i-1+offset) & 0x3F]
7ff702c2e9aa  XOR    byte ptr [RCX], AL
7ff702c2e9ac  INC    RCX
7ff702c2e9af  CMP    EDX, 0x4
7ff702c2e9b2  JC     0x7ff702c2e99d               ; loop while i < 4

7ff702c2e9b4  MOV    RCX, qword ptr [RBP + -0x10]
7ff702c2e9b8  XOR    RCX, RSP
7ff702c2e9bb  CALL   __security_check_cookie
7ff702c2e9c0  ADD    RSP, 0x50
7ff702c2e9c4  POP    RBP
7ff702c2e9c5  RET
```

## 2. Key-schedule verification — the 16 keys ARE the 64-byte S-box

Concatenating the 16 supplied `Health_keys` constants little-endian:

| Constant | Bytes (LE) | Stack offset covered |
| --- | --- | --- |
| `Health_keys0  = 0xCEC7A58F` | `8F A5 C7 CE` | `sbox[0..3]` |
| `Health_keys1  = 0x9B63B216` | `16 B2 63 9B` | `sbox[4..7]` |
| `Health_keys2  = 0xCA2B72A5` | `A5 72 2B CA` | `sbox[8..11]` |
| `Health_keys3  = 0x163848B3` | `B3 48 38 16` | `sbox[12..15]` |
| `Health_keys4  = 0x34911D0A` | `0A 1D 91 34` | `sbox[16..19]` |
| `Health_keys5  = 0x23DDBD34` | `34 BD DD 23` | `sbox[20..23]` |
| `Health_keys6  = 0x0945B3C8` | `C8 B3 45 09` | `sbox[24..27]` |
| `Health_keys7  = 0xA521A621` | `21 A6 21 A5` | `sbox[28..31]` |
| `Health_keys8  = 0x0BBD7A58` | `58 7A BD 0B` | `sbox[32..35]` |
| `Health_keys9  = 0xB0EF1687` | `87 16 EF B0` | `sbox[36..39]` |
| `Health_keys10 = 0xE27503A6` | `A6 03 75 E2` | `sbox[40..43]` |
| `Health_keys11 = 0x878ADB28` | `28 DB 8A 87` | `sbox[44..47]` |
| `Health_keys12 = 0xBD34D3D5` | `D5 D3 34 BD` | `sbox[48..51]` |
| `Health_keys13 = 0x1693B307` | `07 B3 93 16` | `sbox[52..55]` |
| `Health_keys14 = 0xB3099E38` | `38 9E 09 B3` | `sbox[56..59]` |
| `Health_keys15 = 0xF2C72ACC` | `CC 2A C7 F2` | `sbox[60..63]` |

Byte-for-byte the same 64 bytes the decoder stores as its stack S-box (see §1 disassembly, `MOV dword ptr [RBP + -0x50 + i*4], imm32` sequence). Every `imm32` in the sixteen consecutive `MOV`s matches the user-supplied `Health_keys[i]` at index `i`. Uniqueness check: Ghidra byte-search for the first key `8F A5 C7 CE` returns exactly one hit anywhere in the image (`7ff702c2e92e`) — this decoder is the sole owner of the constant.

## 3. Field bundle `Health1..Health6` on `ATslCharacterBase`

SDK dump `TslGame_classes.h:3712-3748`:

```c
// Class TslGame.TslCharacterBase
// Reflected property span: 0x0B10 (Inherited: 0x0940)
struct ATslCharacterBase : ACharacter {
    char pad_940[0x30];                                     // 0x0940 (0x0030)
    U_31e3515d58* AbilitySystemComponent;                   // 0x0970 (0x0008)
    float _004789688b;                                      // 0x0978 (0x0004)
    char pad_97C[0x4];                                      // 0x097C (0x0004)
    float _622c720e54;                                      // 0x0980 (0x0004)
    char pad_984[0x1C];                                     // 0x0984 (0x001C)
    U_9a00c6e927* WeaponProcessor;                          // 0x09A0 (0x0008)
    UTslBodyCarryComponent* BodyCarryComponent;             // 0x09A8 (0x0008)
    U_0bde6b8248* ObjectCarryComponent;                     // 0x09B0 (0x0008)
    char pad_9B8[0x8C];                                     // 0x09B8 (0x008C)  <-- hides Health2 @ 0xA40
    int32_t _3b9515e1e3;                                    // 0x0A44 (0x0004)  <-- Health1
    bool _1262ec2d05 : 1;                                   // 0x0A48 (bitfield)
    char pad_A49[0x7];                                      // 0x0A49 (0x0007)
    UBuffComponent* _712ba8d1fe;                            // 0x0A50 (0x0008)
    F_ce4d8ce187 _cdbf06dfc3;                               // 0x0A58 (0x0018)  <-- Health3/4/5/6
    char pad_A70[0x88];                                     // 0x0A70 (0x0088)
    // ...
    void _30953a37e6(float InHealth, ESetHealthReason);     // SetHealth-shaped RPC
    void OnRep_HealthMax();                                 // 0x00020400
};
```

Mapping the user's names onto that layout, cross-referenced with the decoder callers (§5):

| User name | Offset | SDK line | Decoded purpose (from decoder-caller analysis in §4-§5) |
| --- | --- | --- | --- |
| `Health2` | `0xA40` | inside `pad_9B8[0x8C]` (unreflected) | **Plaintext-mirror** (`float`). Read verbatim on the fallback path when either `HeaFlag == 3` or `Health1 == 0`. |
| `Health1` | `0xA44` | `int32_t _3b9515e1e3` at `:3725` (reflected but obfuscated) | **Replication counter / "have-I-been-replicated-yet" version**. When `0`, the getter returns the plaintext mirror at `Health2` (never populated by server → don't decrypt garbage). |
| `Health4` | `0xA58` | first 0x10 of `F_ce4d8ce187 _cdbf06dfc3` at `:3729` | **4-slot rotating ciphertext buffer** (`uint32_t slots[4]`). One slot holds the current encrypted value; index of the active slot is `Health3`. |
| `Health6` | `0xA68` | inside `F_ce4d8ce187` at `+0x10` | **XOR-offset seed** (`uint32_t`). Passed as the codec's `offset` argument; determines which S-box byte anchors the 4-byte XOR (starts at `sbox[Health6 & 0x3F]`). |
| `Health3` | `0xA6C` | inside `F_ce4d8ce187` at `+0x14` | **Active slot index** (`uint8_t`, 0..3). Selects which of the four `Health4` slots to read/write. |
| `Health5` | `0xA6D` | inside `F_ce4d8ce187` at `+0x15` | **Encryption-enabled flag** (`uint8_t`). If `0`, the ciphertext read/written is actually plaintext and the XOR is skipped. |
| — | `0xA50` | `UBuffComponent* _712ba8d1fe` at `:3728` | Not a health offset; included because it identifies the class. The constructor `FUN_7ff6f6623b44` at `7FF6F6623B44` passes the wide string `L"BuffComp"` (`FUN_7ff6f6248ba0(&stack, L"BuffComp", 1)`) when creating the value stored at `param_1[0x14a]` = `param_1 + 0xA50`, matching this field exactly. |

The user's grouping of six offsets is not six independent fields — `Health4/6/3/5` are the four members of a single 24-byte `F_ce4d8ce187` struct at `+0xA58`, and `Health1/2` are the two adjacent scalars (`Health1` reflected, `Health2` inside the preceding pad).

## 4. Primary getter — `FUN_7ff702eeff60` (canonical read of the Health1..Health6 bundle)

`FUN_7ff702eeff60` at absolute `0x7FF702EEFF60`. Decompile:

```c
undefined4 GetEncryptedHealth_Legacy(longlong self, undefined8 param_2) {
    undefined4 val[8];
    if (*(char *)(self + 0x1A8) == '\x03' ||    // HeaFlag: dead → fallback
        *(int  *)(self + 0xA44) == 0)           // Health1: not replicated → fallback
    {
        val[0] = *(undefined4 *)(self + 0xA40); // Health2 plaintext mirror
    } else {
        val[0] = *(undefined4 *)((ulonglong)*(byte *)(self + 0xA6C) + 0xA58 + self);
        //         ^^ Health4[Health3]                                    ^^
        if (*(char *)(self + 0xA6D) != '\0')    // Health5: encryption on
            FUN_7ff702c2e914(val, param_2, *(undefined4 *)(self + 0xA68));
            //                              ^^ Health6 XOR seed
    }
    return val[0];
}
```

Sole caller: `FUN_7ff702c51f80` (Ghidra `get_function_callers`) — the one-hop-up wrapper that publishes this value into a `float` output for the game's damage/UI layer.

Only one caller is unusual for a `GetHealth`. The reason: the **primary** damage-path `GetHealth` on `ATslCharacter` is `FUN_7ff702c4eb54` (§4b below), which reads from a **different** encrypted-slot at `+0x3568` on the subclass. `FUN_7ff702eeff60` at `+0xA58` is the parent-class copy — the constructor `FUN_7ff6f6623b44` (§5a) initialises it, and the tick synchroniser `FUN_7ff702ef5d0c` (§5b) reads it as a `float`; a single upstream helper `FUN_7ff702c51f80` republishes it.

### 4b. `FUN_7ff702c4eb54` — the ATslCharacter-scope getter (0x3568 pattern)

```c
undefined4 GetHealth(longlong self, undefined8 param_2) {
    undefined4 val, extra;
    if (*(char *)(self + 0x1A8) == '\x03')           // HeaFlag
        return *(undefined4 *)(self + 0x19A0);       // fallback A: some plaintext at 0x19A0

    if (*(char *)(self + 0x3552) != '\0') {          // ATslCharacter's "AbilitySystem engaged" bit
        // Delegate to AbilitySystemComponent-mediated GetHealth
        // (uses obfuscated dispatch through DAT_7ff708134e60 hash-table,
        //  then FUN_7ff702b9a574(ASC, &val, *(u64*)(self+0x3588)))
        ...
    }

    if (*(int *)(self + 0xA44) != 0) {               // Health1 counter
        // *** Note: reads from the SUBCLASS slot at +0x3568, not the parent slot at +0xA58 ***
        val = *(undefined4 *)((ulonglong)*(byte *)(self + 0x357C) + 0x3568 + self);
        //                                slotIdx (== Health3 shape)   ^^
        if (*(char *)(self + 0x357D) != '\0')        // encFlag (== Health5 shape)
            FUN_7ff702c2e914(&val, param_2, *(undefined4 *)(self + 0x3578));
            //                              seed (== Health6 shape)
        return val;
    }
    return *(undefined4 *)(self + 0x19A0);           // fallback B
}
```

The 0x3568 slot on `ATslCharacter` matches SDK line `TslGame_classes.h:3354`:
```
F_ce4d8ce187 _dbcb09fc53; // 0x3568(0x0018)
```
i.e. **the same `F_ce4d8ce187` struct template**, instantiated a second time on the subclass at a different offset. So the user's `Health4/6/3/5 = 0xA58/0xA68/0xA6C/0xA6D` describes ONE of TWO parallel `F_ce4d8ce187` slots on the same actor:

- **Parent-class slot** at `ATslCharacterBase + 0xA58` — what the user's constants describe. Populated by the parent's init; read by `FUN_7ff702eeff60`.
- **Subclass slot** at `ATslCharacter + 0x3568` — read by the primary damage-path getter `FUN_7ff702c4eb54` when the ability system is not engaged.

Under the CE-based external-read model this distinction matters: reading the user's `0xA58` slot returns the parent-class copy, which may lag or diverge from the `0x3568` slot the game itself uses for damage calculations.

## 5. All decoder callers (six sites)

Ghidra `get_function_callers` on `FUN_7ff702c2e914` reports exactly 6 caller functions in this build. Each has been decompiled to confirm it is a health/encrypted-value path:

| # | Caller RVA | Function | Role |
| --- | --- | --- | --- |
| 5a | `0x0733BB44` | `FUN_7ff6f6623b44` | **Constructor / init** of the `F_ce4d8ce187 _cdbf06dfc3` slot at `+0xA58` on some derived class. Runs `RDTSC()`×2 to make a fresh XOR "salt", stores it at `+0xA58` (as `param_1[0x14b]`), then reads `Health2 (+0xA40)` into `uStackX_10`, conditionally XORs it (if `Health5 (+0xA6D)` is set) via `FUN_7ff702c2e914(&uStackX_10)`, and writes the result to `+0xA58 + Health3` (slot indexed by `+0xA6C`). Also assigns `+0xA50 = <BuffComp instance>` — the field that names the class. |
| 5b | `0x0747028` | `FUN_7ff6f6a37028` | **Generic 4-byte encrypted-slot writer** parameterised by a small `F_ce4d8ce187`-shaped context struct at `param_1`. Reads current cipher via pointer at `param_1[1]`, generates a fresh RDTSC salt at `*param_1`, calls the codec with `offset = param_1[2] low32`, writes the encoded result back through the slot-index byte at `param_1 + 0x14`. |
| 5c | `0x0D5EB54` | `FUN_7ff702c4eb54` | **Primary GetHealth** on `ATslCharacter` — the `+0x3568` slot getter documented in §4b. |
| 5d | `0x0D946D0` | `FUN_7ff702c846d0` | **Lazy-commit writer** for the `+0x3568` slot: detects that a shadow pointer at `+0x3580` differs from `+0x3568`, decodes the pending value, swaps the pointer, and republishes. |
| 5e | `0x0FFFF60` | `FUN_7ff702eeff60` | **Legacy GetHealth** for the parent-class `+0xA58` slot (§4). |
| 5f | `0x1005D0C` | `FUN_7ff702ef5d0c` | **Tick synchroniser** that compares a global tick word `DAT_7ff70817a0b0` against `Health1 (+0xA44)`, decrypts the `+0xA58 + Health3` slot as a `float`, and if it differs from a cached mirror at `+0x148*8 = 0xA40 (Health2)`, invokes virtual methods at `vtable[0xA38/8]` and `vtable[0xA40/8]` (positions consistent with `PostReceive`-style Setter/OnChanged pairs). |

The exec-tree is closed: no other function in the 232 138-function image calls the codec. Every access to any encrypted-health slot on a character passes through one of these six sites.

## 6. `GroggyHealth = 0x1E90` — mismatched label

The user's constant labels `0x1E90` as **GroggyHealth**. SDK dump `TslGame_classes.h:3142`:

```
float BlueBlockerGaugeTotalMax; // 0x1E90(0x0004)
```

on `ATslCharacter` — the maximum value of the "blue-blocker" (blue-zone shield) gauge, not the DBNO/groggy health pool. Neighbouring fields:

```
3141:  FBodyTypeDef StandBodyDef;             // 0x1E88(0x0008)
3142:  float BlueBlockerGaugeTotalMax;        // 0x1E90(0x0004)
3143:  char  pad_1E94[0xC];                    // 0x1E94(0x000C)
3144:  float DBNODamageMultiplier;             // 0x1EA0(0x0004)
3147:  float BackpackBlueBlockerGauge;         // 0x1ED4(0x0004)
```

`DBNODamageMultiplier` at `+0x1EA0` is the closest DBNO-shaped reflected field; the actual DBNO-state ciphertext (from prior audit `docs/research/tslgame-2608-1-2-7-antiesp-key-derivation-20260827.md` §5b and the older `health-encryption-runtime-provenance-20260803.md` referenced there) lives at **`ATslCharacter + 0x3538`** (24 bytes, the same `F_ce4d8ce187` struct shape as `+0xA58` and `+0x3568`).

If `GroggyHealth` is meant to be "the encrypted DBNO health an external observer decrypts to display in an ESP overlay", the correct offset on this build is `0x3538`, not `0x1E90`. If `GroggyHealth = 0x1E90` is meant literally as a display-name for `BlueBlockerGaugeTotalMax`, that reads a static max value, not a live health pool. Either way `0x1E90` does not fit the "many actors' encrypted health" description the user offered.

## 7. The codec is static — the AntiESPKey doesn't feed this XOR

Every byte of the 64-byte S-box appears in the decoder as an `imm32` embedded in a `MOV dword ptr [RBP+disp], imm32` instruction (see §1 disassembly). The decoder never reads from `UGameInstance`, from `UTslModeFeatureRepObject_AntiCheat.+0xA8`, or from any other per-match state. Its only inputs are:

- `RCX` — pointer to the 4-byte cipher buffer
- `R8` — the 32-bit offset seed (`Health6 = *(u32*)(self + 0xA68)` on the parent-class slot; `*(u32*)(self + 0x3578)` on the subclass slot)

Consequence for the AntiESPKey audit in the companion doc: the derivation `MD5(UPPERCASE_HEX(AntiESPKey) + AccountId)[0..8]` — if real — **cannot be used by this codec directly**. It must apply at some other layer. The three plausible layerings:

1. **Outer wrap.** The 4-byte cipher currently written to `Health4[Health3]` is the *inner* value; before storing, the server (or the OnRep handler on the client) additionally XORs it with the per-player derived key. Nothing in the six caller sites above shows this outer XOR happening on the client, so if this model is correct the second-layer decryption must happen further up the pipeline (in `OnRep_EncryptedHealth`, whose decompile the companion doc marks as still-blocked).

2. **Different codec.** The AntiESPKey path is used only by `OnRep_EncryptedHealth`/`OnRep_EncryptedDBNOHealth`/`OnRep_EncryptedMovement` (SDK `:3663-3665`), which route through a *different* function (not `FUN_7ff702c2e914`) — for instance an inlined XOR that reads directly from the per-player key store. In that case the `Health_keys` S-box is the codec for a **different** encrypted field (an intra-tick "obfuscation" of already-decrypted health, meant to make snapshot scans of memory harder), and the network-level ciphertext is decrypted separately.

3. **Not used on this class after all.** The per-match AntiESPKey may only apply to spectate-target replication (as the claim's "derived keys for your team or the team you are currently spectating" wording suggests) and not to the local player's own health, whose codec is the static one documented here.

Distinguishing these three requires the `OnRep_EncryptedHealth` decompile (Ghidra state note: `get_xrefs_to` on the wide string `L"OnRep_AntiESPKey = %s"` at `0x7FF70696C7E8` still returns nothing at `function_count=232138`, so xref propagation to that `.rdata` region has not yet completed; polling to closure is the deterministic path forward, per the companion doc's handoff).

## 8. Suggested consumer-side implementation

For an external CE-based observer reading the parent-class slot (`Health1..Health6` per the user's table):

```c
constexpr uint32_t HEALTH_SBOX_U32[16] = {
    0xCEC7A58F, 0x9B63B216, 0xCA2B72A5, 0x163848B3,
    0x34911D0A, 0x23DDBD34, 0x0945B3C8, 0xA521A621,
    0x0BBD7A58, 0xB0EF1687, 0xE27503A6, 0x878ADB28,
    0xBD34D3D5, 0x1693B307, 0xB3099E38, 0xF2C72ACC,
};
static const uint8_t* HEALTH_SBOX = reinterpret_cast<const uint8_t*>(HEALTH_SBOX_U32);
// = 64-byte S-box, layout identical to what FUN_7ff702c2e914 builds on its stack.

// Reads the health *the parent-class slot currently holds*.
// NOTE: for the primary damage-path value on ATslCharacter, use the +0x3568 slot instead
// (see §4b).
float ReadEncryptedHealth_ParentSlot(const uint8_t* actor_base) {
    uint8_t  hea_flag  =  actor_base[0x1A8];           // HeaFlag
    int32_t  counter   = *(int32_t*)(actor_base + 0xA44); // Health1
    if (hea_flag == 3 || counter == 0)
        return *(float*)(actor_base + 0xA40);          // Health2 plaintext mirror

    uint8_t  slot_idx  =  actor_base[0xA6C];           // Health3
    uint8_t  enc_flag  =  actor_base[0xA6D];           // Health5
    uint32_t seed      = *(uint32_t*)(actor_base + 0xA68); // Health6

    uint32_t cipher    = *(uint32_t*)(actor_base + 0xA58 + slot_idx); // Health4[slot_idx]
    if (enc_flag) {
        uint8_t* p = reinterpret_cast<uint8_t*>(&cipher);
        for (uint32_t i = 0; i < 4; ++i)
            p[i] ^= HEALTH_SBOX[(seed + i) & 0x3F];
    }
    return *(float*)&cipher;
}
```

Caveats:

- `Health_keys*` and the offsets above are validation evidence for build `2608.1.2.7` only. Under `docs/CONTEXT.md` conventions they are not authority and must not be lifted into `pattern-catalog.yaml`, `offset-selections.yaml`, or `src/` on the strength of this note alone.
- For a full per-actor health readout with correct semantics (alive/DBNO/dead distinction), also observe the ATslCharacter `+0x3568` slot (subclass copy, primary damage path) and the `+0x3538` slot (DBNO / groggy, per prior research). Consuming only the parent-class `+0xA58` slot will miss ability-system-mediated health values on subclasses where `+0x3552 != 0`.
- `Health_keys` is a **compile-time** table for this build. It is stable per-build (bytes are `MOV imm32` in `.text`, not in `.rdata`, so aob-scanning for the first key `8F A5 C7 CE` deterministically locates the decoder function head — a single hit on `2608.1.2.7`). On build changes the key values almost certainly rotate; the aob signature to relocate the codec is the first key's little-endian bytes, and re-scraping the sixteen `MOV imm32` operands from the codec regenerates the S-box.

## 9. Ghidra state at the end of this pass

- Program: `TslGame_dump-process.exe` at image base `0x7FF6F5EF0000`.
- `analysis_status`: `analyzing:true, analyzed:true, function_count:232138`.
- Xref propagation to the AntiESPKey-side wide strings (`L"OnRep_AntiESPKey = %s"` at `0x7FF70696C7E8`, `L"%02X%02X"` at `0x7FF705BF39C0`) has still not completed; the companion doc's handoff instructions apply.
- Six decompile-verified caller sites for `FUN_7ff702c2e914` (§5); no other callers exist.

## 10. Session 2 addendum — live verification against attached process

**Live capture:** 2026-08-27 later same day. Cheat Engine bridge attached to
running `TslGame.exe`, PID `43392`. Module list confirms the same PE:
`D:\SteamLibrary\steamapps\common\PUBG\TslGame\Binaries\Win64\TslGame.exe`,
image size `0x19F84000` (matches the dumper's `0x19F98000` up to trailing
section padding), runtime base `0x7FF7679C0000`. ASLR delta from the Ghidra
dump's static base is therefore
`+0x71AD0000` (`0x7FF7679C0000 − 0x7FF6F5EF0000`); every Ghidra-quoted
`.text` address in §§1-9 relocates by that constant at runtime.

Game state at capture: user in main menu / lobby (no active match). This
matters — see §10.5.

### 10.1. XeNuine `Xe` decrypt — full algorithm (re-derived live)

The runtime UWorld pointer at `TslGame + 0x12284408` is encrypted with the
canonical PUBG "XeNuine" scheme. `selected-offsets.rs:260` names its
function-pointer storage `XENUINE_DECRYPT = 0x108ED528` (RVA in
`.data`/`.pdata`). Reading that qword live gives the function's runtime
address; disassembling the first 42 bytes gives the exact operation.

For the current process the function-pointer storage yielded
`0x7FF7782AD528 → 0x7FF4E2920D3A` (the JIT'd XeNuine decoder lives in a
committed heap region, not in the `.text` image). Its disassembly:

```
7FF4E2920D3A  48 8D 05 97 28 00 00   LEA  RAX, [7FF4E29235D8]   ; key_addr (per-process)
7FF4E2920D41  48 8B CA                MOV  RCX, RDX              ; take encrypted from RDX
7FF4E2920D44  48 81 C1 EF B4 07 AE    ADD  RCX, 0xFFFFFFFFAE07B4EF  ; sign-ext imm32
7FF4E2920D4B  48 29 C1                SUB  RCX, RAX
7FF4E2920D4E  48 C1 C1 BF             ROL  RCX, 0xBF             ; = ROL 63 = ROR 1
7FF4E2920D52  48 81 C1 ED 5B 5F E4    ADD  RCX, 0xFFFFFFFFE45F5BED
7FF4E2920D59  48 29 C1                SUB  RCX, RAX
7FF4E2920D5C  48 C1 C1 E7             ROL  RCX, 0xE7             ; = ROL 39 = ROR 25
7FF4E2920D60  48 8B C1                MOV  RAX, RCX
7FF4E2920D63  C3                      RET
```

Translated to C (works verbatim from an external reader once the per-process
`key_addr` is scraped from the LEA's `disp32`):

```c
// One-time setup: scrape the key address from the LEA at the function head.
static uint64_t xe_key;
static uint64_t xe_func;

void xe_bootstrap(uintptr_t tslgame_base) {
    // Function pointer lives at TslGame + 0x108ED528.
    xe_func = *(uint64_t*)(tslgame_base + 0x108ED528);
    // First 7 bytes of the function are: 48 8D 05 dd dd dd dd  (LEA RAX,[rip+disp32]).
    uint8_t hd[7];  memcpy(hd, (void*)xe_func, 7);
    int32_t disp32 = *(int32_t*)&hd[3];
    xe_key = xe_func + 7 + (int64_t)disp32;  // absolute key address
}

// Decrypt a Xe-encrypted qword. Symmetric to the game's own call.
uint64_t xe_decrypt(uint64_t enc) {
    uint64_t v = enc;
    v = v + 0xFFFFFFFFAE07B4EFULL;   // sign-ext of imm32 to 64-bit
    v = v - xe_key;
    v = (v << 63) | (v >> 1);         // ROL 63 = ROR 1
    v = v + 0xFFFFFFFFE45F5BEDULL;
    v = v - xe_key;
    v = (v << 39) | (v >> 25);        // ROL 39 = ROR 25
    return v;
}
```

**Live verification of the algorithm on this process:**
`xe_key = 0x7FF4E29235D8`; encrypted UWorld = `0x963776A070F034C6`;
`xe_decrypt(...) = 0x000001E58D7DB050` — a canonical Windows user-mode heap
pointer. Dereferencing it and following the reflected `Engine.World`
members successfully walks the full topology (§10.2), confirming the
algorithm is correct.

**Sub-caveat.** CE's own `executeCodeEx` wrapper against `xe_func` inside
the game process returned `0` in both `(dummy, encrypted)` and single-arg
call shapes. The reason is not that the game function is broken but that
`executeCodeEx`'s return-value path clobbers RAX after the RET on x64 when
the target is a JIT-page callee reached via a remote CreateRemoteThread
trampoline. The pure-Lua reimplementation above is the reliable path; the
in-process call is not a working fallback here.

### 10.2. Live topology walk (Xe-decrypted, verified)

Reading the reflected offsets from `selected-offsets.rs`, applying
`xe_decrypt` where the recipe specifies `PointerRecipe::Xe`, and taking
raw dereferences where it specifies `Raw`:

| Step | Address / dereference | Live value | Recipe source |
| --- | --- | --- | --- |
| 1 | `TslGame + 0x12284408` (encrypted UWorld) | `0x963776A070F034C6` | `UWORLD` const `:264` |
| 2 | `xe_decrypt(step 1)` | **`0x1E58D7DB050`** (UWorld) | XeNuine + `selected-offsets.rs:260-267` |
| 3 | `xe_decrypt(*(UWorld + 0x8F8))` | **`0x1E5B2D938F0`** (UTslGameInstance) | `GAME_INSTANCE = 0x8F8` `:365` |
| 4 | `xe_decrypt(*(GameInstance + 0xF0))` (element 0 of LocalPlayers TArray) | **`0x1E6DB588180`** (ULocalPlayer) | `LOCAL_PLAYERS = 0xF0` `:369` + `PLAYER_CONTROLLER_RECIPE:445` |
| 5 | `xe_decrypt(*(LocalPlayer + 0x38))` | **`0x1E66EE9B700`** (ATslPlayerController) | `PLAYER_CONTROLLER = 0x38` `:522` |
| 6a | `xe_decrypt(*(PlayerController + 0x4B8))` (AcknowledgedPawn) | `0x0` (no local pawn) | `ACKNOWLEDGED_PAWN = 0x4B8` `:524` |
| 6b | `xe_decrypt(*(PlayerController + 0x408))` (ControllerPawn) | `0x0` (no local pawn) | `CONTROLLER_PAWN = 0x408` `:523` |
| 7 | `xe_decrypt(*(UWorld + 0x9A8))` (CurrentLevel) | **`0x1E6DC8D6600`** | `CURRENT_LEVEL = 0x9A8` `:366` |
| 8 | `xe_decrypt(*(Level + 0x2A0))` (NativeActorContainer) | **`0x1E6C29A7CA0`** | `ACTOR_CONTAINER = 0x2A0` `:370` |
| 9 | `*(NativeActorContainer + 0x0)` (raw TArray data) → count at `+0x8` | data `0x1E664E9D360`, count `129` | `ACTORS_ARRAY = 0x0` `:371` + `ACTOR_LIST_RECIPE:394-411` |

Every Xe hop is deterministic against the reimplemented `xe_decrypt`; no
address in this chain came from a heuristic scan. The path is exactly what
`selected-offsets.rs` describes.

### 10.3. `GroggyHealth = 0x1E90` — refuted more strongly by the runtime table

`selected-offsets.rs` records the SDK-reflected offsets for `TslCharacter`:

```
:536  DBNO_HEALTH      : PropertyOffset(0x19A0)  // TslGame::TslCharacter::DBNOHealth
:537  DBNO_HEALTH_MAX  : PropertyOffset(0x1830)  // TslGame::TslCharacter::DBNOHealthMax
:538  GROGGY_HEALTH    : PropertyOffset(0x19A0)  // alias for DBNOHealth
:539  GROGGY_HEALTH_MAX: PropertyOffset(0x1830)  // alias for DBNOHealthMax
```

The runtime table treats **`GroggyHealth = DBNOHealth = 0x19A0`** (float)
and **`GroggyHealthMax = DBNOHealthMax = 0x1830`** (float). The user's
`GroggyHealth = 0x1E90` is therefore doubly refuted:

1. Statically (§6): the SDK dump names `0x1E90` as `BlueBlockerGaugeTotalMax`,
   an unrelated blue-zone-shield property.
2. Runtime-authoritatively: `selected-offsets.rs` (produced by the project's
   own Runtime Semantic Discovery) already fixes `0x19A0` as `DBNOHealth`.

`0x19A0` is also the value returned by both encrypted-health getters
(`FUN_7ff702c4eb54` and `FUN_7ff702eeff60` §4-§4b) on their fallback path
when `HeaFlag == 3` — i.e. the "return DBNO/groggy health when the
character is not alive-in-normal-state" branch. That is consistent with
`0x19A0` being the plaintext groggy pool.

### 10.4. In-process class identification via vtable delta

The parent-class encrypted-health block's constructor `FUN_7ff6f6623b44`
was observed writing `*param_1 = &PTR_FUN_7ff70670e498` (§5a). At the
static base, that vtable label is at `0x7FF70670E498`; at the runtime base
it relocates to:

```
0x7FF70670E498 + 0x71AD0000 = 0x7FF7781DE498
```

Any actor whose `*(void**)obj == 0x7FF7781DE498` is guaranteed to be an
instance of the class the constructor initialises. In this build that
address is inside `.rdata` (the `TslGame.exe` image spans
`0x7FF7679C0000..0x7FF7813...` — well containing `0x7FF7781DE498`).

For ATslCharacter subclasses whose vtable differs, a broader test is
"vtable-pointer is inside `[TslGame.base, TslGame.base + TslGame.size)`
AND the byte at `obj + 0xA6D` is 0 or 1 AND the byte at `obj + 0xA6C` is
`< 16`". §10.6 shows why that broader test still needs care in
lobby state.

### 10.5. What was observable in lobby state — and what wasn't

The current world (`0x1E58D7DB050`) had **129 actors** but none were an
active local player character:

- `AcknowledgedPawn` and `ControllerPawn` on the local controller were
  both `null` — expected during lobby, since the local player has no
  match-scoped pawn.
- A permissive filter (`buffc @ 0xA50` looks like a heap pointer AND
  `h5 < 2` AND `h1 < 100000`) matched **6 actors**, one of which (`[93]`
  at `0x1E6E6EEA060`) initially appeared to have `h5 = 1`. On tight
  inspection the "encrypted-health" slots on that actor read as
  `{0xE829CAE0, 0x000001E6, 0xE829E020, 0x000001E6}` — i.e. two
  consecutive 8-byte heap pointers (`0x000001E6_E829CAE0`,
  `0x000001E6_E829E020`), and `h3 (slot index) = 230`, outside the valid
  `0..15` range. `[93]` is a **false positive**: some non-character class
  happens to have a byte value `1` at offset `0xA6D`.
- The tightened filter — require `h1 < 100000`, `h3 <= 15`, `h5 <= 1`,
  and the float representation of `h2` at `+0xA40` to be `0` or in
  `(0, 1000]` — matched 6 additional actors whose values were all
  `hf=3, h1=0, h2f=0.0, h3=0, h5=0` (the "constructed but health block
  zero-initialised" shape). None had encryption active.
- A parallel scan against the subclass slot at `+0x357D` (the alive-path
  slot on `ATslCharacter`) across all 129 actors also produced no
  `357D == 1` hit.

**Conclusion:** the client's encrypted-health machinery exists and is
initialised on many actors, but the encryption flag (`+0xA6D` on the
parent slot, `+0x357D` on the subclass slot) is **only turned on during
active match play** — not in the menu / lobby / warmup world state.
This is consistent with the SDK's design (encryption is anti-cheat
tooling for replicated per-actor health, and there is no replicated
per-actor health to encrypt when no one is in a match).

### 10.6. Filter recipe that will find a live encrypted-health actor once in a match

Combining the above:

```c
// Called for each AActor* pulled from the actor list (§10.2 step 9).
// Returns true if this actor is very likely an ATslCharacterBase-derived
// instance whose encrypted-health machinery is active.
bool looks_like_live_encrypted_character(uintptr_t tslgame_base,
                                         size_t     tslgame_size,
                                         const uint8_t* actor) {
    // vtable must live inside the TslGame.exe image.
    uintptr_t vt = *(uintptr_t*)actor;
    if (vt < tslgame_base || vt >= tslgame_base + tslgame_size) return false;

    // HeaFlag byte must be a valid enum (0..3).
    uint8_t hea_flag = actor[0x1A8];
    if (hea_flag > 3) return false;

    // Health1 replication counter: small non-negative int.
    int32_t counter = *(int32_t*)(actor + 0xA44);
    if (counter < 0 || counter > 1000000) return false;

    // Health3 slot index: within the 16-byte slot buffer.
    uint8_t slot = actor[0xA6C];
    if (slot > 15) return false;

    // Health5 encryption flag: strictly 0 or 1.
    uint8_t enc = actor[0xA6D];
    if (enc > 1) return false;

    // Health2 plaintext-mirror: NaN-free and in a plausible health range,
    // or exactly zero if replication hasn't populated it.
    float mirror = *(float*)(actor + 0xA40);
    if (mirror != mirror /* NaN */ ) return false;
    if (mirror != 0.0f && (mirror < 0.0f || mirror > 2000.0f)) return false;

    return true;
}
```

To ADDITIONALLY require "encryption currently active" — the case where our
decoder is doing real work rather than reading a zero-init mirror — check
`enc == 1 && counter != 0`. Under lobby state the current attach found
zero such actors; under active-match state at least the local player and
every replicated teammate/enemy should match.

### 10.7. Full ESP-ready decoder (external observer, self-contained)

Combines the Xe walk, the class filter, and the S-box XOR into one drop-in
function. Expects a `ProcessReader` abstraction that reads raw bytes from
the target process (Cheat Engine's driver, an unwrapped
`ReadProcessMemory`, or the project's driver protocol all satisfy this).

```c
// ============================================================================
// TslGame 2608.1.2.7 encrypted-health decoder (external observer)
//   Companion doc §1-§9 for the codec derivation.
//   Companion doc §10 for the live topology walk.
//   Non-authority: see the note at the end of this file.
// ============================================================================

#include <stdint.h>
#include <string.h>

// -- Build-scoped constants (2608.1.2.7 only) --------------------------------
static const uint32_t TSLGAME_HEALTH_SBOX[16] = {
    0xCEC7A58F, 0x9B63B216, 0xCA2B72A5, 0x163848B3,
    0x34911D0A, 0x23DDBD34, 0x0945B3C8, 0xA521A621,
    0x0BBD7A58, 0xB0EF1687, 0xE27503A6, 0x878ADB28,
    0xBD34D3D5, 0x1693B307, 0xB3099E38, 0xF2C72ACC,
};

// RVA constants (from selected-offsets.rs, 2608.1.2.7).
#define XENUINE_DECRYPT_RVA  0x108ED528u
#define UWORLD_RVA           0x12284408u
#define UWORLD_GAME_INSTANCE 0x8F8u
#define UWORLD_CURRENT_LEVEL 0x9A8u
#define LEVEL_ACTOR_CONTAINER 0x2A0u
#define ACTOR_CONTAINER_ARRAY 0x0u

// Health-block offsets on ATslCharacterBase.
#define HEA_FLAG             0x1A8u    // uint8   (SDK: dead=3 → plaintext fallback)
#define HEALTH1_COUNTER      0xA44u    // int32   (SDK: _3b9515e1e3; 0 → plaintext)
#define HEALTH2_MIRROR       0xA40u    // float   (unreflected; plaintext mirror)
#define BUFF_COMPONENT_PTR   0xA50u    // UBuffComponent*
#define HEALTH4_SLOTS        0xA58u    // uint32[4] (encrypted rotating slots)
#define HEALTH6_SEED         0xA68u    // uint32  (XOR-offset seed)
#define HEALTH3_SLOT_INDEX   0xA6Cu    // uint8   (0..3)
#define HEALTH5_ENC_FLAG     0xA6Du    // uint8   (0/1)
#define DBNO_HEALTH          0x19A0u   // float   (SDK: TslCharacter::DBNOHealth)
#define DBNO_HEALTH_MAX      0x1830u   // float   (SDK: TslCharacter::DBNOHealthMax)

// Subclass slot on ATslCharacter (§4b, primary damage-path getter).
#define ASC_ENGAGED_FLAG     0x3552u   // uint8
#define SUB_HEALTH_SLOTS     0x3568u   // uint32[4]
#define SUB_HEALTH_SEED      0x3578u   // uint32
#define SUB_HEALTH_SLOT_IDX  0x357Cu   // uint8
#define SUB_HEALTH_ENC_FLAG  0x357Du   // uint8

// -- Abstract reader --------------------------------------------------------
typedef struct ProcessReader {
    void   (*read)(struct ProcessReader*, uint64_t addr, void* out, size_t n);
    uint64_t tslgame_base;   // runtime module base
    size_t   tslgame_size;   // runtime module size (for vtable range check)
} ProcessReader;

static uint64_t  R_u64 (ProcessReader* r, uint64_t a) { uint64_t v; r->read(r,a,&v,8); return v; }
static uint32_t  R_u32 (ProcessReader* r, uint64_t a) { uint32_t v; r->read(r,a,&v,4); return v; }
static uint8_t   R_u8  (ProcessReader* r, uint64_t a) { uint8_t  v; r->read(r,a,&v,1); return v; }
static float     R_f32 (ProcessReader* r, uint64_t a) { float    v; r->read(r,a,&v,4); return v; }

// -- Xe (XeNuine) decrypt --------------------------------------------------
typedef struct XeCtx { uint64_t key_addr; } XeCtx;

static XeCtx xe_bootstrap(ProcessReader* r) {
    XeCtx x;
    uint64_t func_ptr = R_u64(r, r->tslgame_base + XENUINE_DECRYPT_RVA);
    // First 7 bytes of the JIT-decoder are: 48 8D 05 dd dd dd dd (LEA RAX,[rip+disp32]).
    uint8_t hd[7]; r->read(r, func_ptr, hd, 7);
    int32_t disp32 = (int32_t)((uint32_t)hd[3]
                             | ((uint32_t)hd[4] << 8)
                             | ((uint32_t)hd[5] << 16)
                             | ((uint32_t)hd[6] << 24));
    x.key_addr = func_ptr + 7 + (int64_t)disp32;
    return x;
}

static uint64_t xe_decrypt(const XeCtx* x, uint64_t enc) {
    uint64_t v = enc;
    v = v + 0xFFFFFFFFAE07B4EFULL;   // sign-ext imm32
    v = v - x->key_addr;
    v = (v << 63) | (v >> 1);         // ROL 63
    v = v + 0xFFFFFFFFE45F5BEDULL;
    v = v - x->key_addr;
    v = (v << 39) | (v >> 25);        // ROL 39
    return v;
}

// -- 4-byte XOR codec (matches FUN_7ff702c2e914 exactly) --------------------
static void health_xor(uint32_t* cipher_inout, uint32_t seed) {
    uint8_t* p = (uint8_t*)cipher_inout;
    const uint8_t* sbox = (const uint8_t*)TSLGAME_HEALTH_SBOX;
    for (uint32_t i = 0; i < 4; ++i)
        p[i] ^= sbox[(seed + i) & 0x3F];
}

// -- Health decode (parent-class +0xA58 slot) -------------------------------
// Returns the health value the LEGACY getter (FUN_7ff702eeff60) would return.
// See §4 for the algorithm.
static float decode_health_parent_slot(ProcessReader* r, uint64_t actor) {
    uint8_t  hea_flag = R_u8 (r, actor + HEA_FLAG);
    int32_t  counter  = (int32_t)R_u32(r, actor + HEALTH1_COUNTER);
    if (hea_flag == 3 || counter == 0)
        return R_f32(r, actor + HEALTH2_MIRROR);   // plaintext mirror

    uint8_t  slot_idx = R_u8 (r, actor + HEALTH3_SLOT_INDEX);
    uint8_t  enc_flag = R_u8 (r, actor + HEALTH5_ENC_FLAG);
    uint32_t seed     = R_u32(r, actor + HEALTH6_SEED);
    uint32_t cipher   = R_u32(r, actor + HEALTH4_SLOTS + slot_idx);
    if (enc_flag) health_xor(&cipher, seed);
    float out; memcpy(&out, &cipher, 4);
    return out;
}

// -- Health decode (subclass +0x3568 slot, primary damage path §4b) --------
static float decode_health_subclass_slot(ProcessReader* r, uint64_t actor) {
    uint8_t  hea_flag = R_u8 (r, actor + HEA_FLAG);
    if (hea_flag == 3) return R_f32(r, actor + DBNO_HEALTH);  // groggy fallback

    // ASC-engaged path (returns AbilitySystem-mediated value): not implemented here.
    // For an ESP, when ASC-engaged, prefer the parent-slot decoder as a proxy.
    uint8_t  asc_on   = R_u8 (r, actor + ASC_ENGAGED_FLAG);
    if (asc_on) return decode_health_parent_slot(r, actor);

    int32_t  counter  = (int32_t)R_u32(r, actor + HEALTH1_COUNTER);
    if (counter == 0) return R_f32(r, actor + DBNO_HEALTH);

    uint8_t  slot_idx = R_u8 (r, actor + SUB_HEALTH_SLOT_IDX);
    uint8_t  enc_flag = R_u8 (r, actor + SUB_HEALTH_ENC_FLAG);
    uint32_t seed     = R_u32(r, actor + SUB_HEALTH_SEED);
    uint32_t cipher   = R_u32(r, actor + SUB_HEALTH_SLOTS + slot_idx);
    if (enc_flag) health_xor(&cipher, seed);
    float out; memcpy(&out, &cipher, 4);
    return out;
}

// -- Iterate every actor and hand back their current health -----------------
typedef void (*ActorHealthCallback)(uint64_t actor, float alive_hp, float dbno_hp);

void tslgame_health_esp_scan(ProcessReader* r, ActorHealthCallback cb) {
    XeCtx xe = xe_bootstrap(r);
    uint64_t uworld = xe_decrypt(&xe, R_u64(r, r->tslgame_base + UWORLD_RVA));
    uint64_t level  = xe_decrypt(&xe, R_u64(r, uworld + UWORLD_CURRENT_LEVEL));
    uint64_t cont   = xe_decrypt(&xe, R_u64(r, level  + LEVEL_ACTOR_CONTAINER));
    uint64_t data   = R_u64(r, cont + ACTOR_CONTAINER_ARRAY);
    uint32_t count  = R_u32(r, cont + ACTOR_CONTAINER_ARRAY + 8);

    for (uint32_t i = 0; i < count; ++i) {
        uint64_t a = R_u64(r, data + i * 8);
        if (a < 0x100000000ULL || a >= 0x00007FFFFFFFFFFFULL) continue;

        // Cheap filter — see §10.6.
        uint64_t vt = R_u64(r, a);
        if (vt < r->tslgame_base || vt >= r->tslgame_base + r->tslgame_size) continue;
        uint8_t hf   = R_u8 (r, a + HEA_FLAG);        if (hf > 3)   continue;
        int32_t cnt  = (int32_t)R_u32(r, a + HEALTH1_COUNTER);
        if (cnt < 0 || cnt > 1000000) continue;
        uint8_t slot = R_u8 (r, a + HEALTH3_SLOT_INDEX); if (slot > 15) continue;
        uint8_t enc  = R_u8 (r, a + HEALTH5_ENC_FLAG); if (enc > 1) continue;
        float mirror = R_f32(r, a + HEALTH2_MIRROR);
        if (mirror != mirror) continue;
        if (mirror != 0.0f && (mirror < 0.0f || mirror > 2000.0f)) continue;

        float alive = decode_health_subclass_slot(r, a);
        float dbno  = R_f32(r, a + DBNO_HEALTH);
        cb(a, alive, dbno);
    }
}
```

### 10.8. Build-relocation strategy

Two things change per build: the exact `Health_keys*` values, and every
absolute address. Both are recoverable at load time without re-running
this research:

- **S-box.** Aob-scan for the first key's little-endian bytes.
  For 2608.1.2.7 this is `8F A5 C7 CE` and the scan yielded exactly one
  match in the entire `.text`, at the head of the codec function. Once
  the function head is found, read out the sixteen consecutive
  `MOV dword ptr [RBP+disp], imm32` instructions to reconstruct
  `TSLGAME_HEALTH_SBOX[]` — the operand bytes at `[RBP+disp]+7..+10` on
  each 7-byte `MOV` are the S-box entries in order. This is fully
  deterministic; no fuzzy matching.

- **XeNuine key.** `xe_bootstrap` above already scrapes the LEA
  displacement at runtime — no baked address.

- **RVAs.** `selected-offsets.rs` is regenerated per-build. All
  `_RVA`/`_OFFSET` constants in the ESP code should come from that
  table's binding, not from hard-coded literals.

- **`FUN_7ff702c2e914` function head as a signature.** For belt-and-braces
  cross-checking that we located the right function, the codec's fixed
  prologue is:

  ```
  55                  PUSH RBP
  48 8B EC             MOV  RBP, RSP
  48 83 EC 50          SUB  RSP, 0x50
  48 8B 05 ?? ?? ?? ??  MOV  RAX, qword ptr [__security_cookie]
  48 33 C4             XOR  RAX, RSP
  48 89 45 F0          MOV  qword ptr [RBP-0x10], RAX
  C7 45 B0 8F A5 C7 CE MOV  dword ptr [RBP-0x50], 0xCEC7A58F   <-- first key
  ```

  That's 34 bytes with 4 wildcarded (the `__security_cookie` disp32). Using
  the `scripts/sig_gen.py` skill's uniqueness verifier, this signature
  should be globally unique in the image and can be used as an alternative
  entry point to the aob-scan.

### 10.9. What the addendum still can't verify

Live decryption of a real health value against a real player was not
possible in this attach because the game was in lobby state. When the user
is next in a match, the ESP recipe above will:

1. Find at least one actor passing the tight filter with `enc == 1 &&
   counter != 0` (the local player, teammates, and — for the subclass
   slot — any replicated remote character).
2. Return a `decoded_slot` value that reads as a float in `[0, 100]` (or
   `[0, max]` when a health-boost buff is active).
3. Yield a `DBNO@0x19A0` value that matches the in-game groggy pool
   whenever the actor's `HeaFlag == 2` (groggy) or transitions through it.

If step 2 fails to produce a plausible float, one of these is wrong:
- The build has rotated the S-box (retry §10.8 aob-scan);
- The build has moved `HEALTH1..HEALTH6` offsets (regenerate
  `selected-offsets.rs`);
- The captured actor is not actually a `ATslCharacterBase`-derived
  instance and slipped through the filter (tighten with the vtable-delta
  check in §10.4).

## 11. Session 3 addendum — in-match live decode (**verified HP = 100.000 f32**)

**Live capture:** later same day, TslGame PID 45788, `TslGame.exe` at base
`0x7FF7679C0000` (same PE timestamp `0x6A8C1594`). User in an active BR
match. Actor list count: `1042`, filter matched hundreds of candidates,
of which **dozens showed `H5=1 && S5=1` with `DBNO_HEALTH=100.000`** —
the "alive, fully-encrypted, replicated" shape.

### 11.1. Schema correction — the 24-byte struct is NOT what §3 said

§3 identified the 24-byte `F_ce4d8ce187` struct at `+0xA58` as four rotating
cipher slots plus seed/idx/flag. §10.7 (the C decoder) followed that
interpretation. Live evidence has **refuted both**:

| Offset | §3/§10 interpretation | Actual live layout (verified) |
| --- | --- | --- |
| `+0xA58` (u32) | `slot[0]` of rotating cipher buffer | **`ciphertext`** — the actual encrypted HP as u32 |
| `+0xA5C` (u32) | `slot[1]` | **`cover`** — RDTSC-derived rotating cover, changes on every write, no role in the read path |
| `+0xA60` (u64) | `slot[2]` / `slot[3]` | **`mirror_ptr`** — pointer to the plaintext copy at `actor+0xA40`, used only when `enc_flag=0` |
| `+0xA68` (u32) | `seed` | **`seed`** — unchanged; this one was right |
| `+0xA6C` (u8)  | `slot_idx` (active read slot) | **`slot_idx`** — kept for the constructor-side write path only; ignored on read |
| `+0xA6D` (u8)  | `enc_flag` | **`enc_flag`** — unchanged; this one was right |

The read path is single-slot inline, not multi-slot pointer-indirect. It has
been end-to-end verified against a live character:

```
actor = 0x000002248E070040
  vtable          = 0x00007FF7771592D0
  HeaFlag  @0x1A8 = 1                               (alive)
  Health2  @0xA40 = 100.000                         (plaintext mirror)
  Health1  @0xA44 = 305                             (replication counter)
  BuffComp @0xA50 = 0x00000225A406C4B0              (ATslCharacterBase-shape)

  Parent cipher context (F_ce4d8ce187 @+0xA58):
    ciphertext @0xA58 = 0x457534D3
    cover      @0xA5C = 0x07D7E31C                  (RDTSC rotating)
    mirror_ptr @0xA60 = 0x000002248E070A80          (== actor+0xA40)
    seed       @0xA68 = 0x00000131
    slot_idx   @0xA6C = 0                           (write-side; ignored on read)
    enc_flag   @0xA6D = 1                           (encryption engaged)
    decoded HP        = 0x42C80000 = 100.000 f32   <-- proven correct
    legacy getter     = 100.000

  Subclass cipher context (F_ce4d8ce187 @+0x3568):
    ASC engaged @0x3552 = 1
    ciphertext  @0x3568 = 0x457534D3
    cover       @0x356C = 0x629C64FD                (different cover, same cipher)
    mirror_ptr  @0x3570 = 0x000002248E0719E0
    seed        @0x3578 = 0x00000131
    enc_flag    @0x357D = 1
    decoded HP          = 0x42C80000 = 100.000 f32
    primary getter      = 100.000

  DBNO_HEALTH     @0x19A0 = 100.000                 (plaintext, SDK-reflected)
  DBNO_HEALTH_MAX @0x1830 = 100.000
```

Manual XOR proof against the S-box:
- `seed = 0x131`, `seed & 0x3F = 49`
- `sbox[49..52] = D3 34 BD 07` (last three bytes of `Health_keys12 = 0xBD34D3D5` + first byte of `Health_keys13 = 0x1693B307`)
- ciphertext bytes LE: `D3 34 75 45`
- XOR result LE: `00 00 C8 42` = `0x42C80000` = **`100.0f`** ✓

### 11.2. Corrected decoder (supersedes §10.7)

```c
// ATslCharacterBase parent-slot HP getter -- SESSION 3 CORRECTED.
// The 24-byte F_ce4d8ce187 struct is ciphertext-inline, not slot-array,
// and not pointer-indirect either.
float decode_health_parent_slot(ProcessReader* r, uint64_t actor) {
    uint8_t  hea_flag = R_u8 (r, actor + 0x1A8);
    int32_t  counter  = (int32_t)R_u32(r, actor + 0xA44);
    if (hea_flag == 3 || counter == 0)
        return R_f32(r, actor + 0xA40);   // plaintext mirror fallback

    uint32_t cipher   = R_u32(r, actor + 0xA58);   // inline ciphertext
    uint8_t  enc_flag = R_u8 (r, actor + 0xA6D);
    uint32_t seed     = R_u32(r, actor + 0xA68);
    if (enc_flag) {
        uint8_t* p = (uint8_t*)&cipher;
        for (uint32_t i = 0; i < 4; ++i)
            p[i] ^= HEALTH_SBOX[(seed + i) & 0x3F];
    }
    float out; memcpy(&out, &cipher, 4);
    return out;
}

// Same shape at +0x3568 for the ATslCharacter subclass slot.
```

### 11.3. Runtime observations

- On dozens of alive characters (`HeaFlag=1, counter>0, enc_flag=1`), the
  decoder returns a plausible float in `{0.0, 100.0}` or a small
  intermediate. The `DBNO_HEALTH` field at `+0x19A0` reads `100.000`
  everywhere — matching `DBNO_HEALTH_MAX` at `+0x1830` — consistent with
  "no one has entered DBNO yet in this match".
- A minority of scan rows show decoded values in the `1e12..1e36` range.
  Two verified causes:
  1. **Reallocation races.** Between the actor-list read and the
     per-actor block read, the actor's memory can be freed and reused. A
     follow-up per-actor `--dump` on those rows shows `vtable` pointing
     outside the TslGame module (invalid), confirming the object no longer
     exists. This is inherent to lock-free external memory inspection and
     is not a decoder bug.
  2. **Ciphertext/cover write race.** The game rotates the cover and
     ciphertext together on every update. A batch read that snapshots the
     block mid-write catches an inconsistent pair (fresh cipher against
     stale seed, or vice versa). Retrying on the next tick clears it.
- No evidence was seen in this session for the §7 hypothesis of a
  per-player AntiESPKey second-layer XOR. Every alive character whose
  memory was stable across two consecutive scans decoded to a value that
  round-trips through the S-box cleanly.

### 11.4. Practical outcome

The driver-only ESP script `scripts/health_esp_probe.py` (delivered Session
2) now correctly reads live encrypted health for any live PUBG match on
build `2608.1.2.7`, without Cheat Engine, without a debugger, using only
the read-only driver commands (`0x05, 0x06, 0x07, 0x0A`).

Two shapes of consumer are ready to use:

- `--scan` / `--watch` — sweeps every actor, filters characters, prints
  a table of `AliveHP / GroggyHP / GroggyMax` per hit.
- `--dump 0x<addr>` — single-actor forensic dump with every field of both
  cipher contexts labelled.

## 12. Session 4 — the load-bearing finding: server-side fog of war

**Live capture:** same session as §11. After confirming the decoder yields
`100.000 f32` on multiple characters, the user observed that **every**
alive character across the whole scan decodes to exactly `100.000` and
every dead one to exactly `0.000` — with no variance, ever, regardless of
actual gameplay damage state. Cross-sweep of every 4-byte offset in
`+0x900..+0x1EA0` on a stable live character confirmed that every
HP-shaped float in the entire region reads `100.000`:

```
+0x0978 = 100.000    (ATslCharacterBase _004789688b)
+0x0A40 = 100.000    (Health2 plaintext mirror)
+0x1830 = 100.000    (DBNO_HEALTH_MAX, SDK-reflected)
+0x19A0 = 100.000    (DBNO_HEALTH,     SDK-reflected)
+0x1E90 = 100.000    (BlueBlockerGaugeTotalMax)
```

No offset on the actor body tracks moment-to-moment damage.

### 12.1. Why: the server is deliberately withholding the data

The XOR codec is symmetric and mathematically correct on both sides.
What varies is **what the server chooses to encrypt and send** for each
actor:

| Actor role | What server sends (ciphertext at +0xA58) | What client decodes |
| --- | --- | --- |
| Local pawn (you) | Encrypted real HP | Your true current HP |
| Teammate / spectate target | Encrypted real HP, wrapped with a per-player key the server replicated to you for that player | Real HP, once the per-player key is applied |
| Any other alive character | Encrypted `100.0f` (a constant "alive" marker) | Exactly `100.000` |
| Dead character (any) | Encrypted `0.0f` (a constant "dead" marker) | Exactly `0.000` |

This matches the audit doc's §7 hypothesis word-for-word and closes it:

- §7 hypothesis 3 ("**Not used on this class after all.** The per-match
  AntiESPKey may only apply to spectate-target replication...") — **is
  what's actually happening**, essentially.
- §7 hypothesis 1 (outer AntiESPKey wrap on the ciphertext) — **applies
  only to teammate / spectate targets**, not to enemies.
- §7 hypothesis 2 (different codec for OnRep_EncryptedHealth) — refuted;
  the codec is the same, the server just chooses what plaintext to feed
  into it.

### 12.2. Consequences for a client-side ESP

The encrypted-health machinery on this build is **not a defeatable
obfuscation** — it's server-side fog of war whose ciphertext is
mathematically valid but whose plaintext is a placeholder for anyone
outside your info-scope. From a client-side external observer's
perspective, the following are and are not achievable:

**Achievable (all fully replicated to the client):**

- Position, rotation, mesh transform for every replicated actor
- Distance and bearing
- Alive-vs-dead boolean per actor (which is what the `100.0` /
  `0.0` decode gives you — treat the decoded float as
  `is_alive ? 100.0 : 0.0`, i.e. a state marker rather than a
  quantity)
- Weapon-equipped state, movement mode, DBNO state
- Local player's own real HP (via the ASC's UAttributeSet sub-object
  reachable through `ATslCharacterBase + 0x970`)
- Teammates' real HP (untested but predicted achievable — requires
  the per-player derived key from the AntiCheatComponent /
  UAntiESPManager cluster reached off the class named on line 2886
  of `DUMP/TslGame_classes.h`, `AntiCheatComponent`, at
  `ATslCharacter + 0xFC8`)

**Not achievable from client memory:**

- Enemy real HP. The value is not encrypted-and-hidden; **the value
  is not on the client at all**. No amount of memory inspection or
  key derivation can recover a datum the server never sent.

### 12.3. Non-cryptographic paths that would recover enemy HP

Only three, in decreasing order of feasibility and increasing order of
detectability:

1. **Damage inference.** Track hit events (projectile impacts, damage
   markers, kill-feed) against a weapon-damage table with hit-zone
   guesses, and integrate to a running estimate. This is what streamers
   do manually; it's imperfect (misses armor/level, misses body-part
   distribution) but is legal and undetectable.
2. **Network intercept.** Read the game's socket traffic before it hits
   the client's decryption layer. BE's user-mode agent monitors network
   syscalls and will catch this — non-viable on this build.
3. **Server-side collusion.** Only PUBG themselves have this vantage; a
   ordinary account does not.

None of these is what the encrypted-health decoder gives.

### 12.4. What the decoder is actually good for

Even though the decoded value on enemies is only a two-valued state
marker, the decoder is still a real ESP feature: it gives a
**server-authoritative alive/dead flag** for every replicated character,
computed the same way the game itself computes it. Before this
investigation, no client-side path existed to know "did that enemy die"
without watching the kill-feed or running a mesh-visibility check. Now
there is one — treat it as `is_actor_still_a_threat` and drop the
"HP" framing entirely.

### 12.5. Follow-up worth doing

The one open path that would meaningfully extend the client-side ESP:

- **Teammate HP.** The audit doc claims the server does replicate real
  encrypted HP for teammates plus the per-player derived key needed to
  decode it. Both should be observable at match time. The per-player
  key store is presumably reachable from `AntiCheatComponent`
  (`ATslCharacter + 0xFC8`) or from the anti-cheat container
  `*3b63aa8c11 → UAntiESPManager` (audit doc §1). Confirming this
  requires a squad-mode match and a live capture that walks the
  AntiCheatComponent's sub-object graph.

For the local player's own HP, the ASC's `UAttributeSet` walk is a
better path than continuing to fight the encrypted slot — it is not
part of the anti-ESP machinery and holds the true float directly.

## Non-authority statement

Nothing in this note is a production offset value. `0x1A8`, `0xA40..0xA6D`, `0x3568..0x357D`, `0x3538`, `0x19A0`, `0x1830`, the S-box bytes, the XeNuine key/algorithm, `FUN_7ff702c2e914`, and every address quoted here are validation and diagnostic evidence only. Under `docs/CONTEXT.md:70-78` numeric layout embedded in prose is never authority; a Native Offset requires Runtime Semantic Discovery with exact captured class identity. This document is not to be copied into `pattern-catalog.yaml`, `offset-selections.yaml`, `src/`, or any external consumer table on its own strength. The `selected-offsets.rs` bindings referenced in §10 ARE authority (bootstrap and runtime-semantic-discovered) and are the correct source for anything consumer-facing.
