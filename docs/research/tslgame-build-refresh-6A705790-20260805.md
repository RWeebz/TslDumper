# TslGame build refresh 0x6A705790 (2026-08-05)

## Final state

- User label: `2607.1.2.7`; emitted build label: `v2607.1.2.7`.
- Reviewed Build-Pinned SDK Authority: accepted at `target/version-refresh-2607.1.2.7/pinned-accepted-02`.
- Current-Invocation Semantic Authority: accepted at `target/version-refresh-2607.1.2.7/semantic-accepted-10`.
- Exact PE dump: `output/2607.1.2.7/TslGame_dump.exe`.
- Capture process: PID 30680, module base `0x00007FF77C4D0000`. These live values are ephemeral and are evidence, not source constants.
- Cheat Engine was read-only. All executable AOB scans used `+X`, began with the requested result cap of 100, and were narrowed by instruction semantics. No write, allocation, injection, debugger, pause, Lua, or live-function execution operation was used.
- In the narrowed recovery workflow, Cheat Engine performed the searches, reads, and disassembly. Ghidra was used only to decompile CE-confirmed functions in the exact imported program `/current-6A705790/TslGame_dump.exe`.

## PE identity

The PE dump was completed before version discovery or source promotion.

| Field | Accepted value | Evidence |
| --- | --- | --- |
| PE timestamp | `0x6A705790` | dump parser and live PE header |
| `SizeOfImage` | `0x19C66000` | dump parser and live PE header |
| `.text` RVA | `0x00001000` | 17-section PE table |
| `.text` size | `0x0F21F000` | 17-section PE table |
| `.text` SHA-256 | `DB85F5F704A3581D01FFA750E8D06A350B6FDC9EBFF4F6B603FB9889F5421C91` | dumped mapped `.text` bytes |
| Dump file size | 432,431,104 bytes | exact artifact |
| Dump SHA-256 | `A0B60959D04DCDA6A3112C07AF2B02ACE319B421603A4A75A600A3722A9C5A97` | exact artifact |

The pinned baseline rejected the preceding definition (`0x6A6366E0`, `0x19E44000`, `.text` hash `D65D...EE2`) before reviewed registry reads or publication. This independently proved that the definition needed a complete identity refresh.

## Capture progression

Every pass used a unique output. Failed passes preserved their diagnostics and did not publish a partial SDK.

| Pass | Result | Proven boundary |
| --- | --- | --- |
| `pinned-baseline-01` | failed closed | old exact identity rejected the new PE |
| `semantic-baseline-01` | invalid preflight | launcher passed the selection manifest to a fixed semantic route that rejects it |
| `semantic-baseline-02` | failed closed | old XeDecrypt family decoded no storage identity |
| `semantic-baseline-03` | failed closed | refreshed XeDecrypt passed; GNames recipe was stale |
| `semantic-baseline-04` | failed closed | refreshed GNames passed; GObjects storage was stale |
| `semantic-baseline-05` | failed closed | refreshed GObjects passed; UObject locator was stale |
| `semantic-baseline-06` | failed closed | protected UObject tuple decoder did not yet handle the new instruction schedule |
| `semantic-baseline-07` | failed closed | complete registry walk passed; reflection sites were stale |
| `semantic-baseline-08` | failed closed | reflection closed; canonical catalog lacked the new PE scope |
| `semantic-baseline-09` | completed | first complete semantic SDK; exposed the `AcknowledgedPawn` selector move |
| `pinned-accepted-01` | failed closed | obsolete pinned-only `UStruct+0x58` property-link walk followed a non-pointer |
| `pinned-accepted-02` | completed | refreshed exact definition and replay completed |
| `semantic-accepted-10` | completed | final catalog, canonical aliases, SDK, offsets, and debug provenance completed |

The launcher no longer supplies `--selections` to the fixed semantic publication route. The rolling selection manifest is audited separately with `offset-generator`, matching the CLI authority boundary.

## Pattern Catalog evidence

### XeDecrypt

- Accepted ID: `tslgame-xedecrypt-direct-cold-consumers-v4`.
- AOB: `48 8B 05 ?? ?? ?? ?? 48 8B D1 B9 ?? ?? ?? ?? FF D0 48 8B D0 E9 ?? ?? ?? ??`.
- Decoder: `xe_decrypt_storage_v3`; maximum 16.
- CE and final report: 14 executable raw sites, one canonical storage RVA `0x10565A28`.
- Live key: `0x483EC706`; live routine address: `0x00007FF428FB10C3`.
- Decision: accept the canonicalized storage identity. The routine and key addresses remain current-invocation data and are not promoted as RVAs.

