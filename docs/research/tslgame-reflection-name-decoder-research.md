# TslGame UObject, FName, and reflection-name decoder research

**Status:** Research only; discovery design and current-build evidence, not production authority
**Observed build:** PE timestamp `0x6A59CC87`, `SizeOfImage = 0x19CE9000`
**Scope:** the name path required to validate the core UObject tuple before the complete GObjects Walk, plus the distinct name path that may be required for reflection fields

## Result

The current-build failure is not a broken GNames registry. GNames is coherent,
its complete entry decoder can resolve entry zero to `None`, and the bounded
GObjects internal-index decoder closes sampled objects to their exact slots.
This research pass also recovered and live-validated the independent UObject
FName, Class, and Outer roles. The remaining production problem is to teach the
runtime discovery stage to derive those recipes from the current invocation and
apply the exactly-one validation contract before the complete GObjects Walk.

There is no defensible single operation called “decrypt the reflection name.”
The complete path has separate roles:

```text
object or field address
  -> locate that type's FName storage
  -> decode the FName comparison/display index and companion word(s)
  -> validate the selected index against the retained GNames Walk
  -> resolve the GNames slot to an FNameEntry
  -> decode the FNameEntry header and string payload
  -> apply the FName instance-number convention, if the companion is a number
```

Class and Outer pointer decoding are not part of that string conversion. They
are independent 64-bit roles needed to prove that the object carrying the name
is really a UObject of the claimed class and ownership chain.

Reflection adds an ABI fork:

- A `UField` or legacy `UProperty` is a UObject. Its reflected name must use the
  already-validated UObject `NamePrivate`/FName path; it does not get a decoder
  merely because it is reflection metadata. Epic documents `UField` as deriving
  from `UObject`, and `UProperty` as deriving from `UField`: [UField](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/CoreUObject/UField?lang=en-US),
  [UProperty](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/CoreUObject/UProperty?lang=en-US).
- An `FField`/`FProperty` is not a UObject. Epic documents a separate
  `FField::NamePrivate` of type `FName`, together with `ClassPrivate`, `Owner`,
  and `Next`; `FProperty` derives from `FField`: [FField](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/CoreUObject/FField?lang=en-US),
  [FProperty](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/CoreUObject/FProperty?lang=en-US).
  A current-build `FField` name offset or transform must therefore be discovered
  from an `FField` consumer and validated independently. It cannot be inferred
  from the UObject header.

## Current-build live UObject closure

The continuing read-only Cheat Engine/Ghidra pass found repeated current-build
consumers which agree on this UObject header:

| Role | Field | Current-build transform |
|---|---:|---|
| Object flags | `+0x08` | independent 32-bit flag transform; not an FName |
| Class | `+0x10` | independent 64-bit pointer transform |
| Outer | `+0x18` | independent 64-bit pointer transform |
| InternalIndex | `+0x20` | previously validated bounded 32-bit slot transform |
| FName index | `+0x24` | independent 32-bit name-index transform |
| FName number | `+0x28` | independent 32-bit number transform |

The name-index consumer loads `[object + 0x24]` and `[object + 0x28]`, applies
two different straight-line programs, and passes the resulting qword as an
FName. Equivalent consumers were observed at several sites, including
`0x7FF7D88B2116`, `0x7FF7D89915B7`, `0x7FF7D8BC2BD8`,
`0x7FF7E5117D81`, and `0x7FF7E6B8B3BA`. These addresses and immediates are
session fixtures only; production authority remains current-invocation
instruction decoding plus semantic selection.

For PE timestamp `0x6A59CC87`, the observed FName programs are:

```text
name_index(raw):
    x = raw ^ 0xF1A6D750
    return ror32(x, 12)
         ^ ((x << 4) & 0xFFFF0000)
         ^ 0x48925E3D

name_number(raw):
    y = raw ^ 0x88DDC39B
    return ror32(y, 8)
         ^ ((y << 8) & 0xFFFF0000)
         ^ 0x2D8059CE
```

The repeated raw number word `0xC6840DEF` decodes to zero. The varying index
word produces valid, distinct entries from the already-complete GNames Walk:

| GObjects slot | UObject | raw `+0x24` | decoded index | resolved GNames entry | decoded number |
|---:|---:|---:|---:|---|---:|
| 0 | `0x18198D10000` | `0xC417C668` | 1324 | `/Script/CoreUObject` | 0 |
| 1 | `0x18180560880` | `0x4443463C` | 100 | `Object` | 0 |
| 2 | `0x1818F2B8700` | `0x14481637` | 209 | `Interface` | 0 |
| 100 | `0x1818F8E8180` | `0x326B3014` | 25315 | `Visual` | 0 |
| 4688 | `0x18190A69A40` | `0x70BE72C1` | 20407 | `World` | 0 |
| 182158 | `0x18306C430D0` | `0x66BCE4C3` | 536478 | `TslLobby_Persistent_Main` | 0 |

