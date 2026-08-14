# TslGame build refresh 2608.1.1.67 (2026-08-12)

## Scope and final state

- Target build: `v2608.1.1.67`
- Capture date: 2026-08-12 (Asia/Jakarta)
- Requested transport: Process Memory Transport wherever possible
- Requested authority models: Current-Invocation Semantic Authority and Reviewed Build-Pinned SDK Authority
- Final state: **complete**
- Accepted live milestones: semantic SDK/runtime capture, build-pinned SDK capture, detached offset generation, semantic-versus-pinned artifact parity, and replay/test gates
- Exact static program: `/current-6A79AC3D/TslGame_dump-process.exe`, imported from the process-memory reconstruction after separate operator authorization. CE-selected accepted and representative rejected functions decompile against the same image base and build identity.

Cheat Engine activity was read-only: process/module enumeration, bounded AOB scans, disassembly, bytes, and bounded memory probes. No target write, allocation, injection, Auto Assembler, debugger, pause, Lua, or code-execution capability was used.

| Milestone | Artifact | Result |
| --- | --- | --- |
| Semantic SDK and runtime enrichment | `output/2608.1.1.67` | accepted; exit 0, core and runtime enrichment complete |
| Reviewed build-pinned capture/replay | `target/version-refresh-2608.1.1.67/pinned-final-01` | accepted; exit 0 and parity-checked |
| Detached selector publication | `output/2608.1.1.67/selected-offsets*` | accepted; 56 opaque selector identities refreshed |
| Whole-version static-plus-live certification | this note | accepted; static and live evidence, rescans, tests, surfaces, report, and graph gates closed |

## Build and transport identity

| Field | Accepted value | Evidence |
| --- | --- | --- |
| Game version | `v2608.1.1.67` | live version capture and emitted provenance |
| PE timestamp | `0x6A79AC3D` (`1786358845`) | live PE, process dump, driver corroboration, emitted build identity |
| `SizeOfImage` | `0x1A3CB000` (`440184832`) | live module and both reconstructed images |
| `.text` | RVA `0x1000`, size `0x0F798000`, SHA-256 `63592E25BD074F06B754831BDCDE7E40D0ED04249E3E6C72873E24E96833628B` | process and driver dumps agree |
| Selected transport | process memory | both accepted captures |
| Live process | PID 49612, base `0x7FF6CFBC0000` | ephemeral CE/capture evidence only |
| Process reconstruction | `target/version-refresh-2608.1.1.67/TslGame_dump-process.exe`, SHA-256 `5B0216CECA4978802E7368FA5868A96DC6EE24E6DF8B50E387D4DD0013DEA5AC` | explicit process-transport PE dump |
| Driver corroboration | `target/version-refresh-2608.1.1.67/TslGame_dump.exe`, SHA-256 `3D5A0C87CE52ED12368D4AC6B0F148493E143207A60F88475E99256A1D6C2274` | corroborating dump only |

The reconstructed-file hashes differ because mapped mutable state differs. PE identity, section geometry, and `.text` hash agree. PIDs, bases, heap pointers, and absolute code addresses are session evidence and are not publication authority.

## Accepted captures

| Route | Command characteristics | State/log | Terminal accounting |
| --- | --- | --- | --- |
| Semantic | `run --memory-transport process --process TslGame.exe --output output/2608.1.1.67 --semantic-discovery --pattern-catalog pattern-catalog.yaml --generate` | `output/2608.1.1.67.capture-state.json`; adjacent log | exit 0; 1,185,229 names reported, 1,184,780 accepted, 444 empty, 5 unreadable; 233,750 objects reported, 233,747 accepted, 3 undecodable; 873 packages; 259 reflection omissions; 7 eager targets |
| Pinned | `run --memory-transport process --process TslGame.exe --output target/version-refresh-2608.1.1.67/pinned-final-01 --dump-pe` | adjacent capture state/log | exit 0; same registry accounting; 16 object, 8 aggregate, and 16 property sanity samples; exactly one complete GNames and GObjects walk |