### GNames

- Accepted ID: `tslgame-gnames-unreal-names-accessor-v2`.
- AOB: `E8 ?? ?? ?? ?? 48 8B 08 48 83 3D ?? ?? ?? ?? 00 75 ?? 48 8B D1 B9 ?? ?? ?? ?? 48 8B 05 ?? ?? ?? ?? FF D0 ?? 8B ??`.
- Decoder: `gnames_unreal_names_accessor_v2`; maximum 8.
- CE and final report: two raw consumers, two decoded recipes, one live-viable identity.
- Accepted storage RVA `0x1202A4D0`; inner storage RVA `0x1202A4B0`; inner resume operation 4.
- Keyed root steps: `0x483EC4DF` + dereference, `0x483EC4F6` + dereference, `0x483EC711`.
- All steps load routine storage RVA `0x10571128`; the observed flag storage is `0x10571100`.
- Live geometry: chunk size `0x3E74`, chunks `+0x00`, element count `+0x08`, chunk count `+0x10`, encrypted 8-byte counts.
- Live population: 1,146,001 names across 72 chunks; 1,145,557 accepted and 444 empty.

The decoder now accepts the new `R8 -> RDX` relay between a keyed result dereference and its successor call. It still requires the complete three-step recipe and identical routine storage.

### GObjects

- Accepted ID: `tslgame-gobjects-index-guard-and-storage-v3`.
- AOB: `4D 8B B6 B8 01 00 00 4D 85 F6 74 ?? 41 8B 46 20 8B F0 81 F6 ?? ?? ?? ?? C1 E0 ?? D1 CE 25 ?? ?? ?? ?? 33 F0 81 F6 ?? ?? ?? ?? 3B 35 ?? ?? ?? ?? 7D ?? 48 39 1D ?? ?? ?? ?? 48 8B 0D ?? ?? ?? ?? 75 ??`.
- Decoder: `g_objects_storage_v1`; maximum 1.
- CE and final report: one raw site at RVA `0x002A65D3`, one decoded identity.
- Array storage RVA `0x11D622E0`; count storage RVA `0x11D622F0`; relation `+0x10`.
- Array pointer: Xe key 1; item stride `0x18`; object pointer `+0x00`, raw.
- Full walk: 226,912 of 226,912 slots accepted.

### UObject layout

- Internal-index ID: `tslgame-uobject-internal-index-consumer-v3`; it shares the closed GObjects consumer above and matched once.
- Protected-header ID: `tslgame-uobject-protected-header-consumer-v3`.
- Protected-header AOB: `45 8B 41 10 41 8B 49 0C 45 8B 51 08 81 F1 ?? ?? ?? ?? 8B C1 8B D1 C1 E8 ?? 25 ?? ?? ?? ?? C1 E1 ?? 0B C1 C1 CA ?? 35 ?? ?? ?? ??`.
- CE and final report: one protected-header site at `0x00007FF77C9298CC`, one complete tuple.

Accepted UObject geometry and transforms:

| Role | Offset | Transform |
| --- | ---: | --- |
| Size | `0x30` | n/a |
| InternalIndex | `0x20` | xor `AE21B3BC`, ror 1, shl 15 mask `FFFF0000`, final xor `B9B1C6CF` |
| Class | `0x28` | xor `82C4A971C3708F68`, ror 63, shl 33, shr 31 mask `0000000100000000`, final xor `9FFFDF1355D88A79` |
| Name index | `0x0C` | xor `BBEEADB7`, ror 25, shl 23, shr 9 mask `007F0000`, final xor `1EFE8AB3` |
| Name number | `0x10` | xor `5787E63E`, ror 7, shl 9 mask `FFFF0000`, final xor `9D1D3327` |
| Outer | `0x18` | xor `169458954BEEADB4`, ror 21, shl 11 mask `FFFFFFFF00000000`, final xor `DAA385CC444D8AA6` |

The protected-header decoder was extended for interleaved source scheduling, sign-extended immediates, and the new split-field ordering. Positive current-build and negative/ambiguity fixtures retain exact closure requirements.

### Reflection layout

Historical v3/v4 reflection alternatives remain explicitly visible and matched zero. The accepted current alternatives are:

