# Health-encryption runtime provenance and mode selector

**Date:** 2026-08-03

**Scope:** Follow-up to [`health-offset-mode-boundary-20260803.md`](../../../external/docs/research/health-offset-mode-boundary-20260803.md), using the confirmed DEV process through read-only Cheat Engine access and the matching current-build Ghidra project. No target memory or code was written, patched, executed, paused, or breakpointed.

## Executive finding

The supplied legacy health layout and all sixteen supplied health keys are
present in the current build. The earlier reflection-only conclusion that they
were unsupported was too conservative and is superseded by this native trace.

More importantly, the current `ATslCharacter` health getter contains an
explicit representation selector:

```text
ATslCharacter + 0x3502 == 0
    -> legacy/base health path
       +0x978, +0x990, +0x998, +0x9A8, +0x9AC, +0x9AD
       64-byte static XOR table (the supplied Health_keys0..15)

ATslCharacter + 0x3502 != 0, on a non-authority instance
    -> alternate character health path
       64-bit payload at +0x3508
       per-context key material at context + 0xF60
       four-round 32-bit transform
```

The selector at `+0x3502` is registered with replication condition `1`
(`COND_InitialOnly`). The legacy generation/gate at inherited `+0x978` is also
registered `COND_InitialOnly`. The legacy encrypted blob at inherited `+0x998`
and the alternate payload at character `+0x3508` are registered with condition
`0` (`COND_None`).

This supplies a concrete explanation for “works in public gameplay, fails in
BR”: the same consumer can be correct when `+0x3502 == 0` and wrong when the
server initializes that actor with `+0x3502 != 0`. A direct-write trace further
shows that the server sources this byte from an authoritative game-mode flag.
The current attachment is in a lobby with no gameplay character, so this pass
does **not** yet prove that public maps to `0` and BR maps to `1`; it proves that
the exact-build code has a game-mode-controlled switch and two incompatible
decoders.

## Exact-build and runtime parity

The analyzed and live images have PE timestamp `0x6A6366E0` and image size
`0x19E44000`. Sampled native function bytes match at corresponding RVAs.

| Artifact | Identity |
|---|---|
| Ghidra program | `TslGame:/current-6A6366E0/TslGame_dump.exe`, image base `0x7FF61BF60000` |
| Ghidra source | `E:/E-Xenon/test-external/Dumper/target/version-refresh-6A6366E0/TslGame_dump.exe` |
| Live process | `TslGame.exe`, PID `41568` during this trace, image base `0x7FF7765A0000` |
| Steam executable SHA-256 | `E1D502EA26B6B2611966B4399556ED00AD35353C72D419668C236D0000432280` |
| Dump SHA-256 | `21ED094217403FFEA8C843A9CD13F9BB4C5EA740D7E2C935E70AC9AB2F540EEA` |

The file hashes differ because the Ghidra input is a process dump. Timestamp,
image size, and matching code bytes are the relevant correlation evidence.

## Legacy health path: supplied layout is validated

Current-build native getter `FUN_7ff628e9bf18` has the following effective
behavior (analyst pseudocode, with 32-bit float bit interpretation):

```cpp
float get_legacy_health(ATslCharacterBase* actor) {
    if (actor->Role == ROLE_Authority || actor->field_978 == 0)
        return actor->plain_or_cached_health_990;

    uint8_t offset = actor->field_9AC;
    uint32_t bits = read_u32(actor + 0x998 + offset);

    if (actor->field_9AD != 0) {
        uint32_t start = actor->field_9A8;
        for (uint32_t i = 0; i != 4; ++i)
            byte(bits, i) ^= health_key_bytes[(start + i) & 0x3F];
    }
    return bit_cast<float>(bits);
}
```

The owner-qualified meanings supported by direct code are:

| Supplied field | Current-build native use |
|---|---|
| `HeaFlag = 0x230` | `AActor::Role`; value `1` is `ROLE_SimulatedProxy`, value `3` is `ROLE_Authority`. It gates network-role behavior but is not secret key material. |
| `Health1 = 0x978` | Nonzero legacy-health/generation gate; also compared with a process global during replication update. Registered `COND_InitialOnly`. |
| `Health2 = 0x990` | Plain/cached health returned for authority or when the legacy gate is zero; used as the prior-value comparison in the update path. |
| `Health3 = 0x9AC` | Byte offset selecting one four-byte slot within the blob at `+0x998`. |
| `Health4 = 0x998` | Base of the replicated opaque 0x18-byte legacy blob. Registered `COND_None`. |
| `Health5 = 0x9AD` | Nonzero means apply the four-byte static-table XOR transform. |
| `Health6 = 0x9A8` | Starting byte index into the 64-byte table, wrapped with `& 0x3F`. |
| `+0x988` | Last encrypted snapshot/copy used by the notify/update path; not part of the supplied six fields. |

