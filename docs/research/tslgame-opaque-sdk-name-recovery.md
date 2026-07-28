# TslGame opaque SDK-name recovery

**Status:** research and acquisition design; no new name aliases are approved by
this note
**Date:** 2026-07-28
**Concrete case:** `TslGame::*fdc37f7e0a::*c39f86b6f7`

## Result

There are three different meanings of “real name,” and they must not be
collapsed:

1. **Exact name shipped in runtime reflection.** For this build, the exact
   strings are `*fdc37f7e0a` and `*c39f86b6f7`. They are not formatting invented
   by the Dumper. They are accepted string payloads in the captured GNames pool
   and are used by the captured class and property identities.
2. **Exact original source/authored spelling.** That spelling is not present in
   the currently captured FName/UObject reflection path. It can be recovered
   exactly only if another same-build artifact retains a mapping or the earlier
   spelling: source/UHT output, the obfuscator's rename map, a matching private
   PDB or object file, an explicit Core Redirect, or authored/cooked metadata
   that demonstrably binds both identities.
3. **Reviewed semantic alias.** A name such as `EquippedWeapons` can be strongly
   supported by current structure and use sites without proving that it was the
   original C++ token. It belongs in the repository's build-scoped Canonical
   Name Catalog as presentation evidence, while the raw identity remains
   unchanged.

The ten lowercase hexadecimal characters are therefore best described as an
**opaque, hash-like rename token**, not as a “hash we can decrypt.” No
first-party generating algorithm or rename map was found. The two reviewed
raw-to-canonical examples already in this repository do not match the first or
last ten hexadecimal characters of common unsalted MD5/SHA/BLAKE2 digests over
common spelling/case/package variants. That negative experiment rules out only
the simplest hypotheses; it does **not** prove whether the publisher generated
the tokens with a truncated hash, a keyed hash, a per-build salt, or random
allocation.

## Hard facts and inferences

This note uses these labels:

- **Hard fact** means directly established by current-build captured artifacts,
  repository implementation, or first-party engine/tool documentation.
- **Inference** means the evidence supports a conclusion but does not establish
  the publisher's generating implementation or the exact source spelling.

### What the current capture proves

