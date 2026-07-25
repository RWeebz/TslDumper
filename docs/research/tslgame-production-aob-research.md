# Production bootstrap AOB research: `XeDecrypt` and `GNames`

**Status:** current-build research evidence, not a production catalog entry

**Observed build:** `TslGame_dump.exe`, PE timestamp `0x6A59CC87`

**Scope:** bootstrap dependencies `XeDecrypt` and `GNames` only

## Result

The current production executable supports three useful pattern shapes:

1. a unique UObject-index consumer that resolves the current `XeDecrypt`
   routine-storage slot;
2. a broad guarded keyed-call shape that remains useful for enumerating
   `XeDecrypt` aliases during research; and
3. an `UnrealNames.cpp` consumer shape that leads to the `GNames` accessor.

Neither raw pattern is unique. That is expected. The production-safe result comes
from decoding every match into typed candidates, canonicalizing aliases, and
requiring exactly one candidate to pass live semantic validation. This follows the
catalog contract in [ADR 0010](../adr/0010-pattern-assisted-bootstrap-discovery.md#L43-L99).

For this build:

- the function-level `XeDecrypt` consumer matches exactly once in Cheat Engine
  and exactly once in Ghidra, and its RIP-relative load at match offset `0x52`
  resolves the confirmed storage research anchor;
- the guarded keyed-call shape produces 2,647 live raw matches, but the observed
  routine slots used by the relevant bootstrap paths resolve to one normalized
  inverse routine pair;
- the `GNames` consumer shape produces two static matches and two live matches,
  both decoding to the same accessor/guard/key/storage tuple; and
- the decoded live `GNames` root passes the strongest available semantic test:
  69 populated chunks, 1,146,000 elements, and canonical initial Unreal names
  beginning with `None`.

All addresses, keys, offsets, counts, and routine bytes below are observations for
PE timestamp `0x6A59CC87`. They are fixtures for decoder and validator tests, not
values to persist in the runtime Pattern Catalog.

## Authority boundary

Ghidra and Cheat Engine were used only to inspect the authorized executable and
its attached process. They are evidence sources, not runtime authorities. A
production implementation must derive its result from the catalog pattern,
closed typed decoder, and live semantic validator. It must not persist an RVA,
key, layout, match index, or tool result. This is also why the existing
`raw_sites.last()` selection is insufficient even when it happens to locate a
call-compatible routine; see
[`discover_xe_decrypt`](../../src/bootstrap_discovery.rs#L409-L492) and the policy
against match-order authority in [ADR 0010](../adr/0010-pattern-assisted-bootstrap-discovery.md#L87-L99).

The local PE and live module agreed on image base and image size during this
session:

| Property | Observed value |
| --- | --- |
| SHA-256 | `17F13F0B9E100CEC5A02150604FFCC97477C7CBFCDCE606F62BCBD86045D9F20` |
| File size | 432,967,680 bytes |
| PE timestamp | `0x6A59CC87` |
| `SizeOfImage` | `0x19CE9000` |
| Image base | `0x7FF7D83A0000` |
| Live process | `TslGame.exe`, PID 36544 at observation time |

The PID and load address are ephemeral. The PE identity agrees with the existing
identity record in
[`tslgame-unreal-engine-version.md`](tslgame-unreal-engine-version.md#L25-L48).

## `XeDecrypt`

### Why the existing pattern is not a locator

The current bootstrap constant is:

```text
48 8B 05 ?? ?? ?? ?? FF D0 48 8B D0
```

It is documented in [`src/bootstrap.rs`](../../src/bootstrap.rs#L13-L25), and the
discovery path currently takes the last raw site before scanning writable
storage. In the live module this pattern matched **25,969** sites. The last site
was at RVA `0xF13766F`, inside an unrelated `GObjects` consumer. It loaded routine
storage RVA `0x1047DA28` and used consumer key `0x483ECE6E`.

That result is useful negative evidence: the byte sequence recognizes a common
indirect call idiom, not `XeDecrypt` identity. Match count, scan order, and the
last match cannot be semantic evidence.

### Accepted current-build code locator

The promoted Pattern Catalog locator is the complete UObject internal-index
consumer surrounding the indirect XeDecrypt call:

```yaml
id: tslgame-xedecrypt-uobject-index-consumer-v2
target: xe_decrypt
aob: "48 89 5C 24 08 57 48 83 EC 30 48 8B F9 84 D2 0F 85 ?? ?? ?? ?? 8B 51 20 81 F2 ?? ?? ?? ?? 8B C2 8B DA C1 E8 ?? 25 ?? ?? ?? ?? C1 E2 ?? 0B C2 C1 CB ?? 35 ?? ?? ?? ?? 33 D8 3B 1D ?? ?? ?? ?? 7D ?? 48 83 3D ?? ?? ?? ?? 00 48 8B 0D ?? ?? ?? ?? 75 ?? 48 8B 05 ?? ?? ?? ?? 48 8B D1 B9 ?? ?? ?? ?? FF D0 48 8B D0"
decoder: xe_decrypt_storage_v1
max_matches: 4
```

Cheat Engine found one live module match at RVA `0x335454`. Ghidra independently
found one static match at the same RVA. Static and live bytes agreed. The
`mov rax, [rip+disp32]` at match offset `0x52` ends at offset `0x59` and resolves
storage RVA `0x1047DA28` in this observed build.

The RVA is a research anchor only. Production obtains the storage candidate by
decoding the matched RIP-relative instruction, then checks readability, the
routine prefix and ABI, bounded executable extent, keyed variants, and live
semantics. One raw match therefore narrows enumeration but does not itself
authorize the routine.

The signature wildcards branch displacements, RIP-relative displacements, the
consumer key, and the build-specific integer transform constants. It retains
the function prologue, register flow, transform instruction shapes, guard,
indirect call, and result retention that classify this specific consumer.

### Rejected repeated data-table locator

The supplied data signature begins at storage-table RVA `0x1047DA18`. Its first
wildcarded pointer is at match offset `+0x08`, its second is at `+0x10`, and the
second pointer corresponds to the `0x1047DA28` research anchor. A long zero-filled
region is followed by a repeated byte/ASCII lookup tail.

Cheat Engine found **59** matches for the complete supplied data form and
**297** matches for the distinctive tail alone. The generator could not produce
a unique data AOB. Selecting one of those matches would require a match index,
known RVA, or pointer value, all of which are forbidden production authority.
Keep this pattern as navigation and negative evidence only.

### Rejected broad consumer shape

The earlier guarded consumer shape remains useful for enumerating research
aliases but is not selective enough for the production catalog:

```yaml
id: tslgame.xedecrypt.guarded-keyed-call.v1
target: XeDecrypt
aob: "48 83 3D ?? ?? ?? ?? 00 75 ?? 48 8B D1 B9 ?? ?? ?? ?? 48 8B 05 ?? ?? ?? ?? FF D0 48 8B D0"
decoder: xedecrypt_guarded_keyed_call_v1
```

The displacement and immediate fields remain wildcarded. The decoder, rather
than the AOB string, must validate instruction boundaries and operands:

1. `cmp qword ptr [rip+disp32], 0` followed by a conditional branch;
2. source value copied into the second Microsoft x64 argument register;
3. an immediate consumer key loaded into the first argument register;
4. a RIP-relative load of an indirect routine slot;
5. `call rax`; and
6. the return value retained for the surrounding consumer or compared with a
   paired inline fallback.

The pattern produced **2,647** live matches. Decoding those matches yielded four
`(guard, key, storage)` tuples across the observed `.DA00/.DA28` and
`.DE00/.DE28` aliases. The slots all resolved to the same routine pair. This is
why the candidate identity must be based on normalized routine semantics and ABI,
not on the consumer key, storage alias, or raw match.

A narrower static probe ending in `4C 8B F8` found 40 Ghidra sites. They contained
12 distinct `(storage, key)` combinations across seven storage aliases, yet all
seven observed `+0x20/+0x28` pairs contained the same routine pointers. This
independently confirms that storage and key are consumer evidence, not routine
identity.

### Current routine-pair fixture

The live `.DE00` pair was:

| Slot | Live target | Extent | Observed transform after `mov rcx, rdx` |
| --- | --- | --- | --- |
| `+0x20` | `0x7FF4F7511B98` | 35 bytes through first `ret` | `rol rcx, 0x59`; `xor rcx, 0x65D236F8`; `rol cl, 0xDA`; `xor rcx, 0xFFFFFFFFF58A73C2` |
| `+0x28` | `0x7FF4F7511BBB` | 35 bytes through first `ret` | `xor rcx, 0xFFFFFFFFF58A73C2`; `rol cl, 0x26`; `xor rcx, 0x65D236F8`; `rol rcx, 0xA7` |

Both routines begin with `48 8D 05 rel32; 48 8B CA`, share LEA target
`0x7FF4F751CA5F`, return through `rax`, and are exact inverses. The current body
overwrites `rcx` from `rdx`, so the immediate key is not consumed by this build's
routine body. The decoder must still extract and validate the two-argument ABI and
consumer key because future bodies may use it. The existing runtime declares
that ABI as `extern "system" fn(u32, u64) -> u64`; see
[`src/decrypt.rs`](../../src/decrypt.rs#L8-L35).

The current attachment exposes equivalent adjacent keyed storage pairs at both
the `.DA20/.DA28` and `.DE20/.DE28` aliases. Recipe construction therefore
canonicalizes those pairs by their ordered live routine entry points and keyed
ABI before counting distinct identities. It retains the lowest storage tuple as
the deterministic invocation-local representative. A regression fixture proves
that equivalent pairs collapse while pairs resolving different routine entries
remain ambiguous and fail closed.

### Closed decoder output

`xe_decrypt_storage_v1` enumerates the RIP-relative targets decoded from the
accepted code site. The owning live validator must reduce those targets to a
typed candidate containing:

- guard address and the decoded branch/fallback relationship;
- the invocation-local consumer key;
- every routine-storage alias contributing to the candidate;
- the primary and paired routine targets read from those slots;
- the validated two-argument ABI and return register;
- bounded routine extents ending at the first accepted `ret`;
- relocation-normalized routine bodies; and
- the decoded forward/inverse transform relationship.

The storage aliases and keys are evidence attached to the candidate. They are not
its canonical identity. A detached schema that requires selecting one arbitrary
`routine_storage_rva` would reintroduce match-order authority and should be
changed or made explicitly invocation-local before this pattern is promoted.

### Required validator

The live validator should:

1. require all decoded slot and routine addresses to be canonical and readable;
2. check the accepted prefix, ABI, bounded extent, return register, and forbidden
   control-flow/opcode policy used by the JIT copy path;
3. prove the pair is inverse from the closed transform grammar;
4. execute several deterministic round trips through copied routines;
5. compare the routine result with inline fallback results at multiple decoded
   consumer sites and inputs when that fallback is present;
6. canonicalize aliases by normalized pair plus ABI/semantics; and
7. accept exactly one complete normalized pair.

Zero complete pairs is a discovery failure. More than one complete normalized
pair is ambiguity, not permission to choose a match.

## `GNames`

### First-party semantic classification

Ghidra found four `UnrealNames.cpp` source-path strings referenced by two nearby
functions, `FUN_7ff7d874d808` and `FUN_7ff7d874e060`. Their decompilation contains
the expected name-pool behavior:

- diagnostics referring to `UnrealNames.cpp` line `0x37e` and hardcoded-name
  duplication;
- a call to accessor `FUN_7ff7dae585d0`;
- chunk addressing using `index / 0x41C8` and
  `(index % 0x41C8) * 8`;
- entry header semantics where bit 0 selects wide text and `header >> 1` is the
  decoded name index; and
- encrypted entry headers with payload beginning at entry offset `0x10`.

This supplies first-party behavior for classifying the accessor. It is stronger
than accepting a readable pointer tree merely because its counts look plausible.

### Proposed consumer pattern shape

The two classified consumers share this pattern:

```yaml
id: tslgame.gnames.unreal-names-accessor.v1
target: GNames
aob: "E8 ?? ?? ?? ?? 48 8B 08 48 83 3D ?? ?? ?? ?? 00 75 ?? 48 8B D1 B9 ?? ?? ?? ?? 48 8B 05 ?? ?? ?? ?? FF D0 ?? 8B ??"
decoder: gnames_unreal_names_accessor_v1
```

The final three wildcarded bytes are not unconstrained. The decoder must require
a valid `mov retained_register, rax`. The current two encodings are `48 8B F0`
and `4C 8B E0`.

The pattern matched exactly two sites both statically and in the live module:

| Site RVA | Current bytes after indirect call | Decoded call target RVA | Guard RVA | Consumer key | Storage RVA |
| --- | --- | --- | --- | --- | --- |
| `0x3AD995` | `48 8B F0` | `0x2AB85D0` | `0x1047DE00` | `0x483ECE62` | `0x1047DE28` |
| `0x3AE33D` | `4C 8B E0` | `0x2AB85D0` | `0x1047DE00` | `0x483ECE62` | `0x1047DE28` |

Thus the current accounting is **two raw matches -> one canonical consumer
tuple**. Static and live bytes agreed at both sites. The call target is the
classified accessor, while the keyed indirect call decrypts its returned value.

### Accessor-derived current-build fixture

Bounded analysis of the accessor and its constructor/grow helpers derives the
following typed facts:

| Fact | Current observation | Derivation |
| --- | --- | --- |
| Encrypted root storage RVA | `0x12082ED0` | accessor RIP-relative load |
| Root chain | decrypt key `0x483ECE07`, dereference; decrypt key `0x483ECE5E`, dereference; decrypt key `0x483ECE79` | accessor instruction sequence |
| Root object size | `0x18` | constructor allocation/initialization |
| Chunks field | offset `0`, key `0x483ECEBE` | constructor and grow helper |
| Chunk-count field | offset `8`, key `0x483ECE1A` | constructor and grow helper |
| Element-count field | offset `0x10`, key `0x483ECE5F` | constructor and increment helper |
| Count width | 8 bytes | field accesses |
| Elements per chunk | `0x41C8` (16,840) | consumer division and grow allocation |
| Chunk allocation | `0x20E40` bytes | `0x41C8 * 8` pointer slots |
| Entry-header field | offset `0`, key `0x483ECE91` | entry readers/builders |
| Entry payload | offset `0x10` | entry builder and readers |
| Header recipe | bit 0 = wide; index = header >> 1 | entry builder/readers |

The consumer key `0x483ECE62` is a wrapper fact and is deliberately separate from
the three root-chain steps. None of these observed values belongs literally in
the YAML pattern. The production decoder must recover them from validated current
instructions.

### Live semantic closure

Cheat Engine followed the decoded chain in the attached process:

```text
module + 0x12082ED0
  raw 0x102B7BA2105845DE -> decrypt -> 0x7FF7EA422EC0
[0x7FF7EA422EC0]
  raw 0x102B7BA2F05845DE -> decrypt -> 0x7FF7EA422EB0
[0x7FF7EA422EB0]
  raw 0xFCFF71BC5058452D -> decrypt -> 0x00000181804721E0
```

The 24-byte root object then decoded as:

| Field | Decrypted live value |
| --- | --- |
| chunks table | `0x00000181804E0010` |
| chunk count | `0x45` = 69 |
| element count | `0x117C90` = **1,146,000** |

The count relationship holds exactly:

```text
ceil(1,146,000 / 16,840) = 69
```

The chunk table contained 69 non-null canonical pointers at indices 0 through 68,
followed by null. Chunk 0 began with canonical entry pointers, and the first entry
slab decoded to these names in order:

```text
None
ByteProperty
IntProperty
BoolProperty
FloatProperty
ObjectProperty
NameProperty
DelegateProperty
```

This is a strong current-build semantic confirmation of `GNames`, not merely a
plausible memory layout. The production validator should reproduce the semantics
without relying on these particular addresses, counts, or strings as its sole
authority.

### Closed decoder output

The reviewed production scope for `gnames_unreal_names_accessor_v1` is
deliberately root-only. It must:

1. decode the relative call and validate the retained-result instruction;
2. decode the guarded consumer's key and routine-slot reference;
3. follow only bounded, recognized control-flow shapes into the accessor;
4. extract a typed root recipe: encrypted storage, ordered decrypt/dereference
   steps, and final root result;
5. canonicalize the two consumer sites only when that complete root recipe
   agrees; and
6. reject unsupported consumer, retained-result, call, or root-chain shapes
   rather than widening the decoder heuristically.

Constructor, grow, increment, and entry-reader observations above remain
independent research evidence and test oracles. This decoder version does not
turn them into a second instruction grammar. The existing bounded live GNames
validator derives the root fields, keys, count widths, chunk geometry, and entry
header behavior, then requires exactly one complete semantic recipe. A future
build that cannot close those facts uniquely requires a separately reviewed
decoder version; it is not permission to embed the observed values.

### Required validator

For each complete candidate, the live validator should require:

1. canonical, readable addresses at every root step;
2. a readable, non-overlapping root object of the decoded size;
3. positive bounded chunk and element counts;
4. `chunk_count == ceil(element_count / elements_per_chunk)`;
5. exactly `chunk_count` readable canonical chunk pointers, with boundary checks
   on the first and last chunks;
6. readable sampled entry pointers across multiple chunks, not only chunk 0;
7. valid decoded headers, bounded payloads, encoding/termination checks, and both
   narrow/wide handling where samples exist;
8. `None` plus at least three independent Unreal name anchors sampled from the
   candidate pool; and
9. exactly one canonical candidate after deduplicating the two consumer sites.

Two raw matches that decode to the same complete recipe are aliases. Two distinct
complete recipes that both validate are an ambiguity and must fail closed.

## 2026-07-25 build-pinned GNames locator correction

The identity-gated default SDK route originally reused the accepted consumer
AOB but extracted the RIP-relative operand at consumer offset `+0x1A`. That
operand is the wrapper's keyed XeDecrypt routine slot, not the encrypted GNames
root. In the current live module both accepted consumer sites resolve it to RVA
`0x1047DE28`; initializing the three-step root recipe from that value therefore
read a copied XeDecrypt function address as though it were an encrypted root
pointer and failed on the first dereference.

Cheat Engine v12, attached read-only to PID `36544`, reproduced exactly two
consumer matches at RVAs `0x3AD995` and `0x3AE33D`. Both relative calls close to
accessor RVA `0x2AB85D0`; both keyed wrapper loads close to `0x1047DE28`.
Independent Ghidra disassembly of the hash-locked dump returned the same sites,
call target, wrapper key `0x483ECE62`, and routine-slot target.

The bounded accessor decoder already recovered one canonical root recipe from
those two aliases:

```text
storage RVA 0x12082ED0
  key 0x483ECE07; dereference
  key 0x483ECE5E; dereference
  key 0x483ECE79; final root
```

The nearby RVA `0x12082EB0` is not a competing initial global. A Cheat Engine
read of `module+0x12082EB0..+0x12082EEF` agreed with the earlier semantic trace:
the first two steps that start at `0x12082ED0` reach the encrypted cell at
`0x12082EB0`, and the third step turns that cell into the heap root. An external
constant naming `0x12082EB0` as `GNAMES` therefore describes an intermediate
chain cell for this recipe, while the reviewed accessor describes its required
starting storage.

The build-pinned route now invokes `gnames_unreal_names_accessor_v1`, requires
exactly one canonical recipe, and separately checks the reviewed key and
dereference sequence before live reads. Exact Cheat Engine byte fixtures retain
both consumers and the bounded accessor through its first `ret`. The rejected
alternative—treating consumer `+0x1A` as the root—remains covered by a regression
that previously returned `0x1047DE28` and now closes to `0x12082ED0`. The catalog
AOB and decoder version do not change; this correction removes a pinned-route
bypass of the already-reviewed decoder.

## Promotion status and open work

The unique XeDecrypt code locator is promoted into the current Pattern Catalog
without persisting its decoded RVA. GNames and the other target families retain
their own existing promotion state.

Remaining hardening work:

- retain byte fixtures for the accepted XeDecrypt consumer, both `GNames` sites,
  and differently keyed research consumers;
- add negative fixtures for malformed final `mov`, wrong argument registers,
  unbounded routines, field overlap, wrong chunk arithmetic, and incomplete root
  chains;
- preserve semantic canonicalization so storage aliases and duplicate consumer
  sites do not become multiple candidates;
- ensure runtime outcomes distinguish no match, decoder rejection, semantic
  rejection, ambiguity, and success; and
- revisit the current single-`routine_storage_rva` representation so it cannot
  force arbitrary alias selection.

The archived `GNames` static path and broad writable-pointer scans in
[`src/bootstrap_discovery.rs`](../../src/bootstrap_discovery.rs#L656-L705) remain
useful as historical comparison and diagnostics, but they should not be mixed
into the new catalog candidate's proof.

## Evidence ledger

The following read-only observations produced this note:

- Local PE parsing and `Get-FileHash -Algorithm SHA256` established the identity
  table above.
- Ghidra program `/current-6A59CC87/TslGame_dump.exe` reported PE x86-64, image
  base `0x7FF7D83A0000`, maximum address `0x7FF7F2088FFF`, 17 PE sections, and
  27,957 functions.
- Ghidra pattern search and memory reads produced the static counts, both exact
  `GNames` site byte sequences, and the seven observed routine-storage aliases.
- Ghidra string/xref, decompilation, and instruction inspection classified
  `FUN_7ff7d874d808`, `FUN_7ff7d874e060`, accessor
  `FUN_7ff7dae585d0`, constructor `FUN_7ff7dae58110`, grow helper
  `FUN_7ff7dae583e0`, increment helper `FUN_7ff7dae58270`, and entry builder
  `FUN_7ff7d874df40`.
- Cheat Engine v12, attached read-only to the current `TslGame.exe`, supplied the
  live pattern counts, routine bytes, root-chain values, decoded root fields,
  chunk-table population, and initial name samples.
- Cheat Engine and Ghidra independently confirmed the promoted XeDecrypt
  function-level locator at RVA `0x335454`, and Cheat Engine established the 59
  complete-table and 297 tail-only match counts that disqualify the supplied
  data locator.

These observations may be retained as test fixtures tied to the PE hash. They
must be re-derived for another build.