The constructor at `FUN_7ff61c4866d8` independently initializes these exact
members, writes the initial health word into `+0x998 + selector`, and maintains
the `+0x988`/`+0x998` snapshots. `FUN_7ff61c8ce158` performs the corresponding
change detection and notification.

### Exact static key table

`FUN_7ff61cb9b750` constructs the following 64 bytes and XORs four consecutive
bytes beginning at `Health6`, wrapping at 64 bytes. Grouped as the supplied
little-endian 32-bit constants, they are an exact match:

```text
CEC7A590 9B63B26A CA150EA5 6A38488D
0A911D0A 23DDA248 09458DC8 A521B921
0BA27A58 B0EF6A87 E2757FB9 878ADB16
BD0AAFD5 6A938D07 8D099E38 EDD82AB0
```

This table is not merely a reflection/name coincidence: the native getter
passes the selected four-byte health word and `actor + 0x9A8` value to this
routine. It also matches all sixteen entries in
[`Dumper/target_offset.txt`](../../target_offset.txt). The altered
key values in [`new_offset.txt`](../../../external/new_offset.txt) do **not** match this
current-build native table and should not replace it for build `0x6A6366E0`.

## Alternate health path selected by `+0x3502`

The analyst-labeled function `GetEncryptedHealthModeAware` at static
`0x7FF61C54F98F` is the decisive dispatcher. Its code behaves as follows:

```text
if Role == ROLE_Authority or byte[actor + 0x3502] == 0:
    use FUN_7ff628e9bf18 (legacy static-table getter)
else:
    resolve a context object
    decode qword[actor + 0x3508] using qword[context + 0xF60]
```

The generated SDK places these fields at the end of
[`ATslCharacter`](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L3348):

```text
+0x3500 bool        state flag used when alternate representation is selected
+0x3501 bool        DBNO-state flag used by the alternate representation
+0x3502 bool        legacy-versus-alternate representation selector
+0x3508 uint64_t    alternate encrypted health payload
+0x3510 8 bytes     unreflected/shadow storage read by the health RepNotify
+0x3518 0x18 bytes  DBNO legacy blob
+0x3528 uint32_t    DBNO static-table start index
+0x352C uint8_t     DBNO slot offset
+0x352D bool        DBNO static-table encryption flag
+0x3538 uint64_t    alternate encrypted DBNO payload
```

The class default object has `+0x3502 == 0`, as do the inspected native
character subclass CDOs. That does not settle live mode behavior because the
field is initial-only replicated and can be assigned by the server per actor.

### Selector origin: authoritative game-mode configuration

A read-only executable scan found one direct byte write to `actor + 0x3502`,
inside `FUN_7ff628c19070`:

```text
context object -> GetWorld()
               -> UWorld::AuthorityGameMode at +0x9C8
               -> byte[ATslGameModeBase + 0xF64]
               -> actor byte +0x3502
```

