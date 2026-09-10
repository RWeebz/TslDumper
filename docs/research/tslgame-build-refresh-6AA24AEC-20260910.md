# TslGame build refresh — 0x6AA24AEC (2026-09-10)

## Build identity

| Field | Value |
| --- | --- |
| PE timestamp | `0x6AA24AEC` (1789020908) |
| SizeOfImage | `0x1A81D000` (444715008) |
| `.text` RVA | `0x00001000` |
| `.text` size | `0x0FAFC000` |
| `.text` SHA-256 | `3B8D12419FA6A14E51412D86F4FD188AC880FB2232F72CF92DF049861EF5C7E1` |
| Live module base (this session) | `0x7FF715060000` |
| Previous build | `0x6A9FA89E` / `0x1B039000` (v2609.1.1.65) |

Identity is committed in `src/pinned_sdk.rs` (`CURRENT_*`) and a matching
scope was added to `canonical-name-catalog.toml`.

## Tier-0 triage — all 46 catalog entries rescanned

Scanned every catalog AOB against the new build before any reverse
engineering, per `references/signature-first-triage.md`.

**Holds (13):**

| Entry | Matches / bound |
| --- | --- |
| `tslgame-xedecrypt-direct-cold-consumers-v4` | 13 / 32 |
| `tslgame-gnames-unreal-names-accessor-helper-v2` | 1 / 8 |
| `tslgame-gobjects-index-guard-and-storage-v8` | 4 / 8 — **false positive, see below** |
| `tslgame-reflection-uenum-names-consumer-v1` | 1 / 1 |
| `tslgame-reflection-uenum-names-consumer-v2` | 1 / 1 |
| `tslgame-reflection-ufunction-native-dispatch-v9` | 1 / 4 |
| `tslgame-gworld-direct-store-v1` | 16 / 64 |
| `tslgame-projectile-explode-state-and-fuse-timer-v1` | 1 / 1 |
| `tslgame-projectile-explode-state-and-fuse-timer-v3` | 1 / 1 |
| `tslgame-scene-component-last-update-velocity-v1` | 1 / 1 |
| `tslgame-scene-component-last-update-velocity-v2` | 1 / 1 |
| `tslgame-item-definition-pointer-v1` | 8 / 8 |
| `tslgame-item-definition-pointer-v2` | 8 / 8 |

**Over-broad (1):** `tslgame-xedecrypt-direct-cold-consumers-v5` — 12564 / 32.

**Lost (32):** all GNames v2 / helper-v1; GObjects v4, v5, v6, v7 and
`primary-array-guard-v1`; **all eight UObjectLayout entries**; all seven
ReflectionLayout `ustruct-linker` versions and `ufunction-native-dispatch`
v3–v8 and v10.

### Notable drift classes

- **XeDecrypt reverted.** The build went back to the older `E9 rel32`
  consumer tail (catalog v4), abandoning the `EB rel8` tail that
  2609.1.1.65 used. This is the triage doc's "an older entry starts
  matching again" case and saved the family with no reverse engineering.
  `XE_DECRYPT_AOB` in `src/pinned_sdk.rs` was switched back to the v4 shape.
- **UObjectLayout went fully structural.** Every version lost. Tier-2
  relaxation of the Class decoder (all immediates wildcarded) returns
  **zero** matches, so the shape itself changed, not just constants. The
  relaxed InternalIndex skeleton returns 2139 matches — too generic to use.

## XeDecrypt (recovered)

- Accepted consumer shape: catalog v4, 13 sites.
- Routine storage RVA: **`0x10EEC228`** (GNames' own Xe call uses the
  alias at `0x10EEC728`).
- The routine is a *cold* variant with baked-in constants — 36 bytes:

```
48 8D 05 A7 3D 00 00     lea rax,[rip+0x3DA7]      ; loaded but UNUSED
48 8B CA                 mov rcx,rdx
48 81 F1 02 71 B3 00     xor rcx,0x00B37102
48 C1 C1 0B              rol rcx,0x0B
48 81 F1 E1 C3 89 25     xor rcx,0x2589C3E1
48 C1 C1 E0              rol rcx,0xE0
48 8B C1                 mov rax,rcx
C3                       ret
```

