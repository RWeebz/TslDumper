# TslGame Unreal Engine version evidence

**Researched:** 2026-07-23
**Question:** Does the current `Tsl` / `TslGame` target use Unreal Engine 4.23?
**Scope:** The archived `v2607.1.1.101` capture, the refreshed live capture with
PE timestamp `0x6A59CC87`, the historical `../reference/TslDumper` checkout, and
public primary documentation from Epic and Microsoft.

## Conclusion

No: this repository does not support confirming either inspected target as
Unreal Engine 4.23. The strongest evidence points instead to a heavily
customized PUBG fork whose compiled engine metadata is based on the UE4 4.16
release line. The archived v2607 image has a 4.16.3-shaped version record, and
both the archived and refreshed live images contain the branch descriptor
`++UE4+Release-4.16`.

Confidence is **high** that the captured image identifies its compiled engine
metadata as 4.16, and **medium** that "UE 4.16.3-based" is the best shorthand
for the whole fork. A long-lived licensed fork can backport later features
without changing every version constant, so this evidence does not mean the
target is byte-for-byte stock Epic UE 4.16.3. It does, however, directly
contradict treating stock UE 4.23 layouts as the default authority.

## Refreshed live capture

On 2026-07-23, the independent `dumper pe-dump` path reconstructed the attached
TslGame process into `output/TslGame_dump.exe` with:

| Field | Value |
| --- | --- |
| PE timestamp | `0x6A59CC87` |
| Image size / reconstructed file length | `0x19CE9000` (`432967680`) |
| Section count | `17` |
| SHA-256 | `17F13F0B9E100CEC5A02150604FFCC97477C7CBFCDCE606F62BCBD86045D9F20` |

A Cheat Engine module-bounded live scan found ASCII
`++UE4+Release-4.16` at runtime addresses `0x7FF7E83A8AE0` and
`0x7FF7E83A8AF8`, which are RVAs `0x10008AE0` and `0x10008AF8` from the live
module base `0x7FF7D83A0000`. The same scan found zero
`++UE4+Release-4.23` matches. This independently confirms the 4.16 release-line
descriptor for the refreshed build; its exact game marker and complete
`FEngineVersion` records have not yet been classified.

The prior v2607 image is preserved as
`output/TslGame_dump.6A57791B.E3D28B90.previous.exe`. Detailed offsets in the
remaining sections refer to that hash-bound archived image unless explicitly
identified as refreshed-live evidence.

## Archived v2607 target identity is not an engine version

