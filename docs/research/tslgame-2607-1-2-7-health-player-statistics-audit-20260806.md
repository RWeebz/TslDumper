# TslGame v2607.1.2.7 health/DBNO and player-statistics audit

Date: 2026-08-06

## Scope

This is a read-only, build-pinned source audit of the v2607.1.2.7 SDK
artifact (timestamp `0x6A705790`, image size `0x19C66000`)
([index](../../output/2607.1.2.7/sdk-index.json#L1-L15)).  It reconciles the
supplied `HeaFlag`, `Health1`–`Health6`, `Health_keys0`–`Health_keys15`,
`bIsDBNO0`–`bIsDBNO2`, and `PlayerStatistics` labels.  It makes no live-memory
claim, publishes no decoder, and changes no manifest selection.

The older native health study is build `2607.1.2.3`, not this build.  It is
useful historical methodology, but its `0x978/0x990/0x998` layout and static
key table are not evidence for a v2607.1.2.7 selector or decoder
([historical report](health-encryption-runtime-provenance-20260803.md#L60-L110)).

### Bounded current-process check

Read-only Cheat Engine checks used the attached v2607.1.2.7 `TslGame.exe`
(PID `34736`, module base `0x7FF7D2810000`, image size `0x19C66000`, PE
timestamp `0x6A705790`). A whole-module scan for the first two supplied
little-endian key words (`90 A5 C7 CE 6A B2 63 9B`) returned zero hits. This
rules out that exact contiguous table representation in the loaded module; it
does **not** prove that the constants are absent from individually encoded
instructions or that a current decoder has been recovered.

## Current health and DBNO storage

| Supplied label/value | Current owner-qualified declaration | Result |
|---|---|---|
| `HeaFlag = 0x1E0` | `Engine::Actor::Role : ENetRole` | Exact declaration, but it is a network-role byte, not a health flag. |
| `Health1 = 0x9E0` | `TslGame::TslCharacterBase::*ff8e119ec7 : int32` | Exact opaque member; its health role is not declared. |
| `Health2 = 0x988` | `TslGame::TslCharacterBase` padding, 16 bytes | Not a reflected property. |
| `Health4 = 0x9B8` | `TslGame::TslCharacterBase::*43d0d982d4 : F_959af16c47` (24 bytes) | Exact opaque aggregate root. |
| `Health6 = 0x9C8` | Byte `+0x10` inside that aggregate | No standalone reflected member. |
| `Health3 = 0x9CC` | Byte `+0x14` inside that aggregate | No standalone reflected member. |
| `Health5 = 0x9CD` | Byte `+0x15` inside that aggregate | No standalone reflected member. |
| `Health_keys0`–`Health_keys15` | No current SDK declaration | Native constants require a separately correlated current-build code trace. |

The class declaration establishes the range and types
([`TslCharacterBase`](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L3708-L3725));
the aggregate deliberately contains only padding in the current SDK
([`F_959af16c47`](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_struct.h#L20721-L20725)).
The `Actor::Role` collision is independently visible in the current Engine
declaration ([`Actor`](../../output/2607.1.2.7/DUMP_CANONICAL/Engine_classes.h#L59-L79)).

`ATslCharacter` does contain three distinct opaque booleans at the requested
DBNO coordinates:

| Supplied label/value | Exact current member | Permitted conclusion |
|---|---|---|
| `bIsDBNO1 = 0x3508` | `TslGame::TslCharacter::*7ffc15bbe1 : bool` | Exact opaque bool only. |
| `bIsDBNO2 = 0x3509` | `TslGame::TslCharacter::*cde17b37da : bool` | Exact opaque bool only. |
| `bIsDBNO0 = 0x350A` | `TslGame::TslCharacter::*abb831717b : bool` | Exact opaque bool only. |

They sit beside opaque `uint64_t` and 24-byte fields, while the class also
exposes `OnRep_EncryptedHealth` and `OnRep_EncryptedDBNOHealth`; that vicinity
does not identify any one bool as DBNO state or a representation selector
([current declaration](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L3338-L3352),
[rep-notify declarations](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L3655-L3662)).
The historical report assigned similar hashed fields at `0x3500`–`0x3502` for
the prior build, but the eight-byte shift means that assignment cannot be
carried forward without current static or live proof.

## `PlayerStatistics = 0x934`

There is an exact raw declaration at
`TslGame::TslPlayerStateBase::*41d921a7ce : F_7726facefe` at `+0x934`
([class](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L7864-L7903)).
Its 12-byte record starts with named `NumKills`, then two opaque `int32`
members ([record](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_struct.h#L19140-L19147)).
The same owner declares `OnRep_PlayerStatistics(F_7726facefe)`, which is a
strong semantic-alias lead ([function](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L8012-L8018)).

It is not, however, proof that the type alone means player statistics: the
same raw record/member hash also occurs on `TslGame::Team` at `+0x4A0`
([team declaration](../../output/2607.1.2.7/DUMP_CANONICAL/TslGame_classes.h#L1750-L1800)).
The owner-qualified `TslPlayerStateBase + 0x934` path is therefore the only
credible candidate.  A future selection may use that exact raw path after the
manifest owner/consumer requirement is established; neither a generic
`F_7726facefe` nor the team field is a substitute.

## Manifest impact

`PLAYER_STATISTICS` now selects the exact raw path
`TslGame::TslPlayerStateBase::*41d921a7ce`; the generated offset is `0x934`.
It is a member-only record selection and does not name the record's opaque
fields or assert any traversal. `HeaFlag` remains a corrected `Actor::Role`
collision; `Health2` and the `Health3/5/6` bytes are not individual reflected
members; the health keys and DBNO names still need current-build native
validation. This preserves the repository rule that a selected reflection path
must identify its exact owner/property and that runtime semantics cannot be
derived from a persisted number alone
([policy](../CONTEXT.md#L47-L84)).
