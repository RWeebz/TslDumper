# TslGame current-build index decoder and World-path research

**Status:** Research only; current-build evidence and architecture input, not accepted policy
**Observed build:** PE timestamp `0x6A59CC87`, `SizeOfImage = 0x19CE9000`
**Scope:** the internal GObjects index decoder, the live `UWorld` ownership and actor branches, and the remaining implementation seams for Xe/ChunkSize reuse

## Result

The current build contains a closed, bounded decoder for the **GObjects internal index at object offset `0x20`**. Its decompiler-preserving bit mix is correct. Moving the `0x0FFF0000` mask outside the `OR` is not equivalent: that external form failed all six live slot checks, while the bounded program returned the sampled GObjects slot exactly in every case.

The live World trace also disproves two current architecture assumptions:

- the actor-container edge is `Level + 0xF0 --Xe--> native heap container`, not a retained `UObject` boundary;
- pointer recipes are part of the discovered path. They alternate between Xe and raw storage and cannot safely be discarded when a discovery result is converted to generated offsets.

The ownership branch was traced structurally through a one-element LocalPlayers array to a controller, but the exact current-build reflected names for GameInstance, LocalPlayer, and PlayerController were not independently resolved. Those roles therefore remain **structural current-build candidates**, not policy authority.

No production code, normative policy, or ADR was changed by this pass.

## Authority boundary

This note deliberately separates three kinds of information:

- **Current-build evidence:** bytes, instructions, raw words, decoded pointers, GObjects membership, array geometry, and negative candidates observed in the process identified below.
- **Fixture/diagnostic interpretation:** offsets used by the existing external consumer and class-name hints from an older object dump. These help identify hypotheses but are not acceptance authority.
- **Policy:** the existing no-static, typed-candidate, closed-grammar, alias-canonicalization, and exactly-one-semantic-survivor requirements in [CONTEXT.md](../CONTEXT.md) and the current ADRs. This pass does not relax them.

All process addresses and values below are diagnostic for this session only.

## Session and build identity

The live process selected for the pass was the main `TslGame.exe` process (PID `36544`, 171 modules), rather than its seven-module sibling. The attached module and the Ghidra program agreed on the following identity:

| Field | Live/Ghidra value |
|---|---:|
| Module base | `0x7FF7D83A0000` |
| PE timestamp | `0x6A59CC87` |
| `SizeOfImage` | `0x19CE9000` |
| Ghidra program | `/current-6A59CC87/TslGame_dump.exe` |
| Ghidra image range | `0x7FF7D83A0000..0x7FF7F2088FFF` |
| Local dump SHA-256 | `17F13F0B9E100CEC5A02150604FFCC97477C7CBFCDCE606F62BCBD86045D9F20` |

The Ghidra program had 76,420 functions at observation time. That count describes analysis state, not file identity.

The live GObjects root used for validation was:

| Field | Value |
|---|---:|
| encrypted root storage | `0x7FF7EA15ACE0` |
| raw root word | `0xFCCA93FF9058452D` |
| Xe-decoded item base | `0x1819AB60000` |
| item count | `0x37660` (226,912) |
| item stride | `0x18` |

## Internal-index decoder

### Anchored code site and bytes

Ghidra function `FUN_7ff7d87380e8` spans `0x7FF7D87380E8..0x7FF7D87385D5`. Five callers in `FUN_7ff7d8737170` reach it at `0x7FF7D87376A9`, `0x7FF7D87376EF`, `0x7FF7D8737735`, `0x7FF7D873777B`, and `0x7FF7D8738045`.

The bounded transform begins at `0x7FF7D873811E`. The transform bytes through the final branch XOR are:

```text
41 8B 51 20
81 F2 F3 91 B0 1F
8B C2
8B DA
C1 E8 04
25 00 00 FF 0F
C1 E2 1C
0B C2
C1 CB 14
35 72 68 AC 70
33 D8
```

The next instruction is the signed comparison against the live GObjects count (`CMP EBX,[...]`), followed by a rejecting branch. That immediate consumer is part of the semantic anchor.