- `tslgame-reflection-ustruct-linker-v5`: one raw and decoded site, function RVA `0x0064F2C0`.
- AOB: `48 89 5C 24 10 48 89 4C 24 08 55 56 57 41 54 41 55 41 56 41 57 48 81 EC C0 00 00 00 48 8B F2 4C 8B F1 48 B8 ?? ?? ?? ?? ?? ?? ?? ?? 48 BF ?? ?? ?? ?? ?? ?? ?? ?? 49 BF 00 00 00 00 01 00 00 00 49 BC ?? ?? ?? ?? ?? ?? ?? ??`.
- `tslgame-reflection-ufunction-native-dispatch-v5`: one raw and decoded site, RVA `0x002CC186`.
- AOB: `F7 40 08 00 00 00 20 0F 85 ?? ?? ?? ?? 41 F7 84 24 E8 00 00 00 00 04 00 00 74 ?? 49 8B 06 4C 8B 90 08 02 00 00 45 33 C9 4D 8B C7 49 8B D4 49 8B CE 41 FF D2`.
- CE found the unique `SetupOffset` helper at RVA `0x00A9766C`. A targeted Ghidra decompile of this CE-confirmed function closed the 50-way selector program and the frozen-fixture inverse cases.

Accepted reflection geometry:

| Role | Offset/value |
| --- | ---: |
| `UField::Next` | `0x30` |
| `UStruct::Children` / child-properties head | `0xB0` |
| `UStruct::PropertiesSize` | `0xC0` |
| `UStruct::MinAlignment` | `0x98` |
| `UStruct::Super` | `0x38` |
| `UProperty::ArrayDim` | `0x38` |
| `UProperty::ElementSize` | `0x60` |
| `UProperty::PropertyFlags` | `0x70` |
| SetupOffset storage bytes | `0x66`, `0x64`, `0x6C`, `0x65` |
| SetupOffset selector | object address `+0x50`, modulus 50 |
| Property type data | `0x88`, `0x90` |
| Bool byte/mask/field | `0x89`, `0x8A`, `0x8B` |
| Enum names / name index | `0x48`, `0x00` |
| `UFunction::FunctionFlags` | `0xE8` |

The first pinned acceptance exposed an obsolete auxiliary walk unrelated to the typed layout: `UStruct+0x58` read `0x0472D7F8`, while the accepted `UStruct::Children +0xB0` read a canonical UObject pointer and its `+0x30` successor closed normally. CE confirmed both reads. The stale auxiliary property-link walk was removed; the typed children chain remains bounded and identity checked.

### GWorld and runtime enrichment

`tslgame-gworld-direct-store-v1` remains valid: 16 raw/decoded store candidates entered live semantic validation, which retained one `UWorld` storage identity at RVA `0x11DA1828`.

The final report records `runtime_enrichment_complete=true` and seven eager targets. The accepted actor path uses the bounded post-`PropertiesSize` ULevel native-tail array. Optional `ActorsForGC` did not survive both temporal epochs and remains explicitly rejected; it is not substituted into the accepted Actors role.

## Build-pinned promotion and replay

The promoted definition is `tslgame-build-pinned-6a705790`, version 1, gated by the complete PE identity above. It contains only the new reviewed locators, registry recipes, UObject transforms, reflection geometry, SetupOffset program shape, and bounded sanity checks.

New current-build fixtures:

- `tests/fixtures/pinned_sdk/current_20260805_xe_direct.hex`
- `tests/fixtures/pinned_sdk/current_20260805_gnames_consumer.hex`
- `tests/fixtures/pinned_sdk/current_20260805_gnames_accessor.hex`
- `tests/fixtures/pinned_sdk/current_20260805_gnames_helper.hex`
- `tests/fixtures/pinned_sdk/current_20260805_gobjects.hex`
- `tests/fixtures/pinned_sdk/current_uobject_protected_header_6A705790.hex`
- `tests/fixtures/reflection_layout/current_build_20260805_linker.hex`
- `tests/fixtures/reflection_layout/current_build_20260805_setup_offset.hex`
- `tests/fixtures/reflection_layout/current_build_20260805_function_flags.hex`

The frozen replay covers qword GNames counts and overflow rejection, both GNames candidates with exact reviewed recipe selection, direct XeDecrypt consumers, GObjects companion closure, all selected SetupOffset cases, identity mismatch fail-closed behavior, transactional publication, and corruption/cycle bounds.

## Canonical names and selected offsets

The canonical catalog version is `tslgame-canonical-names-2026-08-05-v1` and now includes the new timestamp/image-size scope while retaining the preceding reviewed scope.