The prologue still matches `prepare_tsl_keyed_shellcode`'s
`48 8D 05 … / 48 8B CA` contract, so the existing shellcode-copy path
works unchanged. `executable_extent: 0x30` covers the 36-byte body.

Note this build's transform is pure XOR/ROL — GF(2)-affine — whereas
2609.1.1.65's used ADD/SUB.

## GNames (fully recovered and verified end-to-end)

- Accessor: RVA `0xE96628`, calls helper at RVA `0x2D115F0`.
- The helper's `mov ecx,K ; call [Xe] ; mov [rip+STORE],rax` sink stores the
  pool root at **RVA `0x12D695A0`**; selector K = `0x483EC5B4`.
- Decoded pool root this session: `0x2102B2221A0`.

**Pool-root field order is PERMUTED versus 2609.1.1.65:**

| Offset | 0x6AA24AEC | 2609.1.1.65 |
| --- | --- | --- |
| `root+0x00` | chunks pointer (Xe) | chunk_count |
| `root+0x08` | element_count = **1193433** | element_count |
| `root+0x10` | chunk_count = **74** | chunks pointer |

- **chunk_size = 16180 (`0x3F34`)**, established two independent ways:
  chunk[1]'s first entry header decodes to index 16180, and chunk[0]'s
  first unpopulated slot is index 16180. Consistent with
  `ceil(1193433 / 16180) == 74`.
- Chunk pointers inside the chunks table are **plain heap pointers** (not Xe).
- Name entry layout: `{ qword Xe header, qword ptr, ASCII bytes }`; the
  header decodes to **`index << 1`**.
- Verified strings: `[0]=None`, `[1]=ByteProperty`, `[2]=IntProperty`,
  `[3]=BoolProperty`, `[4]=FloatProperty`, `[5]=ObjectProperty`.

All of this is committed to the `gnames` locator and `DiscoveredGNames`
recipe in `src/pinned_sdk.rs`. **The pinned run now passes the identity
gate, the XeDecrypt locator and the GNames locator.**

## GObjects — NOT recovered (current blocker)

`cargo r -- run` now fails at exactly one place:

```
pinned GObjects locator failed: raw match count 0 is outside 1..=512
```

What was ruled out:

- **`gobjects-index-guard-and-storage-v8` is a false positive.** Its four
  sites all resolve to the same pair (array RVA `0x12D243A8`, count RVA
  `0x12D243B0`, count 234904). The consumer decodes as
  `movsxd rcx,esi ; add rcx,rcx ; movups xmm6,[rax+rcx*8]` — that is a
  **16-byte** stride read, not a 24-byte `FUObjectItem`. The array it points
  at (`0x21116760000`) is genuinely all zeros for at least 3.2 MB, i.e. a
  reserve/subsidiary region. Reads succeed; the memory really is zeroed.
- **A large flat `FUObjectItem` array does exist at `0x2104C7FF028`** —
  stride 24, `Object` at +0, plain (non-Xe) pointers, ~95925 contiguous
  entries whose targets all carry in-module vtables. But:
  - no module qword anywhere stores that pointer (AOB scan for its bytes
    returns zero hits under every protection filter), and
  - a scan of module data `0x12000000..0x13000000` for any qword pointing
    *into* its range produced a single unaligned hit, suggesting the
    contiguous run bleeds into neighbouring allocations rather than being a
    clean array bound.
- **`0x210179310F0` (stored at RVA `0x12D236B0`) is not a chunk table.**
  Entries 0..497 are valid, but `tab[i]` for `i>=1` are consecutive
  *individual* `FUObjectItem` addresses 24 bytes apart (contiguous-item
  counts decrease by exactly one per index). It behaves like a GC cluster
  or hash-bucket list, not `FUObjectItem**`.
- Objecty-array scans across `0x12C00000..0x12E80000` of module data found
  no other candidate storage.