The corresponding instruction grammar is:

1. load a 32-bit word from `[object_register + 0x20]`;
2. XOR it with an immediate;
3. copy the value into two closed dataflow branches;
4. form a right-shifted, masked term and a left-shifted term, then `OR` them;
5. rotate the untouched branch right;
6. XOR the mixed branch with a final immediate;
7. XOR both branches;
8. compare the result against the current GObjects count and reject out-of-range values.

Candidate decoding should accept register aliases only after canonicalizing this dataflow. `OR` may be normalized to `XOR` only after proving that the two bit domains are disjoint.

### Decompiler-preserving program

For a 32-bit raw word `raw`:

```text
x       = raw ^ 0x1FB091F3
rotated = ror32(x, 20)
mixed   = ((x >> 4) & 0x0FFF0000) | (x << 28)
index   = rotated ^ mixed ^ 0x70AC6872
```

A suitable typed representation is:

```text
internal_index_offset = 0x20
WordDecoder32 {
    xor_key:     0x1FB091F3,
    rotate_right: 20,
    shift_left:   28,
    left_mask:    0xFFFFFFFF,
    shift_right:   4,
    right_mask:   0x0FFF0000,
    final_xor:    0x70AC6872,
}
```

The important grouping is:

```text
((x >> 4) & 0x0FFF0000) | (x << 28)
```

The external whole-mask variant instead evaluates:

```text
((x >> 4) | (x << 28)) & 0x0FFF0000
```

That form erases the high nibble produced by `x << 28` and is observably wrong.

### Six live slot validations

Each positive validation sampled a GObjects item, read its object pointer, decoded the object's word at `+0x20`, and required all of the following:

- decoded index equals the sampled slot;
- `item_base + decoded_index * 0x18` returns the same object pointer;
- the decoded index is below the live count;
- the Xe-decoded class pointer closes back through the class object's decoded `+0x20` index to the exact corresponding GObjects item.

| Sampled slot | Object | raw `object+0x20` | bounded result | whole-mask result | class slot closure |
|---:|---:|---:|---:|---:|---:|
| 0 | `0x18198D10000` | `0x98911C15` | 0 | `0x60000000` | 3983 |
| 1 | `0x18180560880` | `0x98811C05` | 1 | `0x60000001` | 3984 |
| 2 | `0x1818F2B8700` | `0x98B11C35` | 2 | `0x60000002` | 3984 |
| 100 | `0x1818F8E8180` | `0x9ED11A55` | 100 | `0x60000064` | 3984 |
| 4688 | `0x18190A69A40` | `0xBD903914` | 4688 | `0x70001250` | 3984 |
| 182158 | `0x18306C430D0` | `0xE07D64D9` | 182158 | `0xA002C78E` | 4688 |

All whole-mask results are above the live GObjects count. Raw identity is also above the count for all six samples. The positive and negative outcomes therefore distinguish the programs without relying on a single convenient object.

### Internal index is not a name-index recipe

This evidence proves one role only: **GObjects internal index at `UObject + 0x20`**. It does not prove a GNames/name-index decoder.

The existing external consumer applies its `decrypt_c_index` expression to a word at `object + 0x8` for name lookup. Applying the now-verified internal-index program to that role produced values between 4,230,471,603 and 4,235,714,547 for the six samples, all well above the revalidated live GNames element count of 1,146,000 (`0x117C90`). This is a negative role check, not a discovery of the correct name layout.

Production types and generated output must therefore distinguish at least `internal_index_decoder` from `name_index_decoder`. Reusing a bit program across those roles requires independent code-site and live semantic evidence.

For session identity only, the existing GNames root was also revalidated to `0x181804721E0`, with 69 chunks, 1,146,000 elements, and entry zero decoding to `None`. The complete GNames/Xe evidence remains in [tslgame-production-aob-research.md](tslgame-production-aob-research.md); it was not rediscovered here.

### Repeat Cheat Engine verification and UObject parsing consequence