The semantic report records `core_complete = true` and `runtime_enrichment_complete = true`. GNames used 73 chunks of `0x4040` entries. The GObjects walk accounted for every reported slot.

### Semantic-versus-pinned parity

| Artifact | Result |
| --- | --- |
| `NamesDump.txt` | identical; SHA-256 `4547DDB4CB1F5DEDB1D6FB18AB5F827F4B0D8E512C7A843CCBA63AEEC51A48AF` |
| `ObjectsDump.txt` | identical; SHA-256 `7B79B8D09F893E3CE3C061D4751E6940BEA656BA00DD978081DDB2C8F18D6987` |
| `DUMP` | 934 files on each route; zero content differences |
| `DUMP_CANONICAL` | 934 files on each route; zero content differences |
| Loot evidence | 7,858 rows on each route; native layout and rows identical; file-level provenance differs by authority route |

The semantic and pinned `sdk-index.json` files intentionally have different hashes because their authority/provenance labels differ. The declarations and registry dumps, rather than those labels, are the parity oracle.

## Pattern Catalog refresh and final CE rescan

The root `pattern-catalog.yaml` is the production catalog. Exact accepted AOBs were rescanned against the attached executable module after capture:

| Accepted entry | CE executable-module matches | Catalog maximum | Semantic result |
| --- | ---: | ---: | --- |
| `tslgame-xedecrypt-direct-cold-consumers-v4` | 18 | 32 | one routine identity accepted |
| `tslgame-gnames-unreal-names-accessor-v2` / `gnames_unreal_names_accessor_v3` | 2 | 8 | one GNames recipe accepted |
| `tslgame-gobjects-index-guard-and-storage-v4` | 366 | 512 | one GObjects recipe accepted |
| `tslgame-uobject-internal-index-consumer-v4` | 284 | 512 | joint UObject tuple input |
| `tslgame-uobject-protected-header-consumer-v4` | 1 | 1 | joint UObject tuple input |
| `tslgame-reflection-ustruct-linker-v6` | 1 | 1 | one reflection layout accepted |
| `tslgame-reflection-ufunction-native-dispatch-v6` | 1 | 1 | FunctionFlags role accepted |
| `tslgame-gworld-direct-store-v1` | 16 | 64 | 16 stores examined, one exact World storage accepted |

Fresh smoke reads confirmed an `MZ` module header, a live Xe routine word at storage RVA `0x10B1C328`, a nonzero protected GNames storage at RVA `0x127629B0`, a protected GObjects storage at RVA `0x124931F0`, and the current count `233750` at RVA `0x124931E0`.

No resolved address, key, layout, match index, or selector value was added to the Pattern Catalog. AOBs enumerate instruction sites; closed decoders plus live semantics choose exactly one result.

### Exact-build Ghidra decompilation

The operator separately authorized project mutation on 2026-08-12. The exact process dump (SHA-256 `5B0216CECA4978802E7368FA5868A96DC6EE24E6DF8B50E387D4DD0013DEA5AC`) was imported into the existing `TslGame` project as `/current-6A79AC3D/TslGame_dump-process.exe`. Ghidra reports image base `0x7FF6CFBC0000`, x86-64 PE language, and the exact authorized source path. The dump intentionally has no PE exception directory, so a full reanalysis had to recover functions from code flow; undefined CE-selected sites were created only after CE supplied their exact instruction boundaries. Ghidra was used only for those decompilations, not for scanning, byte reads, reference search, or instruction discovery.

