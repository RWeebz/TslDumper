# SDK runtime-layout architecture recommendation

Date: 2026-07-27

## Scope and authority boundary

This note resolves the architectural review requested before implementation of
the supplied flat `Sdk` layout block. It combines repository policy, current
source behavior, retained research, and one read-only Cheat Engine inspection
of PID 44868. The inspected `TslGame.exe` reported timestamp `0x6A59CC87` and
`SizeOfImage = 0x19CE9000`, matching the reviewed build identity's PE fields.

Cheat Engine observations in this note are research evidence. Under
`docs/CONTEXT.md`, they may correct a reviewed build-pinned definition and shape
semantic candidates, validators, and fixtures, but they do not select a value in
the Current-Invocation Semantic Authority route.

The architectural recommendation is to keep one deep capture boundary backed by
typed recipes. The proposed flat block is an oracle or optional output adapter,
not an input schema. ADR 0019 records that decision.

## Decisive findings

### GObjects has three decoding boundaries

For the inspected process:

- `module + 0x11DBACE0` contained the encrypted array-root value;
- the current Xe routine resolved that value to a readable array;
- `module + 0x11DBACE8` reported 226,912 slots;
- slots had stride `0x18` and a UObject pointer at item `+0x0`;
- the item UObject pointer was directly readable (Raw), not Xenuine-decoded; and
- core fields in the referenced UObject required their accepted field-specific
  bit-mix transforms before internal-index, class, outer, and name semantics
  held.

Thus `GObjectsArrayEncoding = Xenuine` describes only the root transition.
`FUObjectItemObjectEncoding = Xenuine` is false for this build. A walker that
flattens those boundaries can resolve the registry correctly and still corrupt
every object read.

An integer was observed at item `+0x10`, consistent with the proposed serial
member, but observation alone does not prove its lifecycle semantics. It should
be added only as an optional slot-identity role with before/after stability
tests, not as a top-level consumer constant.

### Reflection roles were inverted or flattened

Read-only live chains showed:

- `UStruct.Children = 0x70`; for `CoreUObject.Object`, `+0x58` was null while
  `+0x70` held the child head;
- `UStruct.PropertyLink = 0x58`, with the property-only chain using the
  UProperty link successor at `+0x80`;
- `UEnum.Names = 0x48`, entries of stride `0x10`, and the FName name index in
  entry word `+0x0`; entry word `+0x4` was zero across the sampled enums;
- `UFunction.FunctionFlags = 0xE8`; varied samples produced recognizable flag
  bitsets, including static/const combinations consumed by SDK rendering;
- `UFunction.Native = 0x108`; native samples held executable pointers inside the
  module; and
- `UFunction +0x124` held small parameter-related values, not flags.

The current semantic selector's local `UEnum` word `+0x4` hardcode and its
`UFunction.FunctionFlags = 0x124` hardcode are therefore regressions. The
existing enum fixture mirrors the first bug, and the function selector derives
its role from an unrelated code site plus weak numeric plausibility.

UProperty research already shows that `0x78` is an address displacement used by
one selector instruction. It is not the location of a stored encrypted offset.
The accepted fact is the complete 50-case address-selected decoder program,
whose storage reads include `+0x88` and other case-specific locations.

### Current implementation gaps

The implementation currently hard-caps GObjects at one million reported slots
and bounds an individual name read at 256 bytes. It reads item `+0x0` as a raw
pointer but does not represent that decoding separately from the array root, and
it does not use the proposed serial member for stability evidence. These are
representation and safety-policy gaps; the inspected live count of 226,912 does
not hit the current object-count cap.

The build-pinned definition already uses UEnum entry word `+0x0`, but its
consumed UFunction flags role is `+0x124`. The semantic selector hardcodes both
UEnum entry word `+0x4` and UFunction flags `+0x124`. Fixing the pinned definition
does not fix semantic discovery: each authority route needs its own correction
and tests, with no cross-route fallback.

## Field-by-field disposition