The called helper `FUN_7ff628b8bc50` performs the `GetWorld()` call, reads the
authority-game-mode pointer at `UWorld + 0x9C8`, and returns whether the byte at
that game mode's `+0xF64` is nonzero. The SDK places opaque bool
`_4b7038cf1d` at exactly `ATslGameModeBase + 0xF64`
([`TslGame_classes.h`](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h#L5160))
and `AuthorityGameMode` at `UWorld + 0x9C8`
([`Engine_classes.h`](../../output/2607.1.2.3/DUMP_CANONICAL/Engine_classes.h#L9518)).

This changes the selector interpretation from a generic actor toggle to a
game-mode-sourced encryption-mode flag. The exact public/BR values still need
one live actor sample because the flag's generated name is opaque and the
lobby has no gameplay character.

As a control observation, the live `UWorld + 0x9C8` pointer resolves to the
FName `TSLLobbyGameMode_C`; bytes `+0xF60..+0xF67` on that instance are all
zero, including selector source `+0xF64`. This agrees with the zero default but
does not substitute for a public or BR match sample.

### Alternate 64-bit decoder

The normal-client context branch is now resolved one step further. Helper
`FUN_7ff61c54fc68(actor)` reads the reflected
`TEncryptedObjectPtr<APlayerState>` at `ATslCharacter + 0xF98`. Depending on a
process-global dispatcher state, it either invokes the common/keyed Xe decoder
or applies a field-specific inline two-half fallback, then validates the result
as a `TslPlayerStateBase` and returns it as the decoder context. The live BR
capture below selected the common-Xe form. The decoder key is therefore
normally `decoded_player_state + 0xF60`. The broader resolver retains
special/fallback branches through `+0xF88`, inherited `AActor::PlayerState` at
`+0x438`, and remote-pawn state; raw evidence for those branches should still
be preserved when `+0xF98` is unavailable.

`FUN_7ff61c54fe74` accepts the 64-bit payload and reads a 64-bit key from
`context + 0xF60`. If the key is zero it returns no value. Otherwise, with all
arithmetic wrapping at 32 bits:

```cpp
uint32_t decode_alt(uint64_t cipher, uint64_t key) {
    uint32_t c0 = uint32_t(cipher);
    uint32_t c1 = uint32_t(cipher >> 32);
    uint32_t k0 = uint32_t(key);
    uint32_t k1 = uint32_t(key >> 32);

    uint32_t acc = rol32(k1, 5) + (c1 ^ k0);
    for (uint32_t round = 0; round != 4; ++round) {
        acc = (rol32(acc, 7) ^ acc) + ((c1 << round) ^ k0);
        acc = (rol32(acc, 13) ^ acc) + (rol32(c1, round + 1) ^ k1);
    }
    return acc ^ c0; // IEEE-754 float bits
}
```

The `OnRep_EncryptedHealth` native body was reached from the live UFunction
object and its virtual dispatch slot. It decodes `+0x3510` when that shadow
value is nonzero, otherwise `+0x3508`, invokes the health-change virtual, and
copies the current `+0x3508` payload into inherited snapshot `+0x988`.

The DBNO getter `FUN_7ff628c1b664` uses the same `+0x3502` selector: the zero
case reads the `+0x3518` blob and applies the same 64-byte static table using
`+0x3528/+0x352C/+0x352D`; the nonzero case decodes the 64-bit payload at
`+0x3538` with the alternate decoder.

## Replication provenance

Two current-build replication builders bind the private storage to the
classes and conditions:

### `ATslCharacterBase` builder `FUN_7ff628e9c4ac`

- `_ff8e119ec7` at `+0x978`: condition `1` (`COND_InitialOnly`).
- `_43d0d982d4` at `+0x998`: condition `0` (`COND_None`).
- `_cd668b419f` at `+0xA58`: condition `0` (`COND_None`).

This is direct native provenance for the inherited legacy layout. The SDK's
opaque generated names hid the semantic relationship; they did not mean that
the storage was unused.

### `ATslCharacter` builder `FUN_7ff628c1fa38`

- `_abb831717b` at `+0x3502`: condition `1` (`COND_InitialOnly`).
- `_7ffc15bbe1` at `+0x3500`: condition `0` (`COND_None`).
- `_cde17b37da` at `+0x3501`: condition `0` (`COND_None`).
- `_0068a7de83` at `+0x3508`: condition `0` (`COND_None`).
- `_3c5680aa5b` at `+0x3518`: condition `0` (`COND_None`).

Separately, this builder registers `BitContainerSkipOwnerValue` with condition
`3` (`COND_SkipOwner`). That remains evidence for the bit container only; the
health payloads above are observed under `COND_None`, not `COND_SkipOwner`.

The condition constants are defined in
[`CoreUObject_struct.h`](../../output/2607.1.2.3/DUMP_CANONICAL/CoreUObject_struct.h#L33-L43).

## Live UFunction-to-native trace

The validated GNames/GObjects walk found the current live UFunction objects:

| UFunction | GObjects item | Live UFunction object | Native dispatch |
|---|---:|---:|---:|
| `OnRep_HealthMax` | 35398 | `0x2C2343041D0` | live `0x7FF7839F794C` |
| `OnRep_EncryptedDBNOHealth` | 37173 | `0x2C234358500` | live `0x7FF777380614` |
| `OnRep_EncryptedHealth` | 37278 | `0x2C23435E450` | live `0x7FF776F0E530` |

The first dispatch is a virtual thunk through vtable slot `+0x978`; the base
CDO implementation is a no-op while `ATslCharacter` overrides the slot. The
encrypted-health thunk dispatches through slot `+0x1250`, whose
`ATslCharacter` CDO target is live `0x7FF776F0E548` (static
`0x7FF61C8CE548`). The DBNO UFunction reaches static
`FUN_7ff61c8cdf3c`, which mostly propagates controller/UI/state changes rather
than implementing either numeric decoder.

The Ghidra functions created during this analysis (`GetEncryptedHealthModeAware`,
`GetModeHealthStateFlag`, and `OnRep_EncryptedHealth_native`) are analyst labels,
not recovered game symbols.

## Common pointer decoder and live lifecycle

The current `XENUINE_DECRYPT` storage points to a mapped
`PAGE_EXECUTE_READ` thunk outside `TslGame.exe`. Read-only disassembly and a
local arithmetic reimplementation resolve UWorld, GObjects, and the three-stage
GNames chain. No target code was called or copied.

The resolved current level has 129 actors and is a lobby world. It includes
`TSLLobbyGameMode_C`, `TslEntryPlayerController`, `SpectatorPawn`, and display
`LobbyCharacter*` objects, but no gameplay `ATslCharacter` or `ATeam`. Both
entry-controller pawn fields are null. Therefore no live actor sample exists
yet for reading `+0x3502` and comparing public versus BR.

## Corrected public-versus-BR hypothesis

The exact-build code now supports this ordered explanation:

1. A non-authority actor with selector `+0x3502 == 0` uses the supplied legacy
   offsets and exact sixteen-key table.
2. A non-authority actor with selector `+0x3502 != 0` uses the 64-bit alternate
   payload and per-context key; applying the legacy table must fail.
3. `ATeam +0x450/+0x454` remains a third, compact summary/proxy path and can
   make a public-mode consumer appear to work independently of either private
   character decoder.
4. `UTslAttributeSet::Damage/MaxHP` and mode buffs can still modify effective
   health, but they are not needed to explain the decoder mismatch now visible
   in the character getter itself.

Items 1-2 are high-confidence native findings. The BR-to-alternate half is now
confirmed by the live capture below; a corresponding public-gameplay actor
sample is still required to confirm the public-to-legacy half.

## First live BR capture

Read-only capture
[`health-probe-20260802T200434Z.jsonl`](../../../external/captures/health/health-probe-20260802T200434Z.jsonl)
establishes the BR half of that mapping for the exact build. It contains 299
samples over approximately 158 seconds. The initial lobby resolved
`TSLLobbyGameMode_C` and authoritative source flag `0`. At sequence 258 the BR
local pawn appeared with role `2` and selector `+0x3502 == 1`.

The following 42 BR samples contain 552 character observations across 16
unique `PlayerMale_A_C`/`PlayerFemale_A_C` actors: 510 simulated-proxy rows
(`Role == 1`) and 42 local-pawn rows (`Role == 2`). Every one of those 552 rows
has selector `1`; none has selector `0`. This is direct runtime confirmation
that the sampled BR session selects the alternate per-PlayerState health
representation for both the local and observed remote characters.

The local BR pawn remained at the captured legacy mirror value `100.0` and its
alternate payload remained `0x3C4851F0CDEFF911` throughout those 42 samples,
so this run contains no damage transition. The first probe revision preserved
the raw `+0xF98` value (`0xA3C6D2FB802D0913`) but tried only the inline fallback
codec; the session's captured common-Xe recipe instead resolves it to valid
PlayerState candidate `0x26100A330D0`. Because the first revision did not then
read `PlayerState + 0xF60`, the final alternate plaintext cannot be recovered
from this file alone. The packaged probe has been corrected to try the live
common-Xe branch first and retain the inline codec as fallback. The second
capture below records the missing key and validates the numeric alternate
decoder across multiple health changes.

## Second live dual-path and damage capture

Read-only capture
[`health-probe-20260802T202824Z.jsonl`](../../../external/captures/health/health-probe-20260802T202824Z.jsonl)
(SHA-256 `D9E3FA5905689BEC787661B2E8B89F640043E431755CB123E10898E44B73B6C1`)
contains 1,877 contiguous, valid JSON samples over 635.778 seconds. Its
connection record matches PE timestamp `0x6A6366E0`, image size `0x19E44000`,
and records `src/game/decrypt.rs::StateDecrypt` as the common-pointer decoder.

The capture contains two stable character worlds with opposite selectors. In
sequences 64-242, 2,778 of 2,778 valid character observations across 18 unique
actors have selector `0` and select `legacy_static_table`; 2,599 rows are
simulated proxies and 179 are the local pawn. The local pawn's static-table
result changes from `100.0` through sequence 220 to `16.400002` at sequences
221-222 and `1.0` at sequences 223-242. During the same interval its alternate
payload and `PlayerState + 0xF60` key are zero, while the direct/plain mirror
stays `100.0`. This is live end-to-end evidence for the selector-zero branch.
The world did not expose a reliable game-mode name, so it must not yet be
described as a confirmed public-mode mapping.

In the stable BR world at sequences 378-1844, 22,610 valid observations across
48 unique actors all have selector `1` and select
`alternate_player_state_key`: 21,161 simulated-proxy rows and 1,449 local-pawn
rows. Twelve additional records from recycled actor addresses contain
impossible role/state/selector bytes and are lifecycle-race evidence, not
additional health modes. The local character `0x266C90CC010` resolves
`ATslCharacter + 0xF98` through the `common_xe` codec to PlayerState
`0x26712510100`; its key at `PlayerState + 0xF60` remains
`0xB7C5F9EF49547CBD` for all 1,449 decodable local samples.

That fixed key and the changing qword at character `+0x3508` produce this
local timeline with the recovered four-round transform:

| Sequence(s) | Cipher at `+0x3508` | Decoded float |
|---|---:|---:|
| 378-1752 | `0x3C167C752E3C6581` | `100.0` |
| 1753-1758 | `0x6173A85D5C87C2DE` | `86.807655` |
| 1759-1761 | `0x47B38A2AD22EE49A` | `59.112373` |
| 1762-1824 | six successive payloads | healing steps from `60.112373` to `67.11237` |
| 1825 | `0x7E0A040427E82C31` | `34.595894` |
| 1826 | `0x0A1DBC0733F428C3` | `4.0805397` |

The local legacy static-table result, direct/plain float, reflected health,
and reflected max-health all remain `100.0` throughout those BR changes. At
sequence 1827 the controller's pawn pointer clears, the character role changes
from `2` to `1`, and the PlayerState context/key becomes unavailable; therefore
the capture cannot show an encrypted numeric zero after that terminal
transition. This is consistent with a death/despawn transition, but that label
is an inference rather than a directly captured field.

The second capture closes the central decoder question: on a client, the
replicated selector chooses which representation is live. Selector zero makes
the legacy static-table value change while the alternate material is absent;
selector one makes the `+0x3508`/PlayerState-key value change while the legacy
and reflected mirrors are stale. Plausible output from both paths, including
multiple damage and healing steps, rules out an accidental constant or a
misidentified offset.

## Next read-only validation

The standalone [`health_probe`](../../../external/src/bin/health_probe/README.md) now
automates this capture without either analysis bridge. It validates the exact
PE build, interprets the live common pointer-decrypt thunk locally, follows the
local pawn, resolves the normal `+0xF98` player-state context, records both
health representations and their raw inputs, and flushes JSONL evidence after
every sample. A lobby preflight resolved the expected build, UWorld, GNames,
129-actor current level, and `TSLLobbyGameMode_C` source flag `0`; it correctly
found no gameplay character in that lobby sample.

The core character decoder validation is complete. Remaining read-only work is
to attach an authoritative game-mode identity to a selector-zero gameplay
world, determine when remote PlayerState `+0xF60` keys are intentionally zero,
and validate the compact `ATeam +0x450/+0x454` proxy against the selected
character value. The selector remains the first discriminator; blind
key/offset substitution is no longer necessary.

## Evidence index

- Previous reflection-only boundary note, now carrying a correction notice:
  [`health-offset-mode-boundary-20260803.md`](../../../external/docs/research/health-offset-mode-boundary-20260803.md).
- Independent build/runtime evidence:
  [`health-runtime-build-cross-validation-20260803.md`](../../../external/docs/research/health-runtime-build-cross-validation-20260803.md).
- Canonical current SDK:
  [`TslGame_classes.h`](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_classes.h) and
  [`TslGame_struct.h`](../../output/2607.1.2.3/DUMP_CANONICAL/TslGame_struct.h).
- Reflection catalog: [`ObjectsDump.txt`](../../output/2607.1.2.3/ObjectsDump.txt).
- Current source adapters, not executed in the target:
  [`src/bin/socket_probe/main.rs`](../../../external/src/bin/socket_probe/main.rs) and
  [`src/game/decrypt.rs`](../../../external/src/game/decrypt.rs).