| Family | CE-selected static site/function | Decompiled role and decision |
| --- | --- | --- |
| XeDecrypt | 18 direct-cold consumer sites at RVAs `0xCE47B11`, `0xDC9BDF8`, `0xDEAE9F7`, `0xDF08275`, `0xE018CA2`, `0xE2ACACC`, `0xE2ACF4E`, `0xE2AD49B`, `0xE2AD91D`, `0xE2AEF56`, `0xE2AF387`, `0xE2AF869`, `0xE2AFC9A`, `0xE2B02EC`, `0xE2B0722`, `0xE2B0C6F`, `0xE2B10A5`, and `0xE2B193E` | Every decompilation calls the same current-invocation inverse routine with the same keyed ABI (`0x483EC2AA` in this family) and consumes the returned GObjects array. CE independently proves that all 18 RIP loads target storage RVA `0x10B1C328`; they are equivalent aliases, not distinct routines. The executable copy address is ephemeral and outside the module, so CE owns its bounded bytes/disassembly while Ghidra proves the static consumer role. |
| GNames | consumer RVAs `0x2F869F` (`FUN_7ff6cfeb8508`) and `0x2F90AD` (`FUN_7ff6cfeb8dd0`); shared accessor RVA `0x27F06F0` (`FUN_7ff6d23b06f0`) | Both consumers call the same accessor, decrypt entry/chunk state, and divide/modulo indices by `0x4040`. The accessor initializes/reads storage RVA `0x127629B0` through keys `0x483EC214`, `0x483EC22F`, and `0x483EC246` with the accepted dereference sequence. The two catalog matches are equivalent aliases. |
| GObjects/UObject InternalIndex | RVAs `0x2B122E` / `0x2B1252` (`AnalyzeGObjectsUObject2b122e`) | Loads `UObject + 0x20`, performs the exact `0xFA2585EB`/rotate/mask/`0x647FD53F` program, compares the result with count RVA `0x124931E0`, reads protected array RVA `0x124931F0`, applies key `0x483EC2AA`, indexes with stride `0x18`, and checks the item flags. The complete 366/284 CE match sets normalize through the same roots/program; the retained 96-object cohort leaves one semantic tuple. |
| UObject protected header | RVA `0xEBAD015` (`AnalyzeProtectedUObjectHeaderEbad015`) | Independently loads/decrypts FName number at `+0x10`, FName index at `+0x14`, Class at `+0x18`, and later Outer/InternalIndex roles. The decompiled constants and data flow agree with the accepted five-role UObject tuple and reject cross-role decoder reuse. |
| Reflection linker and offset program | linker RVA `0x535BF0` (`FUN_7ff6d00f5bf0`); SetupOffset RVA `0x85D578` (`FUN_7ff6d041d578`) | The linker traverses `Next +0x28`, Children/child properties `+0xD0`, SuperStruct `+0xD8`, PropertiesSize `+0x68`, and calls SetupOffset. SetupOffset derives a 50-way selector from the property address (the decompiler's optimized multiply implements modulo `0x32`), executes the current integer program, and returns the decoded offset plus `ArrayDim +0x8C * ElementSize +0x88`. |
| Reflection native dispatch | RVA `0xDA5877` (`AnalyzeReflectionDispatchDa5877`) | Tests `UFunction + 0x134` for the Native flag `0x400`, then invokes the expected `+0x208`/`+0x210` dispatch slots. This independently confirms the FunctionFlags role selected by the retained function cohort. |
| GWorld accepted | initializer RVA `0x26EFA0` (`InitializeGWorld26efa0`) | Calls the protected forward routine with key `0x483EC222` and stores the result at RVA `0x124D2788`. CE/live semantics uniquely decode that storage to an exact retained `/Script/Engine.World` instance. |
| GWorld rejected witness | initializer RVA `0x1B3B80` (`InitializeRejectedGlobal1b3b80`) | Same initializer grammar, but a different key/storage (`0x483EC261`, RVA `0x1271A9D8`). It belongs to the 15 candidates that do not yield the exact live World; static similarity therefore cannot select by itself. |

This closes the required static/live separation: Ghidra explains each accepted role and a material rejection witness, CE accounts for all exact AOB matches and current memory, and repository validators remain the only authority that select a semantic identity.

## Accepted bootstrap and layout facts

### Bootstrap registries

- XeDecrypt storage RVA: `0x10B1C328`; executable extent `0x28`; 18 examined, 1 viable, 1 accepted.
- GNames storage/inner storage: `0x127629B0` / `0x12762990`; operations are keyed decode/dereference, keyed decode/dereference, keyed decode; chunk/count members `+0x10`, `+0x8`, `+0x0`; encrypted 64-bit counts.
- GObjects array/count storage: `0x124931F0` / `0x124931E0`; count is `0x10` before the array; Xe key `1`; item stride `0x18`, raw object pointer at `+0x0`.
- GWorld storage RVA: `0x124D2788`; 16 catalog stores examined, 1 exact retained `/Script/Engine.World` survivor among 14 World instances.

### UObject tuple

The accepted UObject size is `0x30` with independently decoded roles:

| Role | Member |
| --- | ---: |
| Outer | `+0x08` |
| FName number | `+0x10` |
| FName comparison index | `+0x14` |
| Class | `+0x18` |
| InternalIndex | `+0x20` |

The joint semantic cohort passed 96/96 slot-index, retained-name, metaclass, and acyclic-outer checks. Terminal null-Class roots are accepted only when the decoded InternalIndex closes to their exact GObjects slot; they are not treated as arbitrary readable objects.

### Reflection layout

The accepted legacy UObject-backed reflection layout uses:

| Role | Member/value |
| --- | ---: |
| `UField::Next` | `+0x28` |
| `UStruct::Children` / child properties | `+0xD0` |
| `UStruct::SuperStruct` | `+0xD8` |
| `UStruct::PropertiesSize` | `+0x68` |
| `UStruct::MinAlignment` | `+0x48` |
| `UProperty::ArrayDim` / `ElementSize` | `+0x8C` / `+0x88` |
| `UProperty::PropertyFlags` | `+0x68` |
| Encoded property-offset storage | `+0x50`, `AddressSelectedCodeV1` |
| Type data | `+0x90` / `+0x98` |
| Bool byte/masks | `+0x91` / `+0x92` / `+0x93` |
| `UEnum::Names` / entry index word | `+0x40` / `+0x4` |
| `UFunction::FunctionFlags` | `+0x134` |

The v6 linker resolves the current `SetupOffset` helper and its reviewed 50-case address-selected program. The instruction's direct tail presents ArrayDim/ElementSize in the opposite order, but the retained semantic cohorts uniquely select `+0x8C` / `+0x88`.

### Runtime paths

The semantic capture accepted the process-local recipes and detached only their relative coordinates: World `+0x150` to GameInstance, GameInstance `+0x40` LocalPlayers TArray, element zero through Xe, LocalPlayer `+0x30` to PlayerController, World `+0x1F0` to ActorLevel, Level `+0x1B8` to the native actor container, and its raw TArray header at `+0x0`. The actor cohort contained 129 entries, one bounded tombstone, and 128 exact Actor-class terminals.

## Canonical names and selector refresh

The canonical catalog is `tslgame-canonical-names-2026-08-12-v1`. It uniquely overlays:

- `Engine::*5057e022ba` as `ParticleModuleOrbitBase` using exact class size `56`, super, and required-child structure.
- `Engine.PlayerController::*3f472ef096` as `AcknowledgedPawn` using the exact encrypted Pawn-reference fingerprint at offset `0x4A8`.

The emitted overlay has 2 unique records, no missing/ambiguous/conflicting record, and 107,609 explicit raw fallbacks.

All 56 stale opaque selectors in `offset-selections.yaml` were replaced by current raw reflection identities. No numeric offset was introduced into the selector manifest. Detached generation used:

```text
target/debug/dumper.exe offset-generator --index output/2608.1.1.67/sdk-index.json --selections offset-selections.yaml --output output/2608.1.1.67/selected-offsets.rs --generate
```

### `SPECTATED_COUNT` reconciliation with 2607.1.2.7

The prior SDK `output/2607.1.2.7` was used as a structural oracle, not current authority. Old `TslCharacter::*1eb4cd735f` was at `0x2730`; the six same-shaped integer candidates were compared across both TslCharacter declarations and their stable surrounding blocks.

The new candidate `*e23a407dc3` at `+0x1934` was rejected by read-only CE disassembly: its consumer participates in the DBNO/damage path beside `DBNODamageData` and `DBNODamageMultiplier`, so it is the other legacy integer. A separate current consumer performs a true dword gameplay comparison of `TslCharacter + 0xFE0`. With the other five fingerprint mappings closed by stable order, owner, type, flags, and neighboring declarations, exactly one candidate remained:

```text
SPECTATED_COUNT = PropertyOffset(0xFE0)
source = TslGame::TslCharacter::*af497bc182
```

The generated provenance records that exact property path and coordinate. The prior-build comparison also closed `CHARACTER_STATE`, the WeaponConfig enum, team-count fields, and the remaining ambiguous same-fingerprint groups without copying a numeric value into policy.

### Detached publication hashes

| Artifact | SHA-256 |
| --- | --- |
| `selected-offsets.rs` | `9D268CF2891CE6E8D65254DDCB506757C50853B29C776D6BB5814B9706EC8E34` |
| `selected-offsets-provenance.json` | `CEFB35DED15026BDE7A96E7E712985EA8CAEB51A54F1EB092B6C01AE0E4DC973` |
| `selected-offsets-discovery-report.json` | `AF25FCE288AE4C8638883F4F7D688E75BD34E200A7DA20C90B2F2F1B94FBEA7F` |
| `selected-offsets-runtime-sdk.h` | `3BD2523446171D318F1024100D51A4BDA8E153CE7D408127396A1E8083D99A69` |

## Repository and replay changes

- Updated production Pattern Catalog families and their closed current decoders.
- Added 2026-08-12 pinned and reflection replay fixtures.
- Refreshed the exact build-pinned identity, bootstrap recipes, UObject tuple, reflection layout, and synthetic replay memory.
- Corrected GObjects terminal root handling, the owner/Outer comparison role, reflection diagnostics, and structural loot-row/FName evidence.
- Updated canonical scopes, selector identities, version projections, generated publication logic, and focused regressions.
- Grouped the UObject decoder-program probe inputs into one typed bundle to keep the discovery interface Clippy-clean; behavior is unchanged.

The deterministic surface diff is `target/version-refresh-2608.1.1.67-surface-diff.json`. It records 8 added current fixtures, 5 changed catalog/source surfaces, the canonical catalog change, all selector changes, and the expected v3-to-v4/v6 catalog-family transitions.

## Verification

| Gate | Result |
| --- | --- |
| `cargo fmt --all -- --check` | passed |
| `cargo clippy --all-targets -- -D warnings` | passed |
| `cargo test --all-targets` | passed: 570, failed: 0, ignored: 4 live-only tests |
| Pattern Catalog replay | passed: 22/22 focused tests before final suite |
| Build-pinned replay | passed: 19/19 focused tests before final suite |
| Final CE exact AOB rescan | passed; all accepted families within catalog maxima |
| Fresh CE smoke reads | passed; module and protected root storages readable |
| Semantic capture | passed; state `completed`, exit 0 |
| Pinned capture | passed; state `completed`, exit 0 |
| Semantic/pinned parity | passed for registry dumps, both SDK trees, and loot rows |
| Temporary-probe scan | passed; no refresh/debug probe marker in `src` or `tests` |
| Before/after surface snapshot | passed; deterministic diff retained under `target/` |
| Exact current-build Ghidra decompilation | passed; exact program imported under `/current-6A79AC3D`, every accepted family decompiled, and a rejected GWorld initializer preserved |
| `graphify update .` | passed; 5,608 nodes, 14,542 edges, 366 communities |

## Static evidence boundary

Ghidra was restricted to decompiling CE-selected static functions in the exact imported program. The older `/current-6A705790/TslGame_dump.exe` program was used only to test same-RVA hypotheses during prior-SDK selector reconciliation; those functions were unrelated after code drift and were rejected. They are not authority for build `0x6A79AC3D`.

The exact-build decompilations corroborate instruction roles but do not replace current-invocation semantic authority. Addresses, keys, and session values remain research evidence bound to this capture. The closed Pattern Catalog decoders, retained registry/layout validators, reviewed build-pinned identity boundary, replay fixtures, and accepted live captures remain the production authority. No required verification is unavailable, and both the semantic and reviewed build-pinned milestones are accepted.