## UObject layout — NOT recovered

Blocked behind GObjects, and independently hard this build:

- Every UObjectLayout catalog entry is lost, and the Class-decoder shape
  relaxation returns zero matches, so the decoder was restructured.
- An algebraic recovery was attempted against the candidate array: if the
  field transform were GF(2)-affine (as every prior build's BitMix32/64
  was), then `L(raw_i XOR raw_0) = i` must hold, so the difference set
  `{raw_i XOR raw_0}` must be XOR-closed. Tested every 4-byte offset in
  `0..0x100` over 64 objects: **no offset yields a closed set** (only a
  constant field at `+0x04` trivially "passes"). That means either the
  candidate array is not index-ordered, or the field encoding is no longer
  purely affine in the raw value (e.g. address-salted, or arithmetic
  ADD/SUB mixed in — the latter would also not be expressible by the
  existing `BitMix32`/`BitMix64` types).

## Recommended next steps

1. **Find GObjects via a live anchor, not a signature.** The GWorld
   direct-store pattern still holds (16 sites) — resolve an actual
   `UWorld*` from it while in a match, then scan the heap for an array
   containing that pointer at a fixed stride. That yields a known
   `(slot, object)` pair and settles the array identity and index
   ordering in one step. (This session's GWorld probe returned no objecty
   candidate, most likely because the client was not in a level; retry
   in-match.)
2. **Then re-run the affine test** on the confirmed array. If the
   difference set is XOR-closed, solve for the linear map `L` from the
   basis images `L^-1(2^b) = raw_{2^b} XOR raw_0` and read the
   `BitMix32` parameters off `L`'s structure.
3. **If the test still fails**, the field encoding gained a non-affine or
   address-dependent term. In that case `BitMix32`/`BitMix64` cannot
   express it and `src/engine.rs` needs a new transform variant before the
   layout can be pinned — mirroring the `PropertyOffsetEncoding` change
   already forced by 2609.1.1.65.
4. Reflection layout stays as-is: 2609.1.1.65 already replaced
   `AddressSelectedCodeV1` with `Plain` plus identity-gated fast paths in
   `bootstrap_discovery.rs` and `reflection_layout.rs`. **Those fast paths
   are gated on `CURRENT_TIMESTAMP`/`CURRENT_IMAGE_SIZE`, which now point at
   this build, so they will fire with the previous build's layout constants
   — they must not be trusted until the UObject layout above is
   re-derived.**

## Tooling note

CE's Lua `AOBScan` result list returns the *same* address from
`getString(k)` for every `k` in this CE build. Use the
`mcp__cheatengine-mcp__aob_scan_module` MCP call when distinct match
addresses are needed; use Lua only for counting and for per-site decoding
once addresses are known. Full-module linear scans in Lua exceed the 30 s
`CE_MCP_TIMEOUT` — chunk them (~16 MB per call) or use native AOBScan.

---

## Resolution (same day, later session)

Everything below GNames was recovered and `run` now completes.

### GObjects — RESOLVED

The 2609.1.1.65 primary-consumer AoB matched zero sites purely because of
register allocation: the count now loads into `r8d` (`44 8B 05` / `41 3B F0`)
and the cache-flag load is `4C 8B 15`. Wildcarding the register fields while
keeping the array load anchored on the `49 8B ??` / `B9 imm32` / `FF D0`
XeDecrypt call tail gives 3 in-module sites, all decoding the same pair:

| item | value |
| --- | --- |
| array storage RVA | `0x12A94360` (Xe, selector `0x483EC5AD`) |
| decoded array | `0x2104C4D0000` |
| count RVA | `0x12A94370` = 235020 (`count_delta` 0x10) |
| item layout | stride 24, `Object` at +0, raw |

### UObject — layout and all five decoders

Classic UE4 shape (size `0x28`) but with **Outer and Class swapped**:

| offset | field |
| --- | --- |
| +0x00 | vtable |
| +0x08 | ObjectFlags |
| +0x0C | InternalIndex |
| +0x10 | **OuterPrivate** |
| +0x18 | Name.Index |
| +0x1C | Name.Number |
| +0x20 | **ClassPrivate** |

None of the decoder constants exist as code immediates on this build, so all
five were solved over GF(2) — see the `gf2-annihilator-field-decoders` memory
for the reusable method. Each field is affine, so the *annihilator* of the
difference span is exactly the set of decoder output bits that must vanish, and
its low-weight vectors give the rotate/shift/mask directly.

Verification actually performed:

* InternalIndex — 5001 slots spread over the array, zero mismatches.
* Outer and Class — 33,575 sampled objects each decode to an address that is
  really present in the live GObjects array (Outer additionally null on the
  4.5% that are top-level packages).
* Name.Index — 47 mutually consistent anchors; 78,340 swept objects all decode
  in range, max 1193430 < element_count 1193433. Reading the object graph back
  gives `Actor`/`HUD`/`ActorComponent` under `/Script/Engine` and `TslBaseHUD`
  under `/Script/TslGame`.
* Name.Number — recovered from the XOR lattice of its 256 distinct raw values,
  which matches FName's Number frequency distribution (0 on 23316/33575).

Anchor hygiene mattered: one inferred anchor (`/Game/DesignData`) was both
independent and wrong and silently made the shape search return zero
solutions. Cross-check anchors for linear consistency *before* searching.

### UStruct / UProperty

This build reverted from FField-backed reflection to **UObject-backed
UProperty** — every property is a real GObjects entry whose class is
`EnumProperty`/`StructProperty`/`BoolProperty`/..., reachable through the UField
`Next` chain off `UStruct::Children`.

| field | offset |
| --- | --- |
| `UField::Next` | 0x28 |
| `UStruct::SuperStruct` | 0x30 (plain pointer) |
| `UStruct::Children` / ChildProperties | 0x38 |
| `UStruct::PropertiesSize` | 0x68 |
| `UProperty::ArrayDim` / `ElementSize` | 0x30 / 0x34 |
| `UProperty::PropertyFlags` | 0x60 |
| first/second subclass member (PropertyClass / Inner / Struct / Enum / SignatureFunction) | 0x88 / 0x90 |
| UBoolProperty FieldSize/ByteOffset/ByteMask/FieldMask | 0x88..0x8B |
| `UFunction::FunctionFlags` | 0xE0 |
| `UEnum::Names` | 0x40 |

Getting type data wrong is quiet and expensive: +0x50 and +0x70 are the
PropertyLink/NextRef chains and *do* hold plausible property pointers, so
pointing `uproperty_type_data` there made every StructProperty look untyped and
silently dropped 20,530 properties. Moving it to +0x88 cut omissions to 307.

### Offset_Internal — 50-case address-selected cipher

```text
cipher   = b[0x68]<<24 | b[0x58]<<16 | b[0x38]<<8 | b[0x39]
h        = property_address + 0x48;  h ^= h>>16;  h ^= h>>8
selector = h % 50
offset   = case[selector](cipher)
```

All fifty transforms were transcribed from the dispatch at RVA
`0x39D6FF..0x39E6D2` into `PropertyOffsetEncoding::AddressSelectedMixV2`, using
the same `byte_mix` / `fold_high` primitives as the older `AddressSelectedMixV1`
build. Ground truth for the transcription came from UFunction parameters: the
sole parameter of a single-parameter function always has offset 0, which yields
2901 samples covering 46 of the 50 selectors. Cross-checked offline against 195
properties of AActor/UActorComponent/USceneComponent/APlayerController/UWidget:
zero out-of-range results.

### Getting semantic mode and the offset generator green

`offset-selections.yaml` requires *Current-Invocation Semantic Authority*
(External Consumer Coverage plus six runtime-discovery targets), which a pinned
index structurally cannot supply, so semantic mode had to work first. Four
things were blocking it:

