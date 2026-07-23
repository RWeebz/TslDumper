# Production bootstrap AOB research: `GWorld` / live `UWorld`

**Status:** current-build research evidence, not a production catalog entry

**Observed build:** `TslGame_dump.exe`, PE timestamp `0x6A59CC87`

**Scope:** discovery of the module-resident `GWorld` storage and validation of
the decrypted live `UWorld` object

## Result

For this build, the runtime-validated `GWorld` storage RVA is `0x11DFA228`.
The qword stored there is encrypted: the observed raw value
`0xF9F2779E3058452D` becomes the live object pointer `0x18306C430D0` only after
`XeDecrypt`.

The existing direct-store pattern is a useful candidate enumerator, but it is
not a unique locator. It produced 16 initializer matches and 16 distinct storage
targets. Fifteen targets decrypted to zero; the target at `0x11DFA228` was the
only one that produced the runtime-validated live World candidate. The
production-safe chain is therefore:

```text
AOB matches
  -> closed decode of every storage target
  -> canonicalize duplicate targets
  -> read each stored qword
  -> XeDecrypt(raw)
  -> exact retained /Script/Engine.World instance membership
  -> require exactly one surviving storage
```

All RVAs, virtual addresses, keys, raw values, counts, and bytes in this note are
observations for PE timestamp `0x6A59CC87`. They are decoder/validator fixtures,
not values to persist in the runtime Pattern Catalog. The catalog boundary is
defined by [ADR 0010](../adr/0010-pattern-assisted-bootstrap-discovery.md): a
stable ID, target kind, AOB, and closed typed decoder may be persisted; accepted
addresses, keys, offsets, match indices, and semantic tie-breakers may not.

## Terminology and authority boundary

This repository calls the module-relative storage result **`GWorld`**. Reading
that storage does not directly yield a usable `UWorld *` in this build. Its
qword must be transformed with the already-discovered `XeDecrypt` routine. The
decrypted value is the ephemeral live **`UWorld` object**.

Only the storage RVA is a durable artifact candidate, and only after current-
invocation semantic validation. The live object address is process-specific and
must never be serialized as the result. This agrees with the normative
definition in [`docs/CONTEXT.md`](../CONTEXT.md) and the implementation in
[`src/gworld.rs`](../../src/gworld.rs), which tests decrypted candidates against
the retained Object Snapshot rather than trusting an AOB match.

Ghidra and Cheat Engine were research adapters for the authorized executable and
attached process. They supplied primary observations, but neither tool is a
runtime authority and neither may be required in production.

## Build identity

The local executable and attached module agreed during this session:

| Property | Observed value |
| --- | --- |
| SHA-256 | `17F13F0B9E100CEC5A02150604FFCC97477C7CBFCDCE606F62BCBD86045D9F20` |
| File size | 432,967,680 bytes |
| PE timestamp | `0x6A59CC87` |
| `SizeOfImage` | `0x19CE9000` |
| Live image base | `0x7FF7D83A0000` |
| Live process | `TslGame.exe`, PID 36544 at observation time |

The PID, image base, raw encrypted qword, and decrypted object pointer are
ephemeral. The build identity is consistent with the independent record in
[`tslgame-unreal-engine-version.md`](tslgame-unreal-engine-version.md).

## Existing direct-store pattern

The current implementation identifies the pattern as
`tsl-gworld-direct-store-v1` in [`src/bootstrap.rs`](../../src/bootstrap.rs):

```text
48 89 05 ?? ?? ?? ?? 48 83 C4 28 C3
C7 44 24 ?? ?? ?? ?? ?? C7 44 24 ?? ?? ?? ?? ??
48 8B 44 24 ?? 48 89 05 ?? ?? ?? ?? 48 83 C4 28 C3
```

It recognizes two paths that write the same RIP-relative global:

1. a successful initializer path stores the return value in the global; and
2. a fallback path materializes an encrypted-zero qword on the stack and stores
   it in that same global.

The closed decoder in [`src/gworld.rs`](../../src/gworld.rs) decodes both store
instructions, at pattern offsets `0x0` and `0x21`, and canonicalizes their
module-relative targets. This is stronger than selecting one match, but the byte
shape remains shared by multiple protected globals.

### Current-build accounting

The live module scan returned 16 raw matches. Each match's two stores decoded to
the same target, leaving these 16 distinct storage RVAs:

```text
0x1203C3E8  0x1203C3D8  0x1203C3E0  0x1203FBE0
0x1203FBE8  0x120533F8  0x12053400  0x12053408
0x12053410  0x12053418  0x12053420  0x12053428
0x12053430  0x12053438  0x12053440  0x11DFA228
```

The first 15 stored `0xFFFFFFFF90584521`, which `XeDecrypt` mapped to zero.
The last stored `0xF9F2779E3058452D`, which mapped to `0x18306C430D0`.
Consequently the counts were:

