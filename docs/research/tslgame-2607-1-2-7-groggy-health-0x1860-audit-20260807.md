# TslGame v2607.1.2.7 `GroggyHealth = 0x1860` identity audit

Date: 2026-08-07

## Result

`0x1860` is an exact, owner-qualified reflected field:
`TslGame::ATslCharacter::DBNOHealth : float`.  It is the current player
character's DBNO (down-but-not-out) health value, not a field named
`GroggyHealth`.  The supplied label should therefore resolve to the already
published `DBNO_HEALTH` identity, rather than create a second alias with a
different semantic name.

The canonical build artifact identifies itself as `v2607.1.2.7`, timestamp
`0x6A705790`, image size `0x19C66000` ([SDK index](../../output/2607.1.2.7/sdk-index.json#L1-L15)).
The direct source declaration is [`ATslCharacter::DBNOHealth`](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L3025).

## Exact player-character relationship

`ATslCharacter` inherits `AMutableCharacter`, which inherits
`ATslCharacterBase`; the source declares the former relationship and its
inherited boundary before the field body
([`ATslCharacter`](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L2836-L2841),
[`AMutableCharacter`](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L1465-L1469)).
Within that single `ATslCharacter` object the health pair is:

| Owner-qualified path | Declared type | Object-relative offset | Relationship to `0x1860` |
|---|---:|---:|---|
| `TslGame::ATslCharacter::DBNOHealth` | `float` | `0x1860` | Exact match; the relevant current value. |
| `TslGame::ATslCharacter::DBNOHealthMax` | `float` | `0x2B08` | Distinct maximum for the same character-side DBNO health concept. |

The maximum's exact declaration is at
[`TslGame_classes.h:3281`](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L3281).
The first field follows a `0x98` padding span from `0x17C8`, and is followed by
its own `0x4` padding span; it is a field boundary, not an inferred interior
coordinate ([source context](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L3021-L3029)).

The generated artifact already emits exactly that reflection path as
`DBNO_HEALTH = 0x1860`
([generated selection](../../output/2607.1.2.7/selected-offsets.rs#L530)).
The manifest retains the matching source selector
[`TslCharacter::DBNOHealth`](../../offset-selections.yaml#L409-L416).  This
audit now also selects `DBNO_HEALTH_MAX` from the exact
`TslCharacter::DBNOHealthMax` path.  For compatibility with the supplied
legacy terminology, `GROGGY_HEALTH` and `GROGGY_HEALTH_MAX` are separate
selected aliases of those same exact reflected paths; they do not introduce a
numeric fallback or a second semantic identity.

## Current-process code corroboration

Read-only Cheat Engine inspection of the attached `TslGame.exe` process
(`PID 34736`, module base `0x7FF7D2810000`, image size `0x19C66000`) confirms
that the reflected coordinate is used as a scalar `float` field in this
running build.  A bounded executable-module scan for
`F3 0F 10 ?? 60 18 00 00` found eight `movss` reads from `+0x1860`; no AVX
encoding equivalent was present.  The matching store form
`F3 0F 11 ?? 60 18 00 00` has one result at live
`0x7FF7DF50D2A6`, in the CE-nominated function beginning at
`0x7FF7DF50D280`:

```text
movaps xmm6, xmm1
comiss xmm6, [global zero]
movss  [rcx+0x1860], xmm6
seta   al
mov    [rcx+0x3509], al
```

The same function subsequently tests the neighboring `+0x350A` state byte.
Other current-build reads compare the value with zero, subtract damage from
it, and calculate `DBNOHealth / [owner + 0x2B08]`; the latter is the SDK's
`DBNOHealthMax`.  This is independent code-level evidence for the
`ATslCharacter` DBNO-health/value-and-maximum interpretation, without writing
memory, injecting code, or using a debugger.

For a build-local re-location check, CE generated and verified a unique
executable-module locator `F4 48 8D 05 48 8B C4 48 89 58 10`: it matches at
`0x7FF7DF50D27C`, with `+4` yielding the writer entry above.  Treat this as a
version-specific code locator, not as a replacement for the reflected field
selector.

The CE-nominated live entry maps to static address `0x7FF7891CD280` using the
current module-to-Ghidra slide `0x56340000`.  Ghidra's current
`/current-6A705790/TslGame_dump.exe` program has the correct image base and
contains this address in its mapped range, but reports no defined function at
that exact entry.  Its decompiler therefore produced no pseudocode and no
Ghidra-project mutation was made.  The SDK declaration and the bounded CE
code evidence above are sufficient to establish this field's identity; a
future Ghidra re-analysis may add only a redundant pseudocode trace.

## Other DBNO/Groggy/downed-health declarations

The canonical SDK text has many DBNO, Groggy, and downed UI/event references.
The table below covers every declaration in that search set that stores a
health value, health maximum, health-gauge value, or a direct presentation copy
of one.  These are separate owner/type/coordinate identities; numeric
similarity or a shared word in the name is not a traversal rule.

| Owner-qualified path | Declared type | Offset in its owner | Classification |
|---|---:|---:|---|
| `TslGame::ATeam::DBNOHealth` | `uint16_t` | `0x454` | A separate team-actor value; it is neither an `ATslCharacter` float nor `0x1860`. [Source](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L1749-L1761) |
| `TslGameUI::FSaveDataForLifegauge::HealthOrDBNOHealth` | `float` | `0x8` | UI-data copy for an `ATslCharacter` view target. [Source](../../output/2607.1.2.7/DUMP_CANONICAL/TslGameUI_struct.h#L359-L368) |
| `TslGameUI::FSaveDataForLifegauge::HealthMaxOrDBNOHealthMax` | `float` | `0xC` | UI-data copy of the corresponding maximum, not an actor member. [Source](../../output/2607.1.2.7/DUMP_CANONICAL/TslGameUI_struct.h#L359-L368) |
| `TslGameMode::ASKBDBossMonster::DBNOHealth` | `float` | `0x1008` | Special-mode boss field on `ATslNpcCharacter`, not `ATslCharacter`. [Source](../../output/2607.1.2.7/DUMP_CANONICAL/TslGameMode_classes.h#L740-L759) |
| `TslGameMode::F_45de732831::groggy` | `float` | `0x10` | Special-mode boss aggregate member. `ASKBDBossMonster` embeds that aggregate at `0x1020`; this does not give it the `ATslCharacter::DBNOHealth` identity. [Struct source](../../output/2607.1.2.7/DUMP_CANONICAL/TslGameMode_struct.h#L4122-L4134), [owner source](../../output/2607.1.2.7/DUMP_CANONICAL/TslGameMode_classes.h#L755-L760) |

The remaining literal `Downed` matches are observer-widget logo/text pointers,
not health storage ([widget declarations](../../output/2607.1.2.7/DUMP_CANONICAL/TslGameUI_classes.h#L6379-L6389)).
The other `Groggy` matches are boss-mode effects, visual-gauge resources,
methods, state flags, logs, and a resistance-buff class; they do not declare a
player `GroggyHealth` field
([boss effect](../../output/2607.1.2.7/DUMP_CANONICAL/TslGameMode_classes.h#L755-L770),
[gauge widget](../../output/2607.1.2.7/DUMP_CANONICAL/TslGameMode_classes.h#L5614-L5638),
[state flag](../../output/2607.1.2.7/DUMP_CANONICAL/TslGameMode_classes.h#L11104-L11115)).

## Related character-side DBNO controls, not alternate health values

These fields help describe DBNO behavior but must not be substituted for the
value at `+0x1860`:

| `ATslCharacter` member | Type | Offset | Role declared by the SDK |
|---|---:|---:|---|
| `BleedOutRateSec` | `float` | `0xF60` | Bleed-out timing configuration. |
| `BleedOutDamage` | `float` | `0xF64` | Bleed-out damage configuration. |
| `DBNODamageMultiplier` | `float` | `0x1008` | DBNO damage multiplier. |
| `DBNODamageType` | `TSubclassOf<U_5d8254de9b>` | `0x1600` | DBNO damage-type class reference. |
| `CanDBNODamageTime` | `float` | `0x1BF0` | DBNO-damage timing field. |
| `DBNODamageData` | `UDBNODamageData*` | `0x27D8` | Reference to a DBNO data asset. |

Their declarations appear in the character class body
([`0xF60`–`0x1008`](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L2860-L2889),
[`0x15B8`–`0x1608`](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L2973-L2984),
[`0x1BF0`](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L3096-L3104),
[`0x27D8`](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L3248-L3257)).
`UDBNODamageData` itself contains an opaque `TArray<float>` at `0x38`; the SDK
does not assign individual semantic names to its elements
([asset declaration](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L12353-L12358)).

`UTslAnimInstance::bIsDBNO_CP` is a separate animation-state boolean at
`0x931`, not character DBNO health
([declaration](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L13464-L13472)).

## Encryption and historical research boundary

`ATslCharacter` declares `OnRep_EncryptedDBNOHealth`, proving that a DBNO
rep-notify path exists, but the function declaration alone does not name a
decoder or relabel `DBNOHealth`
([rep-notify declaration](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L3655-L3662)).

The checked-in health audit cautions that the earlier native decoder study was
for build `2607.1.2.3`, not `2607.1.2.7`, and therefore cannot establish a
current decoder or any current hashed-field role
([build-boundary note](tslgame-2607-1-2-7-health-player-statistics-audit-20260806.md#L7-L15),
[current opaque-flag limitation](tslgame-2607-1-2-7-health-player-statistics-audit-20260806.md#L49-L65)).
Accordingly, this source-only audit makes no static- or dynamic-analysis claim
about encryption.  None is required to identify the exact reflected
`ATslCharacter::DBNOHealth` offset at `0x1860`.

## Conclusion

Use the owner-qualified identity `TslGame::ATslCharacter::DBNOHealth : float @
0x1860`.  Treat `GroggyHealth` solely as a legacy caller label for this exact
DBNO-health property, not as a new field name, a boss-gauge member, UI copy, or
encrypted-payload recipe.