1. **`tslgame-xedecrypt-direct-cold-consumers-v5` was unbounded.** Its
   `EB rel8` tail became the compiler's default and is now inlined at 12,559
   byte-identical sites (same storage target, same selector, same 20-byte
   tail). Narrowing on the key immediate, on the rel8 displacement, or by
   extending past the jump all still select the whole cohort, and 12,559 is
   above the schema's 8192 ceiling on `max_matches`. Retired; the `E9 rel32`
   sibling still holds at 13 sites and resolves the same storage RVA.

2. **`probe_entry_name` rejected the live name pool.** The GNames geometry probe
   validates the last populated entry of the last chunk, and that entry on this
   build is the font face `"-Bold"`. The charset filter only accepted
   `[A-Za-z0-9_/.]`, so a legitimate hyphen failed the probe and the whole
   enumeration returned zero recipes. Widened to printable ASCII — FName text is
   not identifier-restricted: font faces, display names with spaces, and this
   engine's `*<hex>` symbols are all normal — and a name longer than the probe
   window now validates its readable prefix instead of being rejected for having
   no terminator.

3. **The reviewed-identity UObject short-circuit sat behind a bail it does not
   need.** `discover_uobject_tuple_after_gnames_from_catalog` required a
   UObject-layout catalog locator *before* reaching the identity gate that
   composes the tuple from `reviewed_layout()` and never consults an instruction
   window. Reordered so the requirement applies only to the generic probe.

4. **The GObjects catalog entry matched nothing**, so the prober fell through to
   a stale sibling that resolved a 16-byte-stride reserve region. Added
   `tslgame-gobjects-primary-array-guard-v2` with the register-wildcarded shape.

### Remapping `offset-selections.yaml`

72 selectors named `*hex` symbols whose hashes changed with the build. They were
remapped by aligning `output/2608.1.2.9/sdk-index.json` (the newest index with a
populated property list) against the new SDK: plain-named properties act as
anchors, declarations are aligned first so obfuscated owners resolve, and
**every** mapping is validated against
`(property_class, element_size, array_dim)` — a signature mismatch is dropped
rather than guessed. That resolved 60.

The remaining twelve were pinned individually from structural evidence:

| selector | evidence |
| --- | --- |
| `PlayerCameraManager` camera cache | the class holds exactly two `StructProperty` of size 1504; the target is the first (CameraCache, not LastFrameCameraCache) |
| `*67d81e098a`, `*980f637811`, `*9a00c6e927` | owner classes matched by identical property sequences under a uniform offset shift |
| `Engine::*641bb51df4` | the two `UCurveBase` subclasses both shrank by 8 bytes, preserving their size ordering |
| `TslCharacter` last-team-num | first `IntProperty` after `Team`, at `Team+16` in both builds |
| `TslWeapon_Trajectory` gravity-Z | the sole `FloatProperty` of the class |
| `TslWeapon_Gun` zeroing array | first of the adjacent `ArrayProperty` pair preceding `WeaponGunData` |
| weapon-config enum | the `Bool` / `Enum` / `Map(80)` triple reproduces exactly |
| `PLAYER_STATISTICS` | both builds hold exactly two `StructProperty` of size 12 in that class and the other is nailed by `PlayTime` |
| `PLAYER_STATE_KILLED` | both builds hold exactly one `BoolProperty` with a non-null packed-bool mask in that class |

Path-step owners (`path step 2 must declare struct ...`) were taken straight from
the generator's own error text and applied in a loop until stable.

### Current state — both acceptance commands green

* `cargo r -- run` — 1,192,987 names, 235,018 objects, reflection omissions 307.
* `cargo r -- run --semantic-discovery --pattern-catalog pattern-catalog.yaml`
  followed by `cargo r -- offset-generator --index <out>/sdk-index.json
  --generate` — publishes 186 constants, provenance, discovery report and the
  runtime SDK header.

Note that semantic mode still reaches its UObject tuple and reflection layout
through the identity-gated `reviewed_layout()` short-circuits rather than from
catalog instruction windows; the UObject-layout and reflection-layout catalog
families were not re-derived this pass.