| Stage | Count |
| --- | ---: |
| Raw AOB matches | 16 |
| Canonical decoded storage targets | 16 |
| Targets producing the runtime-validated live World candidate | 1 |

The match count is evidence about this build, not an expected constant. A future
build remains valid only if the decoder can account for every match and the live
validator still leaves exactly one storage.

## Richer guarded-initializer candidate

The common prefix immediately before the existing pattern exposes more structure
that a closed decoder can verify:

```text
48 83 3D ?? ?? ?? ?? 00 75 ??
48 8B 05 ?? ?? ?? ?? 33 D2 B9 ?? ?? ?? ?? FF D0
48 89 05 ?? ?? ?? ?? 48 83 C4 28 C3
C7 44 24 ?? ?? ?? ?? ?? C7 44 24 ?? ?? ?? ?? ??
48 8B 44 24 ?? 48 89 05 ?? ?? ?? ?? 48 83 C4 28 C3
```

This richer shape also returned 16 matches in the current live module. It is not
unique by bytes, but it lets a decoder require all of the following before
emitting a candidate:

- a RIP-relative initialization guard compared with zero;
- a conditional branch to the fallback path;
- a RIP-relative indirect routine slot;
- `edx = 0`, an immediate invocation key in `ecx`, and an indirect call;
- a successful-path RIP-relative store;
- a fallback encrypted-zero materialization and store; and
- equality of the successful-path and fallback storage targets.

The current-build decoded tuples were:

| Site RVA | Guard RVA | Routine-slot RVA | Key | Storage RVA |
| ---: | ---: | ---: | ---: | ---: |
| `0x1B1A44` | `0x10481700` | `0x10481720` | `0x483ECE90` | `0x1203C3E8` |
| `0x1B1A94` | `0x10481700` | `0x10481720` | `0x483ECEC2` | `0x1203C3D8` |
| `0x1B1AE4` | `0x10481700` | `0x10481720` | `0x483ECEAB` | `0x1203C3E0` |
| `0x1B7AF4` | `0x10489100` | `0x10489120` | `0x483ECE34` | `0x1203FBE0` |
| `0x1B7B44` | `0x10489100` | `0x10489120` | `0x483ECE1D` | `0x1203FBE8` |
| `0x265F44` | `0x1048B200` | `0x1048B220` | `0x483ECE92` | `0x120533F8` |
| `0x265F94` | `0x1048B200` | `0x1048B220` | `0x483ECE7B` | `0x12053400` |
| `0x265FE4` | `0x1048B200` | `0x1048B220` | `0x483ECE20` | `0x12053408` |
| `0x266034` | `0x1048B200` | `0x1048B220` | `0x483ECE09` | `0x12053410` |
| `0x266084` | `0x1048B200` | `0x1048B220` | `0x483ECEEE` | `0x12053418` |
| `0x2660D4` | `0x1048B200` | `0x1048B220` | `0x483ECED7` | `0x12053420` |
| `0x266124` | `0x1048B200` | `0x1048B220` | `0x483ECEBC` | `0x12053428` |
| `0x266174` | `0x1048B200` | `0x1048B220` | `0x483ECE65` | `0x12053430` |
| `0x2661C4` | `0x1048B200` | `0x1048B220` | `0x483ECE4A` | `0x12053438` |
| `0x266214` | `0x1048B200` | `0x1048B220` | `0x483ECE33` | `0x12053440` |
| `0x26CC34` | `0x1048A900` | `0x1048A920` | `0x483ECE55` | `0x11DFA228` |

These keys and tuple fields are deliberately recorded only as fixture evidence.
The key must be decoded from each match; `0x483ECE55` must not become a catalog
constant or a selector.

## `UWorld` initializer and `XeDecrypt`

At initializer site RVA `0x26CC34`, the successful path performed this logical
sequence:

```text
if guard == 0:
    encrypted = routine_slot(key = 0x483ECE55, value = 0)
    [module + 0x11DFA228] = encrypted
else:
    [module + 0x11DFA228] = encrypted_zero_constant
```

The slot group at current RVA `0x1048A900` contained a forward routine pointer at
`+0x20` and its inverse at `+0x28`. The inverse was the same verified 35-byte
routine family used by the `XeDecrypt` research. Ghidra's writer function
`FUN_7ff7e48b1440` used the forward routine to initialize the global and the
inverse routine to read it back.

This gives a direct reason for the runtime rule: the stored qword is encrypted
state. Comparing it to an object address before `XeDecrypt` is invalid. The
production helper [`decoded_world`](../../src/gworld.rs) currently considers raw
and decrypted forms for compatibility, but the observed `UWorld` candidate in
this build succeeds through the decrypted form.

## Live semantic evidence

### GObjects membership and internal index

The accepted live GObjects storage at RVA `0x11DBACE0` decrypted from
`0xFCCA93FF9058452D` to array base `0x1819AB60000`; its observed count was
`0x37660`. With the current `FUObjectItem` stride of `0x18`, the decrypted World
pointer appeared at item address `0x1819AF8B550`:

