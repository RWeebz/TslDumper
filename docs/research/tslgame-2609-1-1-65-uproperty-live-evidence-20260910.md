# TslGame 2609.1.1.65 — UProperty live evidence

_Captured 2026-09-10 via shellcode-copy XeDecrypt + primary-GObjects walk._

## Bootstrap facts (all verified live this session)

- Module base: `0x7FF704810000`
- XeDecrypt routine storage RVA: `0x1177B828`
- Decrypted decrypt key: `0x7FF44725119B` (deterministic under this base)
- Primary GObjects consumer AoB from `pinned_sdk.rs::GOBJECTS_AOB` matches
  439 sites; array-load RIP-relative anchor at `site+23`, disp at
  `site+26`, instruction end at `site+30`.
- Primary GObjects storage address: `0x7FF717AB2F60` (RVA `0x132A2F60`)
- Companion count-load storage: `0x7FF717AB2F70` (RVA + 0x10)
- Encrypted array pointer at storage: `0x3197FFBA23C4C865`
- **Decrypted GObjects array base: `0x1DD16B00000`**
- Array element count: **235020**
- Array element stride: **24 bytes**
- Array element format: **PLAIN 8-byte UObject pointer at offset 0** — NOT
  Xe-encrypted (the reviewed_layout `raw(0x18, 0)` was correct on this)

## UObject layout confirmed (from live decode of slot 0)

Slot 0 UObject at `0x1DD14CB0000`:

```
+0x000: B8 54 C1 14 F7 7F 00 00   → vtable 0x7FF714C154B8
+0x008: 3C C4 F2 25 30 2B 41 03   → encrypted Class = 0x03412B30_25F2C43C
                                     BitMix64 decodes to 0x1DD118BAD80 (valid)
+0x010: 23 D0 C7 8A 00 00 00 00   → encrypted InternalIndex 0x8AC7D023
                                     BitMix32 decodes to 0 (matches slot)
+0x018: encrypted Outer
+0x024: encrypted Name.Number
+0x028: encrypted Name.Index
```

All existing BitMix decoders in `reviewed_layout()` work as-is.

## Name-index sanity walk (slots 4085..4110)

Confirms fresh anchor still resolves the same base classes as prior session:

| slot | Name.Index (decoded) | Class |
|-----:|---------------------:|:------|
| 4096 | 3                    | BoolProperty |
| 4098 | 1                    | ByteProperty |
| 4099 | 5                    | (property class) |
| 4100 | 8                    | (property class) |
| 4104 | 2                    | (property class) |

## UStruct/UClass layout for 2609.1.1.65 — DIFFERENT FROM 2608

BoolProperty UClass @ `0x1DD118B7EC0` (slot 4096), first 0x100 bytes:

```
+0x000: 08 27 F2 15 F7 7F 00 00   → vtable 0x7FF715F22708
+0x008: encrypted Class            (existing decoder works)
+0x010: encrypted InternalIndex    (existing decoder works)
+0x018: encrypted Outer            (existing decoder works)
+0x024: encrypted Name.Number      (existing decoder works)
+0x028: encrypted Name.Index       (existing decoder works)
+0x030: 00 00 00 00 00 00 00 00   → FField.Next = null
+0x038: 88 00 00 00 00 00 00 00   → 0x88 (136) — PropertiesSize candidate
+0x0A8: FF FF FF FF                → sentinel
+0x0C8: 40 9A 8B 11 DD 01 00 00   → 0x1DD118B9A40 — Children ptr
+0x0D0: 01 00 00 00                → 1 — Children count
+0x0E8: 00 B4 C0 0F DD 01 00 00   → 0x1DD0FC0B400 — ChildProperties ptr
+0x0F0: 03 00 00 00                → 3 — ChildProperties count
+0x0F8: 80 93 0E 05 F7 7F 00 00   → 0x7FF7050E9380 — code pointer (vtable?)
+0x100: 1C FF 5F 13 F7 7F 00 00   → 0x7FF7135FFF1C — code pointer
+0x108: 60 05 B1 04 F7 7F 00 00   → 0x7FF704B10560 — code pointer
```