- `ParticleModuleOrbitBase` re-proved uniquely with its exact class fingerprint and immediate child relation.
- `AcknowledgedPawn` retained raw name `*f354dd8dab`, type `TEncryptedObjectPtr<APawn>`, size `0x10`, array dimension 1, and target class `Engine.Pawn`; its reflected member moved from `0x4C0` to `0x4B0`. Both final canonical dumps render the alias at `0x4B0`.
- `offset-selections.yaml` required no selector rename. Standalone generation against the final semantic SDK resolved 149 constants with no missing/ambiguous marker and compiled with `rustc`; `ACKNOWLEDGED_PAWN` resolves to `0x4B0`.

No discovered numeric result was pasted into the selection manifest.

## Accepted artifacts and equivalence

| Result | Semantic accepted | Pinned accepted |
| --- | ---: | ---: |
| Names reported / accepted / empty | 1,146,001 / 1,145,557 / 444 | 1,146,001 / 1,145,557 / 444 |
| Objects reported / accepted | 226,912 / 226,912 | 226,912 / 226,912 |
| SDK packages | 856 | 856 |
| Reflection omissions | 241 | 241 |
| Raw SDK headers | 917 | 917 |
| Canonical SDK headers | 917 | 917 |

The two accepted routes are byte-identical for:

- `NamesDump.txt`: `ACB4402C55B57EECB9A48D975D838EAD64A5D5DA7EB2225F1CF9564BF998E092`.
- `ObjectsDump.txt`: `CB68D45C259AB4B43A91DD93C031D096A43E1C651FD30EBB733DB746897FFED1`.
- All 917 files under `DUMP`.
- All 917 files under `DUMP_CANONICAL`.

Final semantic capture ID: `capture-7896-1785909810831864800`; runtime refresh ID: `runtime-refresh-7896-1785909937911363000-1`. Pinned publication intentionally contains no semantic discovery records or generated runtime-offset report.

## Surface inventory

| Surface | Change | Evidence |
| --- | --- | --- |
| Pinned definition | complete PE identity, three bootstrap locators, recipes, transforms, layouts, sanity route | accepted pinned capture and frozen replay |
| Pattern Catalog | new Xe v3 decoder family, GObjects/UObject v3 sites, reflection v5 sites; historical alternatives retained | CE scans and final debug report |
| Semantic decoders | R8 GNames relay and current protected-header scheduling | focused fixtures and semantic capture |
| Reflection grammar | current linker/native sites and SetupOffset/function-flags replay fixtures | CE plus targeted decompile |
| Canonical catalog | new scope and `AcknowledgedPawn` offset `0x4B0` | both canonical outputs |
| Selection manifest | unchanged | 149-entry standalone audit |
| Capture launcher | removed forbidden semantic `--selections` relay | PlanOnly/accepted semantic state |
| Research/fixtures | this note and nine current-build fixtures | worktree inventory |
| Capture safety policy | unchanged | bounded live and frozen walks |

The before snapshot is `target/version-refresh-2607.1.2.7/surfaces-before.json`; the final snapshot and deterministic comparison are `surfaces-after.json` and `surface-diff.json` beside it. The comparison records six added and six removed pattern IDs with the entry count unchanged at 12, nine added build fixtures, five changed tracked source surfaces, one added canonical scope, and an unchanged selection-manifest hash.

## Verification

| Gate | Result |
| --- | --- |
| PE dump first | passed; exact artifact and identity recorded |
| CE capped live rescans | passed; maximum 100, executable pages, read-only |
| Ghidra targeted decompilation | passed on CE-confirmed linker/SetupOffset functions |
| Semantic accepted route | passed, `semantic-accepted-10` |
| Pinned accepted route | passed, `pinned-accepted-02` |
| Pinned focused tests | 19 passed |
| Selected-offset audit | 149 constants resolved; generated Rust compiled |
| Semantic/pinned artifact comparison | names, objects, raw headers, and canonical headers byte-identical |
| Formatting | passed, `cargo fmt --all -- --check` |
| Full tests | passed, 553 passed / 4 intentionally ignored / 0 failed |
| Surface snapshot comparison | passed; deterministic inventory recorded in `surface-diff.json` |
| Graph update | passed; 5,356 nodes / 14,093 edges / 334 communities |
| Temporary-probe cleanup | passed; no refresh probe/debug marker remains in `src` or `tests` |

## Authorization conclusion

The exact build is accepted for both authority models. The semantic route independently rediscovered and live-validated the complete bootstrap/layout state; the pinned route then reproduced the same SDK artifacts under the complete reviewed PE identity. Presentation aliases and rolling selections were validated from captured declarations rather than used as discovery authority.