A follow-up read-only Cheat Engine MCP pass reattached to the same main process
and independently reproduced the role separation above. The live module still
reported timestamp `0x6A59CC87` and `SizeOfImage = 0x19CE9000`. Disassembly at
`0x7FF7D873811E` still loaded `[r9+0x20]`, executed the bounded decoder, and
compared its result directly with the current GObjects count at
`0x7FF7EA15ACE8`. The same six sampled objects again decoded to their exact
GObjects slots, while their words at `+0x8` decoded through that program to
out-of-range values. The GNames root independently remained coherent at 69
chunks and 1,146,000 elements, with entry zero resolving to `None`.

This distinguishes a working registry from a missing object-to-registry recipe.
The complete UObject parse requires four separately evidenced roles:

```text
FUObjectItem -> UObject pointer
UObject internal-index field -> GObjects slot
UObject name field -> FName/GNames index and companion semantics
UObject class and outer fields -> decoded UObject pointers
```

The first two roles were closed at this point in the investigation. The
continuing pass subsequently found independent current-build consumers for the
remaining roles and closed them against the same live cohort. The exact field
map, decoder programs, and resolved names are recorded in
[TslGame UObject, FName, and reflection-name decoder research](tslgame-reflection-name-decoder-research.md#current-build-live-uobject-closure).

This does not make the older `verified_tsl_uobject_layout` fixture authoritative:
that fixture remains bound to PE timestamp `0x6A57791B`. Production must still
derive the now-observed `0x6A59CC87` recipes from current-invocation instructions
and select them through the documented exactly-one semantic validation.

## Verified World graph

`Raw` below means the stored word is already the consumer pointer. `Xe` means the stored word must be passed through the current Xe inverse routine before dereference. GObjects membership proves object identity at a pointer, but it does not by itself prove a property name.

### Root and CurrentLevel-shaped branch

| Edge | Stored/raw value | Recipe | Result | Validation and authority |
|---|---:|---|---:|---|
| module `+0x11DFA228` -> World | `0xF9F2779E3058452D` | Xe | `0x18306C430D0` | exact GObjects slot 182158; retained current-build World identity from the completed GWorld pass |
| World `+0x228` -> Level | `0xF9CB851E9058452D` | Xe | `0x1831A3D7080` | exact slot 182159, class slot 4523; `+0x228` is an external fixture interpretation until exact current reflection selects the property |
| World `+0xC8` -> same Level | `0xF9CB851E9058452D` | Xe | `0x1831A3D7080` | identical live alias; likely persistent/current-level relationship, but equality cannot decide the semantic field |

The duplicate `+0xC8` and `+0x228` values are an explicit negative for known-value or equality-based property selection. Exact retained declarations are required to name the `CurrentLevel` edge.

### Actor-container branch

| Edge/layout | Stored/raw value | Recipe | Result |
|---|---:|---|---:|
| Level `+0xF0` -> container | `0xF9D54C529058452D` | Xe | `0x1831559D680` |
| container `+0x0` TArray data | `0x182AE0A8080` | Raw | `0x182AE0A8080` |
| container `+0x8` count | `135` | scalar | 135 |
| container `+0xC` capacity | `170` | scalar | 170 |
| each non-null element | pointer word | Raw | exact GObjects member |

The container is **not a retained UObject**. Decoding its `+0x20` word with the verified internal-index program did not close to its address in GObjects, and a class-like read at `+0x10` did not produce a valid class closure. This is a native heap container holding TArray-like headers.

For the header at container `+0x0`:

- 135 entries were read;
- 133 were non-null exact GObjects members;
- indices 8 and 111 were null;
- the first four objects were duplicated at pairs `0/7`, `1/6`, `2/5`, and `3/4`;
- there were 129 unique non-null objects (130 unique values if null is included).

A competing raw header exists at container `+0x10`:

| Component | Value |
|---|---:|
| data | `0x182A280B380` |
| count | 129 |
| capacity | 204 |
| membership | 128 non-null exact GObjects members plus one null |

Its value set is an exact subset of the first header's set; the first header has one additional non-null object (`0x182B2360BA0`). The active external consumer reads container `+0x0`, but that is fixture behavior, not enough to establish which native array has the intended reflected meaning. Exact semantic selection between `+0x0` and `+0x10` remains unresolved.

### GameInstance/LocalPlayers/PlayerController-shaped branch

| Edge/layout | Stored/raw value | Recipe | Result | Validation and authority |
|---|---:|---|---:|---|
| World `+0xA70` -> candidate GI | `0xFB1A3B8E7058452D` | Xe | `0x18272E238F0` | exact slot 136164, class slot 654; unique strong structural candidate in the bounded scan |
| candidate GI `+0x50` TArray data | `0x18292D0D180` | Raw | `0x18292D0D180` | plausible header, count 1, capacity 4 |
| TArray element 0 -> candidate LocalPlayer | raw word not retained in the session transcript | Xe | `0x18319FF9FC0` | exact slot 165335, class slot 1573 |
| candidate LocalPlayer `+0x38` -> candidate controller | `0xFAA77B239058452D` | Xe | `0x182AC426E00` | exact slot 187887, class slot 1752 |

This is an end-to-end structural chain: a World member yields a GObjects member containing a one-element array whose Xe-decoded element is another GObjects member, and that object's `+0x38` Xe edge yields a third GObjects member. The current-build class names and exact retained declarations for those three roles were not independently resolved, so the labels remain provisional.

Bounded negative candidates materially narrow the result:

- World `+0x2A0`, the old external GameInstance fixture, is zero in this session;
- World `+0x3E0` Xe-decodes to `0x183069F4E10`, exact slot 187883/class slot 115. A Ghidra reader also consumes that field, but an older dump labels the class slot as GameState-shaped, so it was rejected as GameInstance; the old name is diagnostic only;
- candidate GI arrays at `+0x120` and `+0x2B0` had raw elements but did not terminate in the verified controller-shaped chain.

Outer-chain acyclicity and exact current class-name closure were not rederived because the current outer/name layouts were outside this bounded pass. They remain mandatory acceptance checks.

## Static implementation and consumer gaps

These are implementation observations already inspected during this pass; they are not new policy.

### XeDecrypt and ChunkSize reuse

The complete current Xe and GNames evidence is already recorded in [tslgame-production-aob-research.md](tslgame-production-aob-research.md). The remaining implementation work is narrow:

- [`discover_xe_decrypt`](../../src/bootstrap_discovery.rs#L409) enumerates a broad pattern and selects `raw_sites.last()`. It also admits configured static storage slots. It does not yet decode the guarded keyed instruction grammar, canonicalize equivalent slot aliases, then require exactly one semantic inverse-pair survivor.
- [`verified_tsl_gnames_recipe`](../../src/bootstrap_discovery.rs#L775) is timestamp/image-gated but still supplies static RVAs, keys, and the verified chunk size. The semantic count-layout probe can validate geometry, but production still lacks the complete code-derived accessor/constructor/grow decoder that emits `ChunkSize` rather than importing `0x41C8` from the verified profile.
- Promotion still needs fixture tests for instruction aliases, malformed/truncated negatives, duplicate alias normalization, zero and noncanonical decoded pointers, and typed none/ambiguous outcomes.

### Pointer recipes are lost at the discovery boundary

The internal ownership candidates retain recipes such as `game_instance_recipe`, array-data and element recipes, and `player_controller_recipe`, but conversion near [`RuntimeDiscoveryValue`](../../src/sdk_snapshot.rs#L520) and the ownership result construction in [`runtime_offsets.rs`](../../src/runtime_offsets.rs#L2332) reduces the public result to member offsets/array layout. The offset generator then matches an `ArrayField` primarily for its field offset around [`offset_generator.rs`](../../src/offset_generator.rs#L694), so generated output loses the component pointer recipes and, for LocalPlayers, does not preserve the full data/count/capacity interpretation needed by a consumer.

The current trace requires all of these semantics:

```text
World --Xe--> GameInstance candidate
GameInstance + 0x50 --Raw TArray data--> encrypted element
element --Xe--> LocalPlayer candidate
LocalPlayer + 0x38 --Xe--> PlayerController candidate

Level + 0xF0 --Xe--> native container
container + 0x0 --Raw TArray data--> raw actor elements
```

Offsets alone cannot reconstruct those paths safely.

### Actor schema and validator do not fit the live shape

The current actor discovery path in [`runtime_offsets.rs`](../../src/runtime_offsets.rs#L365) expects a Level property boundary typed as a `UObjectReference` and validates the resulting container as an exact GObjects class. [`RuntimeDiscoveryValue::ActorArrayPath`](../../src/sdk_snapshot.rs#L535) likewise describes a path crossing a UObject reference. The live container fails that identity test because it is native heap state.

The actor-array semantic validator also requires every captured pointer to be an actor member around [`runtime_offsets.rs`](../../src/runtime_offsets.rs#L2806). The active live array contains two nulls and four duplicate pairs, so an all-elements predicate rejects the same shape the current external consumer successfully filters.

The model needs a typed native-container edge plus independent recipes for container, array data, and elements. Its semantic validator must define bounded null/tombstone handling and duplicate behavior while still requiring strong non-null membership/class evidence. Exact reflection or another current-build semantic discriminator is still needed to choose between container headers `+0x0` and `+0x10`.

### External/Dumper meaning mismatch

The active external consumer calls Level `+0xF0` `ACTORS_ARRAY`, although that offset points to an Xe-encrypted container; the Dumper model separates `ACTOR_CONTAINER` from a container-local `ACTORS_ARRAY`. Those outputs are not currently interchangeable.

The external also reuses `decrypt_c_index` at `object + 0x8` for GNames, while the bounded current-build code proves the decoder only for internal GObjects index at `+0x20`. Fixing the mask grouping is necessary for the proven role but does not validate that name-index use.

## Pipeline architecture and readiness

### Keep the production seam at one deep `LiveCapture` module

The accepted architecture gives one deep `LiveCapture` module a small interface:
an attached `MemoryReader`, captured module, validated Pattern Catalog, and
capture request go in; one detached capture result comes out. Bootstrap ordering,
the complete registry walks, reflection capture, runtime discovery, and retained
live state are implementation details behind that interface.

The current CLI still exposes that ordering to its caller. In
[`capture_and_emit`](../../src/main.rs#L273), `main` sequences pre-GNames
discovery, the GNames Walk, GObjects/UObject discovery, the GObjects Walk,
reflection-layout completion, and then `capture_single_pass`. This is a shallow
seam: the caller must know which stages are legal and which retained state each
one consumes.

The retained stage types in [`sdk_runtime.rs`](../../src/sdk_runtime.rs#L42) are
the correct implementation direction, but the handoff is incomplete:

- `CompletedGNamesStage` owns the one retained GNames cache;
- `CompletedGObjectsStage` owns that cache plus the one retained Object Snapshot;
- [`complete_reflection_layout_stage`](../../src/sdk_runtime.rs#L221) always
  fails closed because complete reflection-layout discovery is not implemented;
- its declared success type is only `DiscoveredBootstrap`, which contains
  recipes and evidence but not the retained registries; and
- [`capture_single_pass`](../../src/sdk_runtime.rs#L401) initializes GNames and
  GObjects again and performs both complete walks again.

Consequently, simply making `complete_reflection_layout_stage` return its current
declared type would violate the Operational SDK Baseline. The deep module should
continue from `CompletedGObjectsStage`, enrich the retained object records needed
for the accepted reflection layout, capture declarations, and run all requested
runtime detectors without restarting either registry walk. `main` should not
receive or sequence the internal typestates. `MemoryReader` remains the real
adapter seam because both process/driver memory and `FakeMemory` exercise it.

### The Pattern Catalog is still an intended interface, not a runtime input

The accepted YAML Pattern Catalog interface is explicitly documented as not yet
implemented by the CLI. Production still reads hardcoded families and storage
constants from [`bootstrap.rs`](../../src/bootstrap.rs#L13). This matters to the
current pass because the needed Xe guarded-call, GNames accessor/constructor,
internal-index, reflection-layout, and GWorld grammars must be catalog-selected
closed decoder kinds whose complete decoded candidates are validated live.
Adding another hardcoded current-build branch would bypass rather than complete
that interface.

### Runtime path evidence needs a deeper detached interface

Schema 6 can reconstruct the accepted UObject and reflection decoder/layout
programs, but `RuntimeDiscoveryValue` cannot reconstruct the paths observed here.
A durable runtime path must retain, for each edge:

- the source and destination semantic roles;
- the member or module-relative offset;
- `Raw` versus current-invocation `Xe` decoding;
- the native/UObject/inline/array transition kind; and
- complete data/count/capacity offsets plus data and element recipes for arrays.

This should be one typed path-recipe interface consumed by both provenance and
rendering, rather than additional booleans or naming conventions spread across
the external consumer. The deletion test is decisive: if this module were
removed, every consumer would have to rediscover the same decryption and
dereference rules. Centralizing them provides leverage and locality.

The current `GWorld` runtime record also has no dependency on the accepted
bootstrap decrypt record and does not retain whether raw or Xe decoding selected
the World. Ownership and actor records depend on `GWorld` but likewise discard
the recipes they used internally. A closed schema migration is therefore needed
before these paths can be replayed or audited end to end. That migration
implements the existing typed-evidence decision; it does not authorize any
observed offset as a default.

### Consumer contract reconciliation

The intended generated/consumer traversal is:

```text
module + UWORLD
  --read, Xe--> World
  + CURRENT_LEVEL
  --read, Xe--> Level
  + ACTOR_CONTAINER
  --read, Xe--> native container
  + ACTORS_ARRAY
  --Raw header data/count/capacity--> actor slots
  --per-element recipe--> ActorStore addresses

World + GAME_INSTANCE
  --read, Xe--> GameInstance
  + LOCAL_PLAYER
  --Raw TArray data/count/capacity--> element slot
  --read, Xe--> LocalPlayer
  + PLAYER_CONTROLLER
  --read, Xe--> PlayerController
```

`CURRENT_LEVEL` already has an exact reflection selector in
[`offset-selections.yaml`](../../offset-selections.yaml#L351). The native ownership
members remain Runtime Semantic Discovery under ADR 0009. The external consumer
must consume `ACTOR_CONTAINER` as the Level member and `ACTORS_ARRAY` as the
container-local header offset; its present use of `ACTORS_ARRAY` for the first
edge collapses a pointer transition. LocalPlayers output must also retain the
array components and element recipe instead of emitting only the field offset.

### Independent full-pipeline blockers

Even after the discoveries in this note are implemented, the current branch is
not live-ready:

1. complete reflection-layout discovery still stops the production capture
   after the GObjects Walk;
2. the Pattern Catalog loader/validator and current closed decoder kinds are not
   wired into the CLI;
3. the native actor-header candidate is still ambiguous (`+0x0` versus `+0x10`);
4. exact current identities and outer-chain evidence for the ownership branch
   remain incomplete;
5. the runtime does not produce `BoneArray` or `TrajectoryGravityZ`, while the
   Offset Generator requires both; and
6. the self-contained suite passes, but its three live-only tests are ignored and
   no current-schema end-to-end live capture has crossed the gates above.

The 2026-07-23 self-contained baseline was `183 passed, 0 failed, 3 ignored`
from `cargo test --all-targets`. That result validates the modeled interfaces and
fixtures; it is not evidence that the live pipeline completes.

## Acceptance gaps and limitations

The evidence is sufficient to reject the whole-mask decoder and the retained-UObject actor-container assumption. It is not sufficient to confirm the full production pipeline. Remaining acceptance work is:

1. discover the current name-index field and decoder from its own bounded code site and validate it against live GNames;
2. resolve exact retained declarations/current class names for CurrentLevel, GameInstance, LocalPlayers, and PlayerController, including outer-chain checks;
3. semantically select the intended native actor header (`+0x0` versus `+0x10`) without treating current external behavior as authority;
4. carry pointer recipes and full array component layout through `RuntimeDiscoveryValue`, snapshot generation, and consumer output;
5. replace broad/match-order Xe selection and profile-supplied GNames geometry with the closed, canonicalized, exactly-one candidate decoders already called for by policy;
6. add positive fixtures and adversarial negatives before promotion.

The transient process addresses, offsets, keys, and array contents in this note remain current-build fixtures. They must not become policy constants merely because they closed successfully in this session.

## 2026-07-25 build-pinned GObjects companion correction

The first elevated default build-pinned run attached to the same exact module
identity but failed before registry reads because its `RootLocator` compared the
array-storage target with the wrong nearby RIP-relative operand. The failure was
replayed deterministically against the exact reconstructed PE (SHA-256
`17F13F0B9E100CEC5A02150604FFCC97477C7CBFCDCE606F62BCBD86045D9F20`) and then
minimized to the current consumer bytes in
`tests/fixtures/pinned_sdk/current_gobjects_consumer.hex`.

The catalog/pinned AOB remains:

```text
41 8B 51 20 81 F2 ?? ?? ?? ?? 8B C2 8B DA C1 E8 ??
25 ?? ?? ?? ?? C1 E2 ?? 0B C2 C1 CB ?? 35 ?? ?? ?? ??
33 D8 3B 1D ?? ?? ?? ?? 7D ?? 48 83 3D ?? ?? ?? ?? 00
48 8B 05 ?? ?? ?? ??
```

Stable opcodes and register flow are fixed. XOR/shift/rotate constants, RIP
displacements, and the short rejecting branch are wildcarded because they are
build-varying operands rather than identity. Read-only Cheat Engine scanning
found exactly one executable-module match at live address `0x7FF7D873811E`
(RVA `0x39811E`). Ghidra independently decoded the same bytes at the same
image-relative site.

Both tools agreed on the relevant instructions:

```text
site + 0x25  3B 1D ........       CMP EBX,[0x7FF7EA15ACE8]
site + 0x2D  48 83 3D ........ 00 CMP QWORD PTR [0x7FF7E881DA00],0
site + 0x35  48 8B 05 ........    MOV RAX,[0x7FF7EA15ACE0]
```

The `+0x25` comparison target is exactly eight bytes after the encrypted array
storage and directly bounds the decoded UObject internal index. Cheat Engine
read the adjacent count as `0x37660` (226,912), within the accepted live bound.
The `+0x2D` target is instead a separate decrypt-storage guard at module RVA
`0x1047DA00`; treating it as the count produced the observed false delta
`-0x193D2E0` and was rejected.

The accepted pinned extraction therefore uses the `+0x35` load for array
storage and the `+0x25` compare with displacement offset two/instruction length
six for the `array + 8` companion constraint. The Pattern Catalog AOB and its
closed `g_objects_storage_v1` decoder do not change: semantic mode already
enumerates all decoded RIP-relative targets and selects the coherent nearby
array/count pair through live bounds and keyed-array readability. The correction
is confined to the exact-identity-gated pinned locator plus its replay fixture.

### Bounded reflection-link membership correction

After the locator correction, an elevated pinned run reached GNames metadata
closure (`1,146,000` elements, `69` chunks) and then rejected the first sampled
UStruct because its `Children` link, `0x18198D21770`, was absent from the fixed
first-4,096-slot snapshot. This was a sampling-boundary failure, not a rejected
layout.

Read-only Cheat Engine evidence closed the child independently. Its raw
`UObject+0x20` word was `0xE0806404`; the accepted InternalIndex program decoded
that word to slot `6017`. With the retained array base `0x1819AB60000` and stride
`0x18`, the corresponding item address is:

```text
0x1819AB60000 + 6017 * 0x18 = 0x1819AB83418
```

Cheat Engine read `0x18198D21770` from that exact item, matching the linked
pointer byte-for-byte. The rejected rule—requiring every link target to be
present in the first 4,096 retained samples—therefore produced a false negative
for any valid later slot.

Pinned sanity now validates Class, Outer, Super, Children, and Next links with a
bounded one-object closure: read the link target's InternalIndex, decode it with
the reviewed program, require the slot to be in range, and require that exact
GObjects item to contain the original pointer. This neither expands the sample
nor starts a second complete walk. A regression covers a valid link at slot
`6017` plus a same-index/different-pointer rejection.

## 2026-07-24 implementation update: SDK-first runtime reattachment

The earlier “one deep `LiveCapture` attachment” recommendation is superseded by
[ADR 0013](../adr/0013-sdk-first-runtime-reattach.md). Production now preserves
the exactly-once registry rule across two process attachments:

```text
first attachment
  -> bootstrap and one complete GNames/GObjects Walk
  -> reflection declarations
  -> verify and emit the C++ SDK plus sdk-index.json
  -> close the process handle

second attachment to the same PID
  -> reload and verify sdk-index.json
  -> verify module identity and capture provenance
  -> restore the accepted current-session XeDecrypt recipe
  -> discover GWorld and the remaining runtime paths
  -> enrich sdk-index.json
```

The non-serialized runtime handoff retains the Object Snapshot, decrypt recipe,
capture request, and provenance. This keeps absolute addresses private and
ephemeral while allowing the runtime phase to identify the current World
without another registry scan. Replay instrumentation proves the second phase
performs zero GObjects-array reads.

The phase boundary also changes failure behavior. A first-phase failure emits
only an `sdk_capture` diagnostic. Once the SDK and base JSON exist, a
second-phase failure preserves them and writes a `runtime_reattach` diagnostic
with `sdk_preserved = true`; it cannot publish partial or stale runtime values.
Automatic bootstrap/runtime discoveries are visible as read-only TUI rows, and
generation is an explicit `--generate` mode rather than an accidental
consequence of selector state.

The two-phase replay and focused tests pass. A final protected-process run was
requested but Windows UAC consent was canceled, so live completion of the new
second phase remains unverified in this session. The earlier live evidence and
the numbers in this research note remain diagnostics/fixtures, not production
selection authority.

## 2026-07-25 build-pinned live acceptance

The next elevated build-pinned run showed that the first 4,096 retained object
slots contained aggregate owners but no UObject-backed property node. Pinned
sanity therefore now expands only the reviewed reflection links needed to close
its fixed samples: up to 64 retained aggregate owners, at most 4,096 unique
links, `UStruct::Children` through `UField::Next` at `+0x30`, and
`UStruct::PropertyLink` through the property-only successor at `+0x80`. Every
expanded node must first close through its decoded InternalIndex and exact
GObjects item. This is bounded sample closure, not a second registry walk.

An elevated PowerShell run against the exact reviewed module identity then
completed successfully with exit code zero. The final capture summary was:

```text
names reported/accepted:     1,146,000 / 1,145,547
objects reported/accepted:     226,912 /   226,912
object sanity samples:               16
aggregate sanity samples:             8
property sanity samples:             16
reflection omissions:               379
complete GNames walks:                 1
complete GObjects walks:               1
```

The full GObjects walk accounted for all 226,912 slots in about 2.6 seconds.
The process remained attached through capture, rendering, and transactional
publication. The ordinary `output` directory was held open by the Ghidra JVM,
so the successful acceptance run used the fresh sibling `output-pinned` rather
than weakening the replace-on-success contract or terminating an unrelated
tool. Publication produced 145 C++ headers containing 5,698 UObject-derived
class declarations, 3,654 value-struct declarations, and 1,411 enums, plus
`NamesDump.txt` and `ObjectsDump.txt`.