**Hard fact — `*fdc37f7e0a` is a pool string, not the numeric FName index.** The
captured NamesDump places it at GNames index 4,103 and also contains its script
package and default-object forms
([NamesDump](../../.scratch/output-selected-20260728-054854/NamesDump.txt#L3660)).
The separate property string `*c39f86b6f7` is at index 1,080,124
([NamesDump](../../.scratch/output-selected-20260728-054854/NamesDump.txt#L1079681)).
Epic defines `FName` as a table index plus an instance number, with the table
holding unique strings; the hexadecimal-looking text is therefore the value
resolved *from* the index, not an encoded form of that index
([Epic `FName`](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/Core/FName)).

**Hard fact — the Dumper returns the bytes stored in the selected GNames
entry.** It follows the chunk and entry pointers, decodes the entry header,
reads the narrow or wide payload, parses UTF-8/UTF-16, and caches the resulting
string without a second rename/dehash stage
([`names.rs`](../../src/names.rs#L819),
[`names.rs`](../../src/names.rs#L876),
[`names.rs`](../../src/names.rs#L942)). The UObject parser decodes the FName
index/number, resolves that GNames entry, applies only Unreal's numbered-name
suffix rule, and stores the result as `ObjectInfo.name`
([`objects.rs`](../../src/objects.rs#L361),
[`objects.rs`](../../src/objects.rs#L556)). This is also why the prior decoder
research separates UObject FName decoding from GNames-entry decoding rather
than assuming one “reflection name decryption”
([decoder research](tslgame-reflection-name-decoder-research.md#L17)).

**Hard fact — reflection uses those exact strings as declaration identity.**
The SDK collector copies `ObjectInfo.name` into the aggregate identity and
copies the child property object's name into `SdkProperty.name`
([`sdk_dump.rs`](../../src/sdk_dump.rs#L617),
[`sdk_dump.rs`](../../src/sdk_dump.rs#L715),
[`sdk_dump.rs`](../../src/sdk_dump.rs#L788)). The persisted model defines an
aggregate identity by package, kind, and raw owner spelling, and property
lookup compares the raw property spelling exactly
([`sdk_snapshot.rs`](../../src/sdk_snapshot.rs#L2250),
[`sdk_snapshot.rs`](../../src/sdk_snapshot.rs#L2491),
[`sdk_snapshot.rs`](../../src/sdk_snapshot.rs#L2986)).

**Hard fact — the leading `*` is part of the reflected string; `_` is C++
sanitization.** The generated raw header records `Class
TslGame.*fdc37f7e0a`, then renders it as `U_fdc37f7e0a`; the member is rendered
as `_c39f86b6f7`
([raw header](../../.scratch/output-selected-20260728-054854/DUMP/TslGame_classes.h#L32315)).
The renderer replaces non-identifier characters with `_` and adds the `U`, `A`,
or `F` type prefix separately
([`sdk_dump.rs`](../../src/sdk_dump.rs#L1715),
[`sdk_dump.rs`](../../src/sdk_dump.rs#L1737)). Thus
`TslGame::*fdc37f7e0a::*c39f86b6f7` means:

```text
package TslGame
  -> class whose exact reflected FName is *fdc37f7e0a
     -> property whose exact reflected FName is *c39f86b6f7
```

**Hard fact — the example has a rich current structural fingerprint.** It is a
`UActorComponent` subclass of size `0x2B0`; its property at `+0x208` is a
`TArray<ATslWeapon*>`; it also contains `OnEquippedWeaponsReplicated` and an
`OnRep_EquippedWeapons(TArray<ATslWeapon*>)` function
([raw header](../../.scratch/output-selected-20260728-054854/DUMP/TslGame_classes.h#L32315),
[`sdk-index.json`](../../.scratch/output-selected-20260728-054854/sdk-index.json#L976062)).
`TslCharacterBase::WeaponProcessor` targets this class, and
`WeaponProcessorComponent` derives from it
([`sdk-index.json`](../../.scratch/output-selected-20260728-054854/sdk-index.json#L664263),
[`sdk-index.json`](../../.scratch/output-selected-20260728-054854/sdk-index.json#L855682)).

**Inference — `EquippedWeapons` is a strong semantic alias for the property,
but not yet an exact-source-name recovery.** The type, offset, replication
function, and delegate all agree with that role. The selected offset manifest
already labels the exact raw path `EQUIPPED_WEAPONS`
([`offset-selections.toml`](../../offset-selections.toml#L207)). That label is a
consumer alias; it is not proof of the source spelling. The current Canonical
Name Overlay still records raw fallback for both the class and property because
no reviewed canonical alias applies
([overlay: class](../../.scratch/output-selected-20260728-054854/canonical-name-overlay.json#L71201),
[overlay: property](../../.scratch/output-selected-20260728-054854/canonical-name-overlay.json#L548376)).

### What the token shape does not prove

A local scan of this captured NamesDump finds 24,594 distinct entries that
exactly match `\*[0-9a-f]{10}`. This supports the **inference** that TslGame uses
a systematic rename convention. It does not identify its generator. Uniqueness
inside a name pool is expected from Unreal's interned-name design and is not
evidence of cryptographic uniqueness
([Epic `FName`](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/Core/FName)).

The repository has only two reviewed raw/canonical pairs:
`*70bcf80b27` -> `ParticleModuleOrbitBase` and `*f354dd8dab` ->
`AcknowledgedPawn`, each justified by structural evidence rather than by a
decoder
([Canonical Name Catalog](../../canonical-name-catalog.toml#L13),
[Canonical Name Catalog](../../canonical-name-catalog.toml#L40)). A reproducible
negative check over those pairs used common case, C++ prefix, package-qualified,
UTF-8/UTF-16LE, and NUL-terminated variants with Python's guaranteed
MD5/SHA/BLAKE2 families and CRC32; none produced the observed token as a digest
prefix or suffix. This does not cover a custom hash, FNV/CityHash/xxHash, a
secret key, salt, or a lookup table.

Consequently, no production feature should call these values reversible hashes
or attempt brute-force “decryption.” Even discovering a matching hash function
would normally permit only candidate verification, not inversion, unless the
candidate vocabulary is already known.

## Recovery channels, in authority order

### 1. Runtime FName/UObject/FField reflection: exact shipped identity

Epic describes `UObjectBase::GetFName()` as returning the object's logical name
and exposes the separate class, internal-index, name, and outer concepts
([Epic `UObjectBase`](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/CoreUObject/UObjectBase)).
For native `FField` reflection, Epic likewise documents `NamePrivate` as the
field's `FName`
([Epic `FField`](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/CoreUObject/FField)).
Once this Dumper has correctly decoded those paths, it has the name that the
running build exposes. There is no generic second `OriginalName` member in
those documented base layouts.

This channel is authoritative for exact current SDK identity and offsets, but
it cannot recover a pre-obfuscation spelling that the producer did not ship in
that reflection string.

One same-build runtime exception is an authored-name override. Epic documents
`UField::GetAuthoredName()` as returning a human-readable authored name,
defaulting to `GetName()` but permitting an override for internal-only names and
remaining consistent across editor/cooked builds
([Epic `UField::GetAuthoredName`](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/CoreUObject/UField/GetAuthoredName)).
If TslGame's exact field type implements such an override, invoking or
reconstructing that specific first-party implementation could yield stronger
evidence. The present Dumper reads `FName`; it does not capture an authored-name
override, and this note found no evidence that this class uses one.

### 2. Same-build source, UHT products, rename maps, and PDBs: possible exact original spelling

The highest-value acquisition is a publisher-produced mapping for the exact
module identity: the obfuscator's rename manifest, original C++ headers,
UnrealHeaderTool generated output, or object/compiler artifacts. Epic states
that UHT parses Unreal-related class metadata from C++ headers and generates the
code implementing the UObject system
([Epic UHT](https://dev.epicgames.com/documentation/en-us/unreal-engine/unreal-header-tool-for-unreal-engine)).
If the rename happened after UHT or during a later protection step, pre-rename
UHT output can contain both the original declarations and the registration
context needed to bind them. If the source/UHT input was already renamed, it
will contain only the opaque names.

A matching **private** PDB is the next-best compiler artifact. Microsoft
documents that modern PDBs can provide public/global/local symbols, type data,
source files, and line numbers, while distributing a binary without its PDB
withholds that reverse-engineering information
([Microsoft Symbol Files](https://learn.microsoft.com/en-us/windows/win32/debug/symbol-files)).
Public symbols alone contain only name/address information for externally
visible items; PDB-backed global/local information is richer
([Microsoft public/global/local symbols](https://learn.microsoft.com/en-us/windows/win32/debug/public--global--and-local-symbols)).
Therefore a private PDB may recover a C++ UDT/member spelling and offset, but an
export table or public-only symbol set will not reliably recover every private
reflected property.

Accept a PDB only when its CodeView identity matches the original on-disk PE.
The PE debug directory identifies the form and location of debug data
([Microsoft PE format](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format));
PDB tooling documents that the PDB stream carries the fields used to match the
PDB to its executable
([LLVM PDB format](https://www.llvm.org/docs/PDB/index.html)). Do this check
against the original game executable, not merely a reconstructed memory image.

Even a matching PDB proves the source/compiler spelling that it records, not
automatically the runtime reflected spelling. The binding becomes exact only
when type/member offsets, owning type, and generated registration/use sites
connect that symbol to the opaque reflected declaration.

### 3. Cooked assets, packages, metadata, and redirects: sometimes an exact mapping

Unreal package files have a name map: `FPackageFileSummary` records the number
and location of names used by a package, including the count referenced by
serialized export data
([Epic `FPackageFileSummary`](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/CoreUObject/FPackageFileSummary)).
`FLinkerLoad` constructs FNames from serialized name-table entries
([Epic serialized-name constructor](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/Core/FName/__ctor)).
Therefore an authorized same-build extraction of shipped packages can reveal
additional names, object paths, property tags, Blueprint variables/functions,
and use sites that never appeared in the live object cohort.

However, a package name map is a set of strings used by that package, not an
automatic old-name/new-name table. If cooking and runtime registration already
use `*c39f86b6f7`, the package will merely corroborate the opaque spelling. If
unversioned or custom serialization omitted a property name, there may be no
member spelling to recover. Editor metadata is also not a default runtime
source: Epic explicitly says ordinary reflection metadata exists only in the
editor
([Epic Metadata Specifiers](https://dev.epicgames.com/documentation/en-us/unreal-engine/metadata-specifiers-in-unreal-engine)).

Search shipped configuration for **Core Redirects** before attempting fuzzy
correlation. Epic defines redirects as explicit old/new mappings for classes,
enums, functions, packages, properties, and structs, stored in project/plugin
INI files to preserve assets across renames
([Epic Core Redirects](https://dev.epicgames.com/documentation/en-us/unreal-engine/core-redirects-in-unreal-engine)).
An exact same-build redirect involving the opaque name is direct mapping
evidence. Also inspect cooked metadata stores or Blueprint-authored display data
when present, but bind any recovered string to the exact declaration rather
than matching text globally.

Recommended package acquisition order is:

1. original build's `.ini` and plugin configuration for Core Redirects;
2. asset registry and package/import/export/name maps;
3. Blueprint-generated classes, property tags, function graphs, and serialized
   call/reference sites;
4. cooked field/enum metadata and localization resources;
5. only then broad string correlation.

All artifacts must come from the same PE/build or carry their own exact package
version identity. A familiar string elsewhere in content is not by itself a
mapping to this native declaration.

### 4. Historical/version-correlated SDKs: candidate recovery, not automatic proof

An older SDK from before a rename can be highly useful when it includes the
same declaration graph. Match declarations by a multi-field fingerprint:

- package and declaration kind;
- metaclass and complete immediate-super/child relationships;
- size, alignment, inherited size, and ordered property span;
- property class, C++ type, offset, element size, array dimension, flags, and
  bool mask;
- function names/signatures/flags, parameters, delegates, replication
  callbacks, overrides, and referenced target types;
- neighboring declarations and external use sites.

Require a unique, coherent match across at least one adjacent build, preferably
two. Do not align by one old offset or one plausible name. This is the same
boundary the accepted architecture imposes: the raw SDK keeps exact identities,
and a canonical alias may require package, kind, owner, inheritance, layout,
type, offset, enum value, and use-site evidence
([ADR 0020](../adr/0020-require-canonical-name-overlay-companion-sdk.md#L10)).
The ADR explicitly rejects aliasing by obfuscated spelling or historical offset
alone
([ADR 0020](../adr/0020-require-canonical-name-overlay-companion-sdk.md#L87)).

A historical unique match should initially be labeled **version-correlated
candidate**. Promote it to **exact original spelling** only if a same-build
artifact, explicit rename map/redirect, or a continuous version chain proves
the identity transition. Otherwise it remains a reviewed semantic alias.

### 5. Heuristic/canonical overlays: readable SDK without corrupting identity

The repository already implements the correct publication seam. Canonical names
are build-scoped presentation aliases over a detached raw snapshot; the module
has no memory reader, decoder, or reflection-selection input
([`canonical_names.rs`](../../src/canonical_names.rs#L1)). A catalog entry has a
proposed alias, evidence, and a typed selector; only a unique, conflict-free
match enters the display table, while uncovered declarations retain a raw
fallback
([`canonical_names.rs`](../../src/canonical_names.rs#L41),
[`canonical_names.rs`](../../src/canonical_names.rs#L184),
[`canonical_names.rs`](../../src/canonical_names.rs#L205)). The renderer places
the raw reflected spelling next to an applied display alias
([`sdk_dump.rs`](../../src/sdk_dump.rs#L1443),
[`sdk_dump.rs`](../../src/sdk_dump.rs#L1516)).

For this example, a future property alias proposal should at minimum bind:

```text
owner:     TslGame class *fdc37f7e0a
property:  *c39f86b6f7
offset:    0x208
size:      0x10
array_dim: 1
class:     ArrayProperty
type:      TArray<ATslWeapon*>
flags:     4503603922346528
use sites: OnRep_EquippedWeapons + OnEquippedWeaponsReplicated
```

The aggregate alias needs its own independent fingerprint: `Class`,
`UActorComponent` immediate parent, `0x2B0` size, this exact property/delegate
shape, the `WeaponProcessor` reference, and the `WeaponProcessorComponent`
child. The property may be safely called `EquippedWeapons` for presentation
before the owner's exact original source spelling is known; evidence grades
should be recorded independently.

Canonical output must never replace the raw identifier in selectors,
provenance, or offset authority. The accepted ADR requires the raw SDK to remain
unchanged and treats the overlay as non-authoritative presentation
([ADR 0020](../adr/0020-require-canonical-name-overlay-companion-sdk.md#L35)).
The TUI likewise uses aliases for display/search while retaining raw identity
for lookup and ambiguity
([ADR 0022](../adr/0022-authority-discriminated-pinned-sdk-index.md#L45)).

## Recommended acquisition and recovery pipeline for this Dumper

### Phase A — retain the raw evidence first

For every capture, preserve as one build-bound set:

- PE timestamp, `SizeOfImage`, stable code fingerprint, game version, and
  capture ID;
- complete NamesDump and ObjectsDump;
- raw SDK index and raw C++ SDK;
- declaration relationships, normalized referenced types, flags, sizes,
  offsets, function signatures, and diagnostics;
- canonical overlay and its catalog version.

The current snapshot schema already retains raw aggregate/property/function
spellings and relationships
([`sdk_snapshot.rs`](../../src/sdk_snapshot.rs#L2491),
[`sdk_snapshot.rs`](../../src/sdk_snapshot.rs#L2741)); raw, canonical, overlay,
NamesDump, and ObjectsDump are already a managed artifact set
([ADR 0022](../adr/0022-authority-discriminated-pinned-sdk-index.md#L37)).

### Phase B — acquire exact-name sources before inferring

For the exact build, in order:

1. obtain an authorized obfuscator rename map, source snapshot, UHT generated
   output, object files, linker map, or matching private PDB;
2. inspect original on-disk PE debug records and verify any PDB identity;
3. extract shipped Core Redirects and package/asset name maps;
4. capture authored-name/display-name results only where the exact field type
   proves they survive cooking;
5. collect SDKs and package inventories from adjacent versions.

Store the source artifact's build/package identity beside every proposed
mapping. Never merge evidence from two builds only because an offset matches.

### Phase C — create a machine-comparable declaration fingerprint

Add an offline research tool that reads two `sdk-index.json` files and emits,
for every opaque declaration, candidate matches and the full comparison. It
should compare the fingerprint fields listed above, preserve insertions and
deletions, and return `unique`, `missing`, `ambiguous`, or `conflicting`. It must
not silently choose the highest score. This mirrors the canonical resolver's
existing closed outcomes
([`canonical_names.rs`](../../src/canonical_names.rs#L525),
[`canonical_names.rs`](../../src/canonical_names.rs#L1173)).

Suggested evidence grades are:

| Grade | Meaning | Allowed claim |
|---|---|---|
| `runtime_raw` | Exact current FName/reflection spelling | “shipped name is `*...`” |
| `same_build_mapping` | Source/UHT/rename map/PDB/redirect proves transition | “original/authored spelling was X” |
| `version_correlated` | Unique multi-build structural continuity | “X is the historical candidate” |
| `semantic_reviewed` | Current structure/use sites prove role | “display alias X” |
| `unresolved` | Missing, ambiguous, or conflicting | raw fallback only |

### Phase D — validate and publish only the appropriate claim

1. Require exactly one declaration to satisfy the alias fingerprint.
2. For semantic aliases used in offset selection, also require the relevant
   current-invocation invariant; the accepted authority model requires owner,
   type, size, flags, neighborhood, and runtime evidence, resolving once
   ([ADR 0009](../adr/0009-runtime-semantic-offset-authority.md#L112)).
3. Add the proposal and evidence to `canonical-name-catalog.toml`, scoped to the
   exact build.
4. Regenerate the canonical SDK and overlay from the unchanged raw snapshot.
5. Treat missing/ambiguous/conflicting matches or symbol collisions as raw
   fallback, never as permission to guess.
6. Re-run the fingerprint on every later build. A changed token may still map
   to the same semantic declaration; a stable token does not by itself prove
   that it does.

## Immediate conclusion for the concrete path

- The Dumper is already obtaining the **correct current reflection data** for
  this path: `TslGame::*fdc37f7e0a::*c39f86b6f7`.
- There is no evidence of an additional generic FName decoder that would turn
  those strings into source identifiers.
- `EquippedWeapons` is a well-supported **semantic display alias** for
  `*c39f86b6f7`, but the repository has not yet approved it in the Canonical
  Name Catalog and the current `EQUIPPED_WEAPONS` offset label is not proof of
  exact source spelling.
- The class clearly has a weapon-processor role, but the exact original class
  token remains unresolved. Do not guess between plausible names such as a base
  class/component variant.
- Exact recovery now depends on acquiring a same-build mapping artifact or on a
  uniquely validated historical continuity chain. Until then, publish raw and
  canonical names side by side and preserve raw names as identity.

## Primary-source references

- [Epic: `FName`](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/Core/FName)
- [Epic: `UObjectBase`](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/CoreUObject/UObjectBase)
- [Epic: `FField`](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/CoreUObject/FField)
- [Epic: `UField::GetAuthoredName`](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/CoreUObject/UField/GetAuthoredName)
- [Epic: Unreal Header Tool](https://dev.epicgames.com/documentation/en-us/unreal-engine/unreal-header-tool-for-unreal-engine)
- [Epic: `FPackageFileSummary`](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/CoreUObject/FPackageFileSummary)
- [Epic: Metadata Specifiers](https://dev.epicgames.com/documentation/en-us/unreal-engine/metadata-specifiers-in-unreal-engine)
- [Epic: Core Redirects](https://dev.epicgames.com/documentation/en-us/unreal-engine/core-redirects-in-unreal-engine)
- [Microsoft: Symbol Files](https://learn.microsoft.com/en-us/windows/win32/debug/symbol-files)
- [Microsoft: PE Format](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format)
- [LLVM: PDB File Format](https://www.llvm.org/docs/PDB/index.html)