```text
(0x1819AF8B550 - 0x1819AB60000) / 0x18 = 182158, remainder 0
```

The World object's encrypted internal-index field independently decoded to
`182158`. Thus the array slot and the object's self-reported index agree.

### Class closure

The object's encrypted class field decoded to `0x18190A69A40`. That class object
was itself present at GObjects slot 4688, and its class/metaclass field decoded to
`0x181909B4240`. This supplies coherent object-array and class-closure evidence,
not merely a canonical non-null pointer.

During this research pass, the full plaintext `/Script/Engine.World` name was
not independently re-resolved through live GNames. The exact name remains the
production validator contract: [`world_objects`](../../src/gworld.rs) finds the
class whose retained full name equals `/Script/Engine.World`, collects its live
instances, and accepts a storage only when its raw or decrypted qword equals one
of those exact retained object addresses.

### Ghidra readers

Ghidra reported 19 references to the storage address in the current dump. In
addition to the initializer/writer, several readers used the same inverse routine
and key before accessing a coherent shared root:

- `FUN_7ff7d8818e2c` decrypted the global and then a member at `UWorld + 0x3E0`;
- `FUN_7ff7d8a8feb0` decrypted it, passed it to a helper, and used a member at
  `+0x428` in a path that also participates in GObjects semantics; and
- `FUN_7ff7e730b1a0` decrypted it, tested a member at `+0x890`, and followed a
  nested member at `+0x4D8`.

These disassembly observations support a shared World-like root. They are
corroboration, not substitutes for the exact retained Object Snapshot test.

## Cross-check against supplied working constants

The independently supplied runtime constants agree with this session:

| Constant | Supplied value | Research result |
| --- | ---: | --- |
| `XENUINE_DECRYPT` | `0x1047DA28` | Exact current-build match |
| `UWORLD` | `0x11DFA228` | Exact `GWorld` storage-RVA match |
| `GNAMES` | `0x12082EB0` | Compatible final module-resident link; see the separate GNames note |
| `GNAMES_PTR_READ` | `0x0` | Current supplied geometry |
| `CHUNK_SIZE` | `0x41C8` | Exact current-build match |

The naming difference is intentional: the supplied `UWORLD` value is the RVA of
the encrypted global storage. The live `UWorld *` is the result of reading that
storage and applying `XeDecrypt`.

## Production recommendation

The richer guarded-initializer pattern is suitable for a catalog candidate only
with a closed decoder that validates every opcode and relation listed above. It
must emit typed storage candidates and decoded evidence, not choose a winner.

The final validator should retain the current implementation's stronger
properties:

1. enumerate every pattern match and both paths' storage targets;
2. reject malformed instructions and out-of-image targets;
3. canonicalize storage RVAs before live reads;
4. apply the current-invocation `XeDecrypt` result to each stored qword;
5. compare only with exact `/Script/Engine.World` instances from the retained
   Object Snapshot;
6. union pattern-derived candidates with the bounded writable-image scan; and
7. require exactly one viable storage, failing closed on zero or ambiguity.

No current RVA, key, raw value, live address, match count, or match ordering is
needed in the production catalog. The runtime result should continue to report
typed evidence such as raw match count, decoded target count, candidate count,
World-object count, selected storage RVA, and the ephemeral resolved object only
for the current invocation. The orchestration and evidence emission are visible
in [`src/sdk_runtime.rs`](../../src/sdk_runtime.rs).

## Evidence ledger

| Claim | Primary evidence | Confidence |
| --- | --- | --- |
| `GWorld` is storage, while the resolved value is a live World object | [`docs/CONTEXT.md`](../CONTEXT.md), [`src/gworld.rs`](../../src/gworld.rs) | High |
| Stored current-build value requires `XeDecrypt` | Direct live read/decrypt and Ghidra writer/readers | High |
| Direct-store pattern has 16 matches and 16 targets in this build | Cheat Engine module scan plus RIP-relative decoding | High, build-specific |
| Only storage RVA `0x11DFA228` resolves to the runtime-validated live candidate | Direct live read/decrypt, GObjects membership, and index agreement | High, build-specific |
| The exact production identity check is `/Script/Engine.World` | [`src/gworld.rs`](../../src/gworld.rs) | High |
| GWorld discovery must fail closed unless one semantic survivor remains | [ADR 0010](../adr/0010-pattern-assisted-bootstrap-discovery.md), [`src/gworld.rs`](../../src/gworld.rs) | High |
| Current RVAs and keys must not enter catalog YAML | [ADR 0010](../adr/0010-pattern-assisted-bootstrap-discovery.md) | High |

## Related research

- [`tslgame-production-aob-research.md`](tslgame-production-aob-research.md) —
  `XeDecrypt` and GNames bootstrap research.
- [`tslgame-unreal-engine-version.md`](tslgame-unreal-engine-version.md) — build
  identity and Unreal Engine version evidence.