All six indices are below the live GNames count `1,146,000`. Each selected
entry pointer was followed through the independently validated chunk geometry,
and the payload at entry `+0x10` produced the text shown above. This is a full
object-to-name-table closure, not a printability heuristic.

Two separately anchored pointer consumers close the other UObject roles:

```text
class(raw at +0x10):
    x = raw ^ 0x985B286A5D8E9386
    return ror64(x, 42)
         ^ (((x >> 10) & 0x003FFFFF00000000) | (x << 54))
         ^ 0xA755E96F08EBE572

outer(raw at +0x18):
    x = raw ^ 0x1E588523A1A6D74B
    return rol64(x, 1)
         ^ (((x >> 31) & 0x0000000100000000) | (x << 33))
         ^ 0xFF4B14C58EAF5E37
```

The Class program returns exact GObjects members (the live World instance
closes to class slot 4688), and the class object's Class closes to the retained
metaclass. The Outer program returns null for the sampled root package and exact
owning UObjects for non-roots; the sampled World closes to `0x18303223280`.
Together with the independently proven `+0x20` InternalIndex transform, these
results leave one coherent current-build UObject tuple for the tested cohort.

The decisive diagnosis is therefore concrete: FName failed because the code
read the wrong field and reused the wrong role's decoder. `+0x08` is protected
object-flag state in this build; the FName comparison index is at `+0x24`, its
number is at `+0x28`, and neither uses the InternalIndex program.

## Evidence and authority boundary

This note separates source authority deliberately:

1. **Current-build observations.** The PE identity, live registry geometry,
   object words, decoder instructions, and sampled closures were observed with
   read-only research tools. They are evidence for designing and testing a
   detector, but the repository explicitly prohibits Cheat Engine or Ghidra
   results from selecting a production value. See the no-static rule in
   [`CONTEXT.md`](../CONTEXT.md#the-no-static-invariant) and ADR 0009's
   [closed authority decision](../adr/0009-runtime-semantic-offset-authority.md#1-production-authority-is-closed).
2. **Repository contracts.** Source code, `CONTEXT.md`, and accepted ADRs define
   what the production pipeline consumes and which invariants it must prove.
   Existing code is implementation evidence, not proof that an embedded layout
   matches this build.
3. **Epic first-party API documentation.** Epic establishes the semantic type
   relationships—UObject owns a logical FName, FName contains name-table index
   and number concepts, and UField and FField are distinct reflection models.
   The cited pages are current public documentation. They do not publish stable
   numeric offsets for this customized TslGame build and cannot be used as a
   stock layout table.
4. **Older fixture and generated-output evidence.** The older
   `verified_tsl_uobject_layout` and prior SDK output are useful negative or
   behavioral oracles only. The fixture is bound to a different PE identity,
   and the current-build note already rejects it as authority
   ([current-build research, lines 184-196](tslgame-current-index-and-world-path-research.md#L184-L196)).

No offset, key, transform, or address in this note is a production constant.
A production candidate must be decoded from current-invocation instructions,
canonicalized by its complete typed recipe, and selected by exactly-one live
semantic validation, as required by ADR 0010
([lines 57-79](../adr/0010-pattern-assisted-bootstrap-discovery.md#L57-L79)).

## Established current-build facts

The current-build research already established all of the following:

- The attached image is PE timestamp `0x6A59CC87` with `SizeOfImage =
  0x19CE9000` ([build identity](tslgame-current-index-and-world-path-research.md#session-and-build-identity)).
- The live GNames registry remained coherent at 69 chunks and 1,146,000
  elements, and entry zero resolved to `None`
  ([lines 152-160](tslgame-current-index-and-world-path-research.md#L152-L160)).
- The current-build internal-index field is at `UObject + 0x20`. Its bounded
  decoder returned six sampled GObjects slots exactly
  ([internal-index decoder](tslgame-current-index-and-world-path-research.md#internal-index-decoder)).
- Applying that internal-index decoder to the observed word at `UObject + 0x8`
  produced values far beyond the live GNames element count. This is a decisive
  negative role check, not a partial name decoder
  ([lines 152-158](tslgame-current-index-and-world-path-research.md#L152-L158)).
- A repeat Cheat Engine pass reproduced both the positive slot closure and the
  negative `+0x8` result. The continuing pass then closed the current-build
  UObject FName, Class, and Outer roles independently, as recorded in
  [Current-build live UObject closure](#current-build-live-uobject-closure).

The remaining semantic uncertainty is in the reflection ABI beyond the UObject
header: the current PE has not yet proved whether property nodes are
UObject-backed UFields, native FFields, or a customized combination. A native
FField name cannot be inferred from the now-closed UObject FName tuple.

## Five different decoding roles

### 1. UObject `NamePrivate` / FName field decoding

Epic's `UObjectBase` API exposes separate `ClassPrivate`, `InternalIndex`,
`NamePrivate`, and `OuterPrivate` concepts and states that `GetFName()` returns
the object's logical name: [UObjectBase](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/CoreUObject/UObjectBase).
That semantic separation agrees with the repository's typed `UObjectTransforms`,
which stores independent internal-index, name, class, and outer decoders
([`engine.rs`, lines 187-203](../../src/engine.rs#L187-L203)).

The repository's [`decode_fname`](../../src/objects.rs#L253) already supports
three shapes:

- two independently decoded 32-bit words with explicit index/companion
  orientation;
- one decoded 64-bit word split into low index and high number; or
- two plain 32-bit words.

That is the right type boundary. The research pass selected the two-word shape:
the comparison index at `+0x24` and number at `+0x28`, each with its own
`BitMix32`-shaped program. The missing production work is to derive those
recipes from current-invocation instructions and persist the selected result.
`UObjectLayoutValue` already carries the offsets, word-role orientation,
secondary-name behavior, and independent decoder programs required for that
decision ([`sdk_snapshot.rs`, lines 375-422](../../src/sdk_snapshot.rs#L375-L422)).

### 2. FName component semantics

An FName is not the string bytes themselves. Epic documents `ComparisonIndex`
and optional `DisplayIndex` as references into the Names array and documents
the `Number` as stored one greater than the displayed suffix:
[FName](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Core/FName).
The repository mirrors the suffix convention by appending `number - 1`
([`objects.rs`, lines 451-457](../../src/objects.rs#L451-L457)).

The current target may use a customized companion role. The repository can
model a companion as an independent secondary GNames index rather than a number
([`engine.rs`, lines 193-199](../../src/engine.rs#L193-L199)). That behavior may
only be selected when the current code site and live semantics prove it; the
older build's orientation is not evidence for this build.

### 3. GNames/FNameEntry decoding

Once a valid index is available, GNames performs another independent chain:

```text
index
  -> chunk index and within-chunk index
  -> decode/read chunk pointer
  -> decode/read FNameEntry pointer
  -> decode entry header
  -> choose narrow or wide payload
  -> read the string
```

The current repository performs the entry-header read and string-payload read
at separate steps in [`names.rs`, lines 821-834](../../src/names.rs#L821-L834),
and its heap-pointer and entry-header decoders are separate functions
([`names.rs`, lines 837-854](../../src/names.rs#L837-L854)). The live `None`
anchor proves this registry-entry path works for the observed session. It does
not prove how a UObject produces the index supplied to that path.

This distinction matters operationally: changing the UObject name decoder
cannot repair a bad FNameEntry decoder, and changing the FNameEntry decoder
cannot turn an out-of-range UObject word into a valid index.

### 4. Class pointer decoding

The class field establishes the type of the named object. The repository has a
dedicated [`decrypt_class_pointer`](../../src/objects.rs#L183), and object parsing
reads Class separately from FName
([`objects.rs`, lines 428-465](../../src/objects.rs#L428-L465)). A candidate
Class recipe must return a retained or bounded-probe UObject whose own decoded
InternalIndex closes back to its exact GObjects slot. The class object's class
must also form a coherent metaclass relationship across several object kinds.

A canonical readable pointer alone is insufficient: native heap containers and
unrelated allocations can satisfy readability without being UClasses.

### 5. Outer pointer decoding

Outer provides ownership identity and full-name construction. The repository
has a separate [`decrypt_outer_pointer`](../../src/objects.rs#L316), and
`ObjectSnapshot::full_name` follows bounded outer links
([`objects.rs`, lines 88-105](../../src/objects.rs#L88-L105)). A valid candidate
must be null where roots are expected or close to exact UObject members, and
chains must terminate without cycles. It cannot be inferred from Class, from
the generic Xe recipe, or from one readable address.

## What “reflection name” means in each ABI

### UObject-backed reflection: UField/UProperty

Epic documents `UField` as `class UField : public UObject` and its `Next` as a
reflection linked-list edge. It also documents legacy `UProperty` as deriving
from `UField`. Therefore a UField's reflected name is its inherited UObject
logical FName. The required decoder is exactly the validated current-build
UObject name recipe:

```text
UField/UProperty address
  -> current UObject FName field and decoder
  -> GNames index
  -> existing FNameEntry resolver
```

The reflection-specific work starts at `UField::Next`, `UStruct` relationships,
and property metadata. It does not introduce a second name transform unless a
current-build consumer proves one.

Prior target output exposes a legacy `UProperty : UField` taxonomy, but it is
diagnostic only for this decision
([engine-version research, lines 199-205](tslgame-unreal-engine-version.md#L199-L205)).
The current PE must still prove that the linked property nodes are exact
GObjects members with valid UObject slot, class, name, and outer closure.

### Native reflection: FField/FProperty

Epic's `FField` is a separate reflection base with `NamePrivate: FName`,
`ClassPrivate: FFieldClass*`, `Owner: FFieldVariant`, and `Next: FField*`.
`FProperty` derives from it. In this ABI the field is not expected to appear in
GObjects, so GObjects membership is the wrong invariant.

The current repository cannot faithfully consume that path yet:

- `ObjectInfo` stores all names as results of UObject parsing
  ([`objects.rs`, lines 11-18](../../src/objects.rs#L11-L18));
- linked reflection collection requires every node to exist in the retained
  GObjects Snapshot
  ([`sdk_dump.rs`, lines 393-422](../../src/sdk_dump.rs#L393-L422)); and
- property decoding receives an `ObjectInfo`, uses the snapshot to obtain the
  property class name, and reuses the object's already-decoded name
  ([`sdk_dump.rs`, lines 432-474](../../src/sdk_dump.rs#L432-L474)).

If the current build proves an FField path, production needs a distinct
`FieldInfo`/FField-layout model with its own NamePrivate offset/decoder,
FFieldClass closure, owner variant, and next-pointer recipe. Relabeling the
existing UProperty walker as FProperty would not make it valid.

## Bounded current-build discovery procedure

The procedure below is intended first for a read-only Cheat Engine/Ghidra pass,
then for a production instruction decoder and semantic validator. Research
addresses are never copied into production; only the closed instruction grammar
and validation contract are implemented.

### Phase 0: lock the invocation

1. Re-read the live PE timestamp and `SizeOfImage`; abort the research trace if
   they are not `0x6A59CC87` and `0x19CE9000` for this note.
2. Revalidate the GNames root, counts, chunk geometry, and `None` entry.
3. Revalidate the GObjects root/count/item stride and the proven `+0x20`
   InternalIndex closure on the same bounded slot cohort.
4. Record every raw input, decoded output, code site, and process identity as
   session evidence. Do not promote addresses or immediate values into a
   production definition.

This prevents evidence from two TslGame processes or two builds from being
combined accidentally.

### Phase 1: find the UObject name consumer from its use

1. Start from code that resolves an FName through the accepted GNames geometry,
   or from a UObject name/stringification consumer, rather than assuming a
   header offset.
2. Reverse-slice the index dataflow from the GNames range check or chunk/entry
   decomposition to the load based on the UObject argument. The semantic anchor
   is the whole chain: `[object + displacement] -> decoder -> GNames index use`.
3. Decode a bounded straight-line program from that load. Preserve exact width,
   word selection, rotate direction, mask grouping, arithmetic order, branches,
   and any address/key dependency. The current internal-index research already
   demonstrates that moving one mask changes the result materially.
4. If two adjacent words are loaded, trace both to their consumers. Record
   whether each is comparison index, display/secondary index, instance number,
   or unused. Do not infer the companion role from adjacency.
5. Canonicalize sites by the full typed candidate `(field offsets, widths,
   decoder programs, word orientation, companion semantics)`. Several code
   sites that decode to the same candidate count once; distinct candidates
   remain ambiguity.

The repository's Pattern Catalog policy permits an AOB only to enumerate such a
code site. Rust must derive the actual offset and transform from instruction
semantics, and live validation must select exactly one candidate
([ADR 0010, lines 64-70](../adr/0010-pattern-assisted-bootstrap-discovery.md#L64-L70)).

### Phase 2: discover Class and Outer independently

1. Locate a bounded Class consumer whose decoded pointer is used for class or
   metaclass behavior. Reverse-slice to its UObject-relative load and decode a
   typed 64-bit pointer program.
2. Locate a bounded Outer consumer whose decoded pointer is followed during
   ownership/full-name behavior. Reverse-slice it independently.
3. Do not accept a generic pointer-decrypt call merely because its output is
   canonical. Retain the field offset, Raw/Xe/word-program recipe, key slot if
   any, and the immediate semantic consumer for each role.
4. Canonicalize each role separately. A numerically identical program does not
   authorize cross-role reuse without both code-site and live evidence.

### Phase 3: validate a joint UObject tuple without a complete walk

Use bounded `FUObjectItem` probes, not a traversal of every slot. The repository
already exposes `sample_item_pointers` specifically for that purpose
([`objects.rs`, lines 141-174](../../src/objects.rs#L141-L174)) and currently
caps its semantic cohort at 96 slots with at least four agreeing samples
([`bootstrap_discovery.rs`, lines 1557-1558](../../src/bootstrap_discovery.rs#L1557-L1558)).

For each cross-product candidate tuple, require all of the following on a
diverse cohort of roots, classes, packages, numbered instances, and ordinary
objects:

1. The decoded InternalIndex equals the sampled GObjects slot and the slot
   returns the original object pointer.
2. The primary decoded name index is non-negative, below the retained GNames
   element count, and corresponds to an accepted entry from the one complete
   GNames Walk. If a secondary index is proposed, validate and account for it
   separately.
3. Repeated reads of the same object produce the same FName components. Objects
   sharing a base name resolve to the same entry, while a proven numeric
   companion renders with the documented `number - 1` convention.
4. The decoded Class is a canonical exact GObjects member; its decoded
   InternalIndex closes to its class slot, and class/metaclass relationships are
   coherent across the cohort.
5. The decoded Outer is zero or an exact GObjects member. Following it is
   bounded, acyclic, has no self-edge, and terminates in a coherent root/package
   ownership shape.
6. The complete parsed tuple agrees on all roles simultaneously. A name decoder
   is not accepted if it only produces printable strings while Class or Outer
   fails closure.

The present semantic probe already combines cached-name resolution,
metaclass closure, and acyclic outer-chain checks
([`bootstrap_discovery.rs`, lines 1636-1642](../../src/bootstrap_discovery.rs#L1636-L1642),
[`bootstrap_discovery.rs`, lines 1788-1806](../../src/bootstrap_discovery.rs#L1788-L1806)).
It must be fed instruction-derived current-build decoder candidates rather than
the older embedded tuple.

### Phase 4: run adversarial negatives

At minimum, reject:

- the proven InternalIndex decoder applied to the candidate name word;
- raw identity at the name field;
- swapped index/companion roles;
- a decoder with mask grouping, rotate direction, or word width mutated;
- a valid GNames index produced only for one convenient object;
- readable Class/Outer pointers that do not close through GObjects;
- cyclic, self, or over-bound Outer chains;
- native heap containers treated as UObjects; and
- two distinct tuples that remain semantically valid.

Zero viable tuples is `missing` or `unsupported`; two viable tuples is
`ambiguous`; neither outcome may contain a selected value. Exactly one complete
semantic tuple is required by the repository's candidate-accounting policy
([`CONTEXT.md`](../CONTEXT.md#candidate-accounting-and-ambiguity)).

### Phase 5: decide the reflection ABI and its name path

With the core UObject tuple accepted, inspect bounded reflection roots/code
sites before committing to a property walker:

1. Follow code-derived `UStruct` child/child-property links for a small set of
   independently identified struct/class candidates.
2. Test whether linked nodes are exact GObjects members whose decoded UObject
   index, class, name, and outer all close.
   - If yes, the candidate is UObject-backed `UField`/`UProperty`; use the
     accepted UObject FName decoder unchanged.
   - If no, do not reject solely for non-membership. Test the native `FField`
     model instead.
3. For an FField candidate, start from a current-build `FField::GetName`,
   comparison, or property-lookup consumer. Reverse-slice its GNames index use
   to the FField-relative NamePrivate load and derive a separate typed decoder.
4. Validate a native FField list with bounded acyclicity, one consistent owner,
   coherent FFieldClass pointers, valid names, and property size/offset/flag
   relationships. FField nodes must not be forced through GObjects membership
   or UObject Outer semantics.
5. If both ABI models survive, report ambiguity. An older SDK taxonomy or the
   current implementation's preferred model cannot break the tie.

This phase determines whether “reflection name” is merely the accepted UObject
name path or a second FField-local FName path. In both cases the final string
still comes from the already-captured GNames/FNameEntry resolver.

## Acceptance invariants

An accepted current-build name/reflection-name result should carry, at minimum:

| Invariant | Required evidence |
|---|---|
| Build binding | One PE identity and one capture ID for code bytes, memory samples, GNames, and GObjects |
| Code provenance | Bounded instruction slice from field load through semantic consumer; no persisted RVA selection |
| Typed role | UObject Name, FField Name, FName companion, FNameEntry header, Class, or Outer—never a generic decoder |
| GNames closure | Decoded index is in range and resolves to an accepted retained GNames entry |
| Entry closure | Entry pointer/header/payload decode succeeds under the independently validated GNames recipe |
| Slot closure | InternalIndex equals source slot and maps back to the same UObject |
| Class closure | Decoded Class and metaclass relationships close through exact GObjects membership |
| Ownership closure | Outer chain is exact, bounded, acyclic, and terminates coherently |
| Reflection ABI | Exactly one of UObject-backed UField or native FField satisfies its own ownership/list/class invariants |
| Diversity | Several independent object/field kinds and both null/non-null ownership cases agree |
| Adversarial rejection | Role swaps, known wrong decoder, mutated program, readable non-object pointers, and native-container false positives fail |
| Candidate accounting | Canonicalized examined/viable/accepted counts yield exactly one accepted complete tuple |

Only after these invariants hold may the core tuple feed the complete GObjects
Walk. The repository's normative rule is that GObjects discovery must prove
slot/index agreement, FName resolution, class closure, and valid outer chains
before that one complete walk
([`CONTEXT.md`, lines 136-147](../CONTEXT.md#L136-L147)).

## Repository consequences

No production edit is justified by this research alone. Once the live decoder
is discovered, the implementation work should preserve these boundaries:

- emit one `UObjectLayoutValue` containing the independently derived current
  offsets, role orientation, and decoders;
- retain FNameEntry decoding in `GNamesValue`/the GNames adapter rather than
  merging it into the UObject recipe;
- retain Class and Outer as their own `WordDecoder64` values;
- if the build uses native FFields, add a distinct FField layout/evidence value
  rather than overloading `UObjectLayoutValue` or `ObjectInfo`;
- make reflection-layout evidence state which ABI its field names and links use;
  and
- continue from retained `CompletedGObjectsStage` state after the walk rather
  than invoking a second registry capture.

The current production path still stops at
[`complete_reflection_layout_stage`](../../src/sdk_runtime.rs#L231), and its
existing reflection collector requires linked fields to be present in the
GObjects Snapshot. Discovering a UObject name decoder removes the first naming
gate; it does not by itself complete reflection-layout discovery or add native
FField support.

## Unresolved questions

1. Which bounded instruction grammar should enumerate the repeated UObject
   FName consumers without encoding a current-build RVA or selecting generic
   FName serialization sites?
2. Which additional bounded samples contain non-zero FName numbers and provide
   an adversarial live check of the `number - 1` rendering convention?
3. Does the current PE expose UObject-backed UProperty nodes, native FProperty
   nodes, both as compatibility mirrors, or a customized hybrid?
4. If FField is present, is its NamePrivate plain FName storage or protected by
   a field-local transform distinct from UObject NamePrivate?
5. Which sample cohort supplies enough numbered names, root outers, non-root
   outers, classes, packages, and reflection nodes to distinguish all viable
   tuples without starting the complete GObjects Walk?

The UObject name itself is no longer guessed for this observed build: it closes
through live GNames. Until the reflection-ABI and production-discovery questions
close with exactly-one current-invocation evidence, however, reflection-layout
discovery must still report unsupported/ambiguous instead of consuming a
research fixture.

## 2026-07-24 reflection-layout promotion update

The current target is the customized UE4.16.3-based TslGame lineage documented
in [tslgame-unreal-engine-version.md](tslgame-unreal-engine-version.md). Its
retained reflection nodes close as legacy UObject-backed `UField`/`UProperty`
objects. Production must not relabel this graph as the later native
`FField`/`FProperty` model.

The observed module identity is PE timestamp `0x6A59CC87`, image size
`0x19CE9000`, SHA-256
`17F13F0B9E100CEC5A02150604FFCC97477C7CBFCDCE606F62BCBD86045D9F20`.
The reviewed current-build code locators are:

- `tslgame-reflection-ustruct-linker-v2`, whose linker site was observed at RVA
  `0x644CF0`; and
- `tslgame-reflection-field-constructor-v2`, whose initializer site was
  observed at RVA `0x6C32F2`.

Each locator had one live/static match in this build. The RVAs are research
identity only. The production catalog stores the AOB and closed
`reflection_layout_v2` decoder kind; it derives bounded member-displacement
candidates from current module bytes and never selects by the recorded RVA.

The exactly-one legacy layout closed as follows:

| Semantic role | Selected member |
|---|---:|
| `UField::Next` | `+0x30` |
| `UStruct::SuperStruct` | `+0x38` |
| `UStruct::PropertiesSize` | `+0x50` |
| `UStruct::Children` | `+0x70` |
| `UStruct::MinAlignment` | `+0xD0` |
| `UProperty::ArrayDim` / `ElementSize` | `+0x38` / `+0x3C` |
| `UProperty::PropertyFlags` | `+0x48` |
| plain owner-relative property offset | `+0x50` |
| property type references | `+0x90` / `+0x98` |
| `UBoolProperty` byte offset/masks | `+0x91` / `+0x92` / `+0x93` |
| `UEnum::Names` / entry FName index | `+0x48` / `+0x0` |
| `UFunction::FunctionFlags` | `+0x124` |

The field-chain evidence distinguishes roles that happen to be numerically
nearby. `UStruct + 0x70` produced mixed `UProperty`/`UFunction` Children chains.
`+0x58` was a property-only PropertyLink head and `UProperty + 0x80` was its
separate property-only successor, so neither may impersonate legacy Children or
`UField::Next`. The dominant `+0x30` Next chain retained 649 of 653 same-owner
links; four retained outliers were accounted rather than silently discarded.
The sparse `+0x40` links were rejected. The old address-selected property
offset at `+0x60`, the unrelated aggregate counter at `+0x280`, the enum entry
word at `+0x4`, and neighboring function words were also rejected by their
semantic cohorts.

Replay fixtures preserve both reviewed instruction regions. Tests require one
complete layout and cover truncated grammar, stack-frame displacement
exclusion, ambiguous alignments, unrelated aggregate counters, omitted and
wrong field links, property-only heads, sparse coincidental chains, and bounded
metadata outliers. The outlier policy allows at most five percent (with one
small-cohort allowance) while still requiring positive role-specific evidence;
it is not a fallback to a known layout.

A live release capture with the earlier all-samples metadata predicate reached
this selector after exactly 1,146,000 GNames entries and 226,912 GObjects slots,
then failed closed at `ArrayDim`/`ElementSize` because of a retained outlier.
The bounded-cohort regression is now covered offline. The requested final live
rerun was not performed because Windows UAC consent for protected-process
attachment was canceled; this is a validation limitation, not authority for a
different ABI or layout.

## 2026-07-25 SetupOffset / V3 promotion update

The V2 displacement-counting decoder was replaced by the V3 semantic decoder
(ADR 0010) that follows the catalog-authorized `UStruct::Link` direct call into
the current-invocation `UProperty::SetupOffset` bounded integer program.

Current-build locators (same PE identity `0x6A59CC87`):

- `tslgame-reflection-ustruct-linker-v3`, whose linker site was observed at RVA
  `0x644CF0`. The AOB is unchanged from V2; the decoder kind is now
  `reflection_layout_v3`.
- `tslgame-reflection-member-zeroer-v3`, whose AOB (`83 A3 20 01 00 00 00 ...`)
  matches one site at RVA `0x6C32F2`. The containing function zeros four
  consecutive dwords at `+0x120..+0x12C`. This site is not a genuine
  `UFunction` consumer but contributes `0x124` to the member-displacement
  candidate pool. The `select_function_flags` semantic validator (which reads
  u32 values from retained `Function`/`DelegateFunction` objects and validates
  flag-like semantics) is the production authority for `UFunction::FunctionFlags`;
  the catalog entry merely enumerates a code site containing the offset.
  The V2 entry `tslgame-reflection-field-constructor-v2` (same AOB) was
  conclusively rejected as an unrelated large-struct zeroer operating on
  non-reflection members.

The `SetupOffset` helper at RVA `0xA523F4` decodes from the current
`UStruct::Link` and reveals:

- `ArrayDim` at `+0x38` (unchanged)
- `ElementSize` at `+0x64` (previously misidentified as `+0x3C` via V2
  displacement counting; live `+0x64` values match property semantics—
  Float/Int `4`, Object `8`, Bool/Byte `1`, Array/String `16`)
- Encoded `Offset_Internal` scattered across bytes `+0x88`, `+0x50`, `+0x60`,
  `+0x3C`, with a hash-selector reading `+0x78` to choose among 50 inverse
  transform cases
- All transform immediates and the selector modulus are parsed from the current
  helper and are not production constants

The revised layout closed identically for most roles but differs in three
fronts:

| Role | V2 (stale) | V3 (current) |
|---|---:|---:|
| `UProperty::ElementSize` | `+0x3C` | `+0x64` |
| Property offset storage | `+0x50` (plain) | `+0x88` (primary cipher byte) |
| Property offset encoding | `Plain` | `AddressSelectedCodeV1` |

`UFunction::FunctionFlags` remains at `+0x124`, now selected by the semantic
flag validator after `0x124` enters the candidate pool through the new V3
member-zeroer entry. The old research table claiming `ElementSize +0x3C` and a
plain offset at `+0x50` is superseded. All instruction fixtures, catalog
entries, replay fixtures, and tests have been updated to the V3 layout; the V2
decoder kind, V2 code paths, and the stale `+0x3C`/`+0x50` assertions have been
removed from production and test code.

The offline full-reflection-layout replay closes all 16 roles (SuperStruct,
PropertiesSize, MinAlignment, Children/Next, ArrayDim, ElementSize, PropertyFlags,
encoded Offset_Internal, type references, BoolProperty masks, Enum names/index,
and FunctionFlags) against the retained fake-memory cohort. The live `ArrayDim`/
`ElementSize` zero-ElementSize regression test also passes under the V3
program-based decoder.

## 2026-07-27 FunctionFlags locator correction

The `+0x124` FunctionFlags conclusion above is superseded. The stricter
role-specific refresh proved that the member-zeroer was unrelated code and that
`+0x124` is consumed as small parameter-buffer metadata in the relevant
function. A genuine Native-dispatch consumer nominates `UFunction + 0xE8`, and
the varied retained function cohort selects it uniquely. The member-zeroer was
removed from the production catalog. See
[tslgame-reflection-function-flags-refresh-20260727.md](tslgame-reflection-function-flags-refresh-20260727.md)
for the exact static/live match accounting, AOB rationale, semantic probes, and
remaining live-acceptance boundary.

## 2026-07-27 UEnum entry-orientation correction

A fresh Driver Memory Transport capture against PID `10180` reached the retained
ReflectionLayout selector after completing the GNames and GObjects stages, then
failed closed at `UEnum.Names/name-index`. The diagnostic retained under
`output-sdk-driver-20260727-202050-skip-data/diagnostics/` accounted for 45
examined member candidates, zero viable candidates, and zero accepted
candidates. No SDK was promoted.

The process and the read-only reconstructed module remain bound to PE timestamp
`0x6A59CC87`, `SizeOfImage = 0x19CE9000`, and SHA-256
`17F13F0B9E100CEC5A02150604FFCC97477C7CBFCDCE606F62BCBD86045D9F20`.
This is the same identity as the reviewed reflection evidence above. The
catalog locators and the `UEnum::Names +0x48` array role did not drift.

The failure was selector/fixture drift. Production derived the UEnum entry word
from `UObjectTransforms::name_index_high`, forcing `entry +0x4` for this
invocation. That flag describes the independent protected UObject-name decoder
word and is not authority for the plain FName layout stored in UEnum pairs. The
reviewed live entries instead carry the non-`None` enumerator index at
`entry +0x0`; `entry +0x4` resolves to the `None` companion and cannot close the
role.

The selector now evaluates both bounded FName word orientations (`+0x0` and
`+0x4`) against every retained UEnum cohort and requires exactly one complete
`(Names member, name-index word)` pair. It no longer accepts a word orientation
from UObject discovery. Replay coverage proves the current-build `+0x0` result
at the catalog/live-selector boundary and separately proves that two distinct
semantically closing orientations remain ambiguous. No Pattern Catalog entry
or known numeric layout was added to production selection.

### Live acceptance and readable-pointer rejection

The next Driver Memory Transport retry (`output-sdk-driver-20260727-211959-skip-data`)
again completed GNames and GObjects but produced no viable UEnum pair. A later
Process Memory Transport retry (`output-sdk-process-20260727-221414-skip-data`)
made the remaining false positive observable: both `(Names +0x48, word +0x0)`
and `(Names +0x58, word +0x4)` passed the previous bounded-name predicate.

A read-only Cheat Engine scan of 1,412 representative objects distinguished
the candidates semantically. Entries under `+0x48` contained ordinary FName
indices in the low dword and enum values in the adjacent qword. The apparent
`+0x58/+0x4` names were instead the high dwords of aligned, readable user-space
heap pointers such as `0x0000029F56FA5E20`; their adjacent qwords were allocation
metadata, not enumerator values. A plain UEnum FName scalar therefore cannot be
accepted when its complete eight-byte storage aliases a readable canonical heap
address. Replay coverage preserves this live-shaped failure mode.

With that semantic rejection in place, the Process Memory Transport capture at
`output-sdk-process-20260727-222055-skip-data` selected the intended UEnum role
and emitted the SDK successfully: 1,146,016 names and 227,044 object slots were
captured. The later optional runtime reattach failed closed because the
catalog-authorized GWorld stores yielded no viable World storage; the emitted
SDK and `sdk-index.json` were deliberately preserved.

The GWorld failure was not a stale locator. `--skip-data-sections` had omitted
the bulk writable snapshot, while the catalog selector still tried to obtain
its 16 decoded store qwords only from that snapshot. The production selector
now falls back to bounded live reads for exactly those catalog-authorized
eight-byte storages; it still performs no writable-image scan. The succeeding
Process Memory Transport capture at
`output-sdk-process-20260727-223226-skip-data` completed both attachments and
runtime discovery with the same 1,146,016-name/227,044-object accounting.

The selected workflow exposed a representation-only manifest drift: 18 hashed
property path steps used their generated C++ spellings (`_hash`) instead of the
schema-13 raw reflection spellings (`*hash`). Each replacement was checked
against its exact package, owner kind, owner, and property in the enriched
index. The canonical catalog now also binds the exact
`Engine.PlayerController::*f354dd8dab` property fingerprint to
`AcknowledgedPawn` for presentation.

Runtime discovery cannot consume that presentation overlay, so the
`AcknowledgedPawn` detector now falls back, only when the canonical declaration
name is absent, to the unique directly declared encrypted UObject reference
whose normalized target is exact `Engine.Pawn`. The current fingerprint includes
`EncryptedObjectProperty`, `TEncryptedObjectPtr<APawn>`, one 16-byte element,
and the exact normalized target; two such declarations remain ambiguous in
replay coverage. No property name or member offset is hard-coded by the fallback.

The final Process Memory Transport workflow at
`output-selected-process-20260727-225645-skip-data` published the selected Rust
catalog, provenance, and discovery report. `camera_manager` and `root_component`
closed uniquely. `local_pawn` examined both authorized alternatives but remained
missing because neither `AcknowledgedPawn` nor inherited `Controller::Pawn`
contained enough non-null exact Pawn terminals in the current live state. The
exact reflected numeric aliases `LOCAL_PAWN` and `ACKNOWLEDGED_PAWN` still
published at `0x4C8`; no runtime recipe was fabricated for the null state.

This run also established a read-only attachment fallback for protected targets.
When Toolhelp module enumeration returned access denied despite a successful
`OpenProcess`/`ReadProcessMemory` attachment, the process transport queried the
target PEB through the existing handle and read `ImageBaseAddress`. The resolved
base (`0x00007FF729D30000`) was then checked through the ordinary PE/module
capture path. This avoids a driver round trip without hard-coding the current
module base.