| Supplied claim | Disposition | Recommended representation |
|---|---|---|
| `GObjectsCount = 0x11DBACE8` | Confirmed for the reviewed build | Count storage in the build-pinned registry recipe; semantic route must derive it. |
| `GObjectsArray = 0x11DBACE0` | Confirmed for the reviewed build | Array-root storage in the registry recipe, never a standalone sufficient locator. |
| `GObjectsArrayEncoding = Xenuine` | Confirmed for the root transition | Typed root `PointerDecoding::Xe`. Do not apply it to items. |
| `FUObjectItemSize = 0x18` | Confirmed | `GObjectsItemLayout.stride`. |
| `FUObjectItemObject = 0x0` | Confirmed | Item UObject-pointer member. |
| `FUObjectItemSerialNumber = 0x10` | Plausible, not semantically closed | Optional slot-identity member after lifecycle/stability validation. |
| `FUObjectItemObjectEncoding = Xenuine` | Rejected | Item pointer decoding is `Raw` for this build. |
| `MaximumObjects = 4000000` | Reclassified | Source-owned Capture Safety Policy; adopt only with windowing, checked arithmetic, stress, and corruption tests. |
| `GNamesHeader = {0x0,0x8,0x10}` | Confirmed but incomplete alone | Typed header fields within the full GNames root/decoding recipe. |
| `GNamesElementsPerChunk = 0x41C8` | Confirmed | Validated chunk geometry; core `CHUNK_SIZE` output. |
| `GNamesEntryString = 0x10` | Confirmed | Entry-layout string member. |
| `MaximumNameLength = 1024` | Reclassified | Capture Safety Policy, not engine layout or authority. |
| `UObjectFlags = 0x08` | Confirmed for reviewed build | Consumed pinned sanity/layout role when needed. |
| `UObjectClass = 0x10` | Confirmed only with transform | UObject layout plus complete 64-bit field decoder. |
| `UObjectOuter = 0x18` | Confirmed only with transform | UObject layout plus complete 64-bit field decoder. |
| `UObjectInternalIndex = 0x20` | Confirmed only with transform | UObject layout plus complete 32-bit decoder. |
| `UObjectNameIndex = 0x24` | Confirmed only with transform | UObject/FName layout plus accepted word orientation and decoder. |
| `UObjectNameNumber = 0x28` | Confirmed only with transform | UObject/FName layout plus accepted word orientation and decoder. |
| `UObjectHeaderSize = 0x30` | Confirmed boundary | Aggregate size/bound used to validate core UObject reads. |
| `UFieldNext = 0x30` | Confirmed | Reflection role. |
| `UStructSuper = 0x38` | Confirmed | Reflection role. |
| `UStructPropertiesSize = 0x50` | Confirmed | Reflection role. |
| `UStructChildren = 0x58` | Rejected | `Children = 0x70` for the reviewed build. |
| `UStructPropertyLink = 0x70` | Rejected | `PropertyLink = 0x58`; persist only with its distinct successor and a consumer. |
| `UPropertyFlags = 0x48` | Confirmed | Reflection role. |
| `UPropertyEncryptedOffset = 0x78` | Rejected as a member offset | `0x78` is code-site evidence; retain the complete address-selected decoder program. |
| `UPropertyElementSize = 0x64` | Confirmed | Reflection role. |
| `UPropertyArrayDim = 0x38` | Confirmed | Reflection role. |
| `UPropertyMetadata = 0x90` | Rejected as a generic role | Model only the type-specific data actually consumed at `+0x90`/companions. |
| `UFunctionNative = 0x108` | Live-confirmed candidate | Use as role-specific validation evidence; persist only when a production consumer reads it. |
| `UFunctionFlags = 0xE8` | Live-confirmed and consumed | Correct both pinned layout and independent semantic role selection. |
| `UEnumNames = 0x48` | Confirmed | Persist with entry stride and accepted FName word orientation; current entry name-index word is `+0x0`. |

## Recommended module boundary

Callers should ask one GObjects capture module for an accounted Object Snapshot.
They should not resolve roots, decrypt items, or coordinate batch reads
themselves. The module owns:

1. root resolution and count-relation validation;
2. checked cardinality and address arithmetic;
3. bounded/windowed item reads;
4. per-item pointer decoding and optional slot-stability checks;
5. UObject field decoding and semantic validation;
6. exact terminal accounting and retained snapshot construction; and
7. diagnostics that identify the failed boundary.

The narrow input is the composition of `GObjectsRegistryRecipe`, nested
`GObjectsItemLayout`, complete `UObjectLayoutValue`, and `CaptureSafetyPolicy`.
The reflection walker separately consumes a role-complete
`ReflectionLayoutValue` and the retained snapshot.

This keeps the module deep: the public operation is small while corruption,
batching, transformations, accounting, and error classification remain hidden
inside the implementation.

## Implementation sequence for the later `$implement` pass

No implementation is part of this review. The recommended test-first sequence
is:

1. Add live-shaped failing replay tests for UEnum word orientation and
   UFunction flags, including adversarial plausible companion values.
2. Make enum role selection consume the accepted UObject/FName orientation;
   replace the unrelated UFunction code-site assumption with role-relevant
   candidate nomination and multi-object semantic validation.
3. Correct the exact-identity pinned definition and its frozen fixtures for
   `FunctionFlags = 0xE8`; retain `UEnum` entry word `+0x0`.
4. Split root and item pointer decoding in the GObjects recipe and walker. Add
   root-Xe/item-Raw, relocation, corruption, checked-overflow, and exact
   accounting tests.
5. Add optional serial-based stability only after a fixture proves its role and
   before/after behavior. A pointer double-read remains the minimum stability
   check when serial evidence is absent.
6. Move four-million-object and 1024-byte-name bounds into a source-owned policy;
   add stress tests before raising current limits.
7. Version detached layout evidence if new item-decoding or slot-identity fields
   are serialized; reject old evidence instead of defaulting it.
8. Run the focused suites, full suite, architectural code review, and one
   identity-matched pinned capture before committing.

## Review conclusion

Do not implement the supplied block verbatim. Adopt its confirmed values only in
the typed role that owns them, correct the rejected roles, and keep operational
limits outside authoritative layout. The walking failure should be diagnosed at
the exact root/item/UObject/stability boundary; the current live registry count
is below the existing one-million cap, so increasing `MaximumObjects` alone
cannot explain or repair the observed current-build traversal risk.