Slot 95 UClass @ `0x1DD11515DC0` (larger class, 6 ChildProperties):

```
+0x038: 60 16 00 00 00 00 00 00   → 0x1660 (5728) — PropertiesSize
+0x040: 00 97 18 15 DD 01 00 00   → 0x1DD_1518_9700 (Super? Related class?)
+0x058: 10 65 18 15 DD 01 00 00   → 0x1DD_1518_6510
+0x0C8: 00 5B 51 11 DD 01 00 00   → Children ptr
+0x0D0: 01 00 00 00                → Children count
+0x0E8: C0 46 20 10 DD 01 00 00   → 0x1DD_1020_46C0 — ChildProperties ptr
+0x0F0: 06 00 00 00                → 6 — ChildProperties count
```

### Delta from 2608 layout

| Field | 2608 offset | 2609 offset |
|-------|------------:|------------:|
| ustruct_super           | 0x38 | (unknown — no non-zero super observed yet) |
| ustruct_min_alignment   | 0xB0 | ? |
| ustruct_properties_size | 0xD8 | **0x38** |
| ustruct_children        | 0xE0 | **0xC8** (with count32 at +0xD0) |
| ustruct_child_properties| 0xE0 | **0xE8** (with count32 at +0xF0) |

## ChildProperties buffer IS a flat TArray<FField*>

ChildProperties at `+0xE8` is a plain 8-byte-stride array of FField
pointers. `count32` at `+0xF0` is the element count. Direct enumeration:

```lua
local cp = readQword(uclass + 0xE8)
local n  = readInteger(uclass + 0xF0)
for i = 0, n - 1 do
  local field = readQword(cp + i * 8)  -- FField*
end
```

## FField layout (2609.1.1.65 — first 128 bytes of live instances)

Common structure across every FField observed:

| Offset | Meaning (candidate)                     | Notes |
|-------:|-----------------------------------------|-------|
|  +0x00 | `FFieldClass*` (class metadata)          | Varies per FField subtype |
|  +0x08 | Index in ChildProperties array (u32)     | 0, 1, 2, 3, ... matches slot |
|  +0x10 | Native function pointer (RVA in .text)   | Per-instance |
|  +0x18 | Common vtable slot (`0x7FF7_04BB_F0E0`) | Shared across many FFields |
|  +0x20 | Common vtable slot (`0x7FF7_04B1_0560`) | Shared across many FFields |
|  +0x28 | FName-like u32 (e.g. `0x30F00081`)      | Not yet decoded — encoding TBD |
|  +0x30 | 8-byte encrypted value                   | Likely FName secondary / hash |
|  +0x38 | 8-byte pointer or 0                      | Owner / Next-in-list |
|  +0x40 | u32 — varies per property                | Candidate: BitOffset / ArrayDim |
|  +0x44 | u32                                      | Candidate: ByteOffset / ElementSize |
|  +0x48 | u32                                      | Candidate: FieldMask / PropertyFlags-low |
|  +0x60 | u32 — mirrors +0x40                      | Duplicated field |
|  +0x64 | u32 — often `128 (0x80)`                 | Candidate: CPF_NoDestructor flag |
|  +0x68 | u32 = `0xFFFFFFFF`                       | Sentinel |
|  +0x78 | u32 — large hash-like                    | Per-instance metadata |

**Observed value clusters** (across slots 102-114 with 3-6 ChildProperties):

```
psize=1104 [1] +40..7C:[1,4,1,0,0,0,0,0,1,128,-1,0,0,0,0,0]
psize=1104 [2] +40..7C:[3,4,7,0,0,0,0,0,3,128,-1,0,2,0,0,0]
psize=1504 [4] +40..7C:[6,24,63,0,0,0,0,0,6,128,-1,0,2,0,639897600,478]
psize=1504 [5] +40..7C:[7,24,127,0,0,0,0,0,7,128,-1,0,2,0,1698384000,477]
```

The pattern `+0x40 == +0x60`, `+0x44 == 4 or 24`, `+0x48 in {1, 3, 7, 63, 127}`
is characteristic of **FBoolProperty bit-field metadata** (BitPosition,
ByteMask, FieldMask), NOT a plain property offset. Values 3/7/63/127 are
consecutive bit-position masks (`(1<<n)-1`).