The archived SDK artifact records game version `v2607.1.1.101`, PE timestamp
`1784117531` (`0x6A57791B`), and image size `442621952` (`0x1A61E000`) in its
provenance. The same timestamp and image size gate the current target-specific
bootstrap code. See [`output/sdk-index.json`, lines 2-22](../../output/sdk-index.json#L2-L22),
[`src/engine.rs`, lines 291-297](../../src/engine.rs#L291-L297), and
[`src/bootstrap_discovery.rs`, lines 25-36](../../src/bootstrap_discovery.rs#L25-L36).

`v2607.1.1.101` is a **game/application marker**, not a UE version. Dumper's
parser deliberately recognizes a four-digit year/month-like first segment and
then three numeric segments, prefixes the result with `v`, and returns it as
the detected TslGame version. See
[`src/game_version.rs`, lines 130-177](../../src/game_version.rs#L130-L177).

Microsoft defines the PE/COFF `TimeDateStamp`, `SizeOfImage`, and RVA concepts
used for this build identity. It also warns that deterministic images can put a
content-derived value rather than wall-clock time in timestamp fields. The
timestamp is therefore an identity component here, not by itself proof of a
build date. See the official [Microsoft PE format specification](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format).

## Direct engine-version evidence in the archived v2607 image

The inspected artifact is
`output/TslGame_dump.6A57791B.E3D28B90.previous.exe` with SHA-256:

```text
E3D28B906CB5854D701422E272F5B2F3C082D8CB4F7542F81BCF84EBA9D7DF96
```

This is a Dumper-reconstructed image, not an authenticated original
distribution file. Its captured `.rdata` and the code that references it are
nevertheless the closest current-build evidence available in this workspace.
The findings below are tied to the hash so they are reproducible against the
same bytes.

### Embedded metadata strings

The image contains this contiguous UTF-16LE metadata sequence in `.rdata`:

| RVA / file offset | Value |
| --- | --- |
| `0x1085DEC8` | `UnrealEngine` |
| `0x1085DEE8` | `2607.1.1.101` |
| `0x1085DF08` | `++UE4+Release-4.16` |
| `0x1085DF30` | `LowLevelFatalError` |

It also contains ASCII `++UE4+Release-4.16` at `0x108607A0` and
`0x108607B8`. Because this reconstructed image stores captured sections at
their RVAs, these locations are both file offsets and RVAs. A complete
ASCII-and-UTF-16LE search found no `4.23` or `++UE4+Release-4.23` occurrence.
That absence is corroboration only; the positive 4.16 records below carry more
weight.

The same captured `.rdata` includes compiled Epic Core source paths, including
`D:\wk\cwd1b\build\UnrealEngine\Engine\Source\Runtime\Core\Private\Misc\CoreMisc.cpp`
at `0x1085F220` and
`D:\wk\cwd1b\build\UnrealEngine\Engine\Source\Runtime\Core\Private\Modules\ModuleManager.cpp`
at `0x10862B90`. These paths tie the neighboring metadata to the compiled
Unreal Core rather than a Dumper label, although the paths themselves do not
identify a minor version.

Epic documents `FEngineVersion` as holding major, minor, patch, changelist, and
branch components; `GetBranch()` returns its branch name, while `Current()` and
`CompatibleWith()` expose current and compatibility records. See Epic's
official [`FEngineVersion` API](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/Core/FEngineVersion).

### Compiled version records

The x64 code references the two ASCII branch strings and initializes two
adjacent `FEngineVersion`-shaped static records. The relevant disassembly from
the hashed image is:

```text
001B5A36  lea r8,[rel 0x108607A0]             ; branch text
001B5A59  mov dword [rel 0x12669030],0x100004 ; u16 major=4, u16 minor=16
001B5A63  mov word  [rel 0x12669034],bx        ; patch=0 (ebx was zeroed)
001B5A6A  mov dword [rel 0x12669038],ebx       ; changelist=0

001B5B16  lea r8,[rel 0x108607B8]             ; branch text
001B5B39  mov dword [rel 0x12669010],0x100004 ; u16 major=4, u16 minor=16
001B5B43  mov eax,0x3
001B5B48  mov word  [rel 0x12669014],ax        ; patch=3
001B5B4F  mov dword [rel 0x12669018],ebx       ; changelist=0
```

Interpreting the field widths and constructor components documented by Epic,
these are 4.16.0- and 4.16.3-shaped records, both carrying the branch
`++UE4+Release-4.16`. Epic's first-party announcement confirms that 4.16.3 was
an actual hotfix in the 4.16 release line: [4.16.3 Hotfix Released](https://forums.unrealengine.com/t/4-16-3-hotfix-released/97239).

The evidence supports saying **"a customized UE 4.16.3-based PUBG fork"**. It
does not establish which later Epic changes PUBG may have merged into that
fork, and a branch descriptor alone cannot prove source-tree purity.

## Historical TslDumper evidence

The read-only `../reference/TslDumper` checkout is useful behavioral history,
but it does not state an Unreal minor version. A textual search of its source
for `4.23` and `4.16` returns no matches. Its only explicit version-family claim
is the `"Can't find UE4 window"` error in
[`main.cpp`, lines 4-18](../../../reference/TslDumper/Dumper/main.cpp#L4-L18).

The reference does hardcode an older Tsl reflection shape: it defines UObject,
UField, UStruct, UEnum, UFunction, and UProperty offsets in
[`engine.h`, lines 5-36](../../../reference/TslDumper/Dumper/engine.h#L5-L36),
and walks a chunked `TNameEntryArray` in
[`generic.h`, lines 12-20](../../../reference/TslDumper/Dumper/generic.h#L12-L20).
Those shapes prove what that dumper expected, not which Epic release created
them.

ADR 0007 already makes the correct evidentiary distinction: TslDumper is a
behavioral reference, its constants are not current-build evidence, unknown
current layouts must stay incomplete, and copying old hardcoded layouts is
rejected. See
[`docs/adr/0007-single-pass-profile-driven-sdk-dump.md`, lines 28-32](../adr/0007-single-pass-profile-driven-sdk-dump.md#L28-L32),
[lines 95-99](../adr/0007-single-pass-profile-driven-sdk-dump.md#L95-L99), and
[lines 157-167](../adr/0007-single-pass-profile-driven-sdk-dump.md#L157-L167).

No first-party historical PUBG document found in this research establishes a
specific UE 4.23 migration for this PC `TslGame` lineage. Community forum posts
and third-party version lists were intentionally excluded as authority.

## What UE 4.23 does and does not establish

Epic's first-party release announcement establishes that UE 4.23 was released
on 2019-09-04. It does not identify PUBG's branch or publish a numeric runtime
reflection ABI for this target. See
[Unreal Engine 4.23 released](https://www.unrealengine.com/blog/unreal-engine-4-23-released?lang=en-US).

Epic's current public API documentation confirms the semantic concepts the
Dumper must recover:

- `UObjectBase` owns class, internal-index, name, and outer concepts:
  [`UObjectBase`](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/CoreUObject/UObjectBase?lang=en-US).
- `UField::Next` is a linked-list connection:
  [`UField`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/CoreUObject/UField?lang=en-US).
- `UStruct` has `Children`, `ChildProperties`, `PropertiesSize`, alignment, and
  superclass concepts:
  [`UStruct`](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/CoreUObject/UStruct?lang=en-US).
- Property metadata includes array dimension, element size, flags, and internal
  member offset in both the legacy `UProperty` model and the newer `FProperty`
  model: [`UProperty`](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/CoreUObject/UProperty?lang=en-US) and
  [`FProperty`](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/CoreUObject/FProperty).

Those pages are current API documentation, not a version-pinned UE 4.23 ABI,
and none of them assigns stable numeric memory offsets. They support Dumper's
vocabulary, not copying a stock layout table.

This target's own reflected SDK still exposes the legacy `UProperty : UField`
taxonomy, with reflected `UProperty` size `0x88` and `UStruct` size `0xE8` in
[`output/DUMP/CoreUObject_classes.h`, lines 201-204](../../output/DUMP/CoreUObject_classes.h#L201-L204)
and [lines 236-268](../../output/DUMP/CoreUObject_classes.h#L236-L268). That is
current-target evidence only; it is not proof of an Epic UE 4.23 stock ABI.

## Consequences for Dumper

1. Do not label the current TslGame profile "UE 4.23" or import stock 4.23
   offsets. The direct artifact says 4.16, while the fork is demonstrably
   customized.
2. Keep engine-family metadata separate from game-build identity:
   `v2607.1.1.101` identifies the game build; the embedded engine records
   identify the UE base line.
3. Continue treating every numeric layout as build-specific evidence. Dumper's
   `Ue4Layout` explicitly enumerates the required numeric facts in
   [`src/engine.rs`, lines 210-242](../../src/engine.rs#L210-L242), and the
   current verified tuple is recorded at
   [`src/engine.rs`, lines 370-408](../../src/engine.rs#L370-L408).
4. The test name `current_reflection_layout_matches_live_ue427_records` is not
   provenance for UE 4.27, much less UE 4.23. It only asserts the current
   hardcoded tuple; the test body cites no engine-version evidence. See
   [`src/engine.rs`, lines 506-525](../../src/engine.rs#L506-L525).
5. Preserve the normative rule that reflection layout must be independently
   proved as a bootstrap fact before walking the live graph. See
   [`docs/CONTEXT.md`, lines 106-111](../CONTEXT.md#L106-L111).

## Limitations and next proof step

Epic's UE 4.23 source repository is entitlement-gated and was not available as
an authenticated source in this environment. Therefore this note deliberately
does not claim exact stock 4.23 offsets or a line-by-line 4.16-to-4.23 ABI diff.

If such a comparison is still useful, the defensible next step is to use an
authorized Epic UE 4.23 checkout and compare `FEngineVersion`, `UObjectBase`,
the name registry, `UField`/`UStruct`, and `UProperty`/`FProperty` against the
hashed current image. That comparison would characterize backports in PUBG's
fork; it would not replace live, build-specific validation as Dumper authority.