## Hypothesis update

The initial "plain u32 offset at +0x40" hypothesis is WRONG for these
observed FFields. The observed ChildProperties for slots 102-114 appear
to be predominantly **FBoolProperty instances** carrying bit-field
metadata, not data-field offsets.

The actual `Offset_Internal` for a plain UProperty is likely somewhere
else on the FField or is stored in a **parallel array** on the UClass
(e.g. `TArray<int32> PropertyOffsets` alongside `TArray<FField*>
ChildProperties`).

Alternatively, PropertiesSize=1104 with tiny bit-metadata may mean the
class has NO reflected data-field UProperties — everything is inherited
from super, and its own ChildProperties are only its bit-flag additions.

## Next-session targets

1. Find a class with clear pointer-typed FFields (`+0x44 == 8`
   ElementSize). Scan performed this session found ZERO such — the +0x44
   field ceiling appears capped at ~24, further evidence it's bit-position
   not element-size.

2. Read UClass member offset 0x40/0x50/0x58/0x60 — those hold sub-pointers
   that may be Super/PropertiesLink/RefLink/DestructorLink lists which
   would carry per-property offset data.

3. Static-analysis approach (Ghidra): find the runtime property-read
   helper `ContainerPtrToValuePtr(void* container, int32 arrayIndex=0)`.
   Locate it by its inline shape `container + Offset_Internal + arrayIndex
   * ElementSize` and trace back where `Offset_Internal` is loaded from.
   That load site tells us the actual FField offset field.

## Next steps for next session

1. Enumerate a rich UClass's ChildProperties correctly. The buffer at
   `+0xE8` is not a plain 32-byte stride — the actual entry structure
   needs to be reverse-engineered. Suggested approach:
   - Find a UClass with well-known layout (e.g. UStruct itself, its own
     ChildProperties encode UStruct's fields — Super, PropertiesSize,
     Children, ChildProperties, MinAlignment — with predictable offsets).
   - Correlate values in candidate offset fields (+0x40..+0x50 area)
     against those known member offsets.

2. Once ChildProperties enumeration is understood, verify the
   `+0x40, +0x44, +0x48` triple hypothesis by walking a class's properties
   in declaration order and checking that offsets are strictly increasing
   and match expected sizes.

3. Add a new `PropertyOffsetEncoding::PlainRawV1` variant to
   `src/reflection_layout.rs` alongside `AddressSelectedCodeV1`. The
   decoder is trivial: `read_u32(uproperty + offset_offset)` — no
   selector, no cipher, no switch VM.

4. Update `pinned_sdk.rs::bind` to switch on encoding and skip the
   `setup_offset_programs_from_site` gate for `PlainRawV1`. Add a shape
   descriptor `PlainRawPropertyLayout { offset_offset, array_dim_offset,
   element_size_offset }` and gate by AoB verifying a live property.

5. Rewire `reviewed_layout()`:
   - `ustruct_properties_size: 0x38`
   - `ustruct_children: 0xC8`
   - `ustruct_child_properties: 0xE8`
   - `uproperty_offset: 0x40` (or per finding from step 2)
   - `uproperty_array_dim: 0x44`
   - `uproperty_element_size: 0x48`
   - Add per-field `_count32_offset` for Children +0xD0 and
     ChildProperties +0xF0 where the array-count now lives separately.

## Reproduction script

The exact CE-Lua workflow used here is captured in
`memory/shellcode-copy-xe-lua.md` §1–§3. To re-establish this evidence
from a fresh game start:

```lua
-- 1. Install shellcode-copy XeDecrypt (memory/shellcode-copy-xe-lua.md)
-- 2. Decode primary GObjects storage:
local site = <any of the 439 GObjects consumer sites>
local ins_start = site + 23
local disp = signed_disp32(ins_start + 3)
local storage_addr = ins_start + 7 + disp
local decrypted_arr = xe(readQword(storage_addr))
-- 3. Walk slots (24-byte stride, plain pointer at +0):
for slot = 0, count-1 do
  local uobj = readQword(decrypted_arr + slot * 24)
  -- read fields
end
```
