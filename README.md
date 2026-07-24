# Dumper

Dumper captures the current TslGame process, walks the Unreal name and object
registries, and renders a package-organized C++ SDK. The default route is pinned
to one exactly verified build; the explicit semantic-discovery route also
derives selected consumer offsets from retained capture evidence.
`docs/CONTEXT.md` is the normative authority and glossary; the ADRs under
`docs/adr/` record how the architecture evolved.

## Current target and Unreal Engine lineage

The current live research dump has PE timestamp `0x6A59CC87`, image size
`0x19CE9000`, and SHA-256
`17F13F0B9E100CEC5A02150604FFCC97477C7CBFCDCE606F62BCBD86045D9F20`.
A module-bounded live scan found two `++UE4+Release-4.16` descriptors and no
`++UE4+Release-4.23` descriptor.

The archived `v2607.1.1.101` dump (timestamp `0x6A57791B`, image size
`0x1A61E000`) additionally contains compiled 4.16.0- and 4.16.3-shaped
engine-version records. Its hash-labeled file is preserved beside the current
dump for reproducible comparison.

The defensible description is:

> A customized PUBG Unreal Engine 4.16.3-based fork that may contain later
> backports.

Do not label this target UE 4.23 or UE 4.27, and do not import stock-engine
numeric layouts as production authority. The complete evidence, hash,
disassembly, primary-source citations, and limitations are recorded in
[`docs/research/tslgame-unreal-engine-version.md`](docs/research/tslgame-unreal-engine-version.md).

For this lineage, `GNames` means the observed chunked `TNameEntryArray` of
`FNameEntry` pointers used by the TslDumper reference. Do not assume the later
`FNamePool` representation. `GNames` remains the architecture-level registry
concept so another engine lineage can supply a different validated layout
adapter.

## Operational SDK Baseline

ADR 0007 defines the surviving operational contract:

1. attach through one explicitly selected Memory Transport;
2. verify and bind the bootstrap facts required by the selected authority model;
3. complete one GNames Walk and retain its Name Snapshot;
4. complete one GObjects Walk and retain its Object Snapshot;
5. capture reflection declarations from those retained snapshots;
6. render deterministic TslDumper-compatible SDK artifacts; and
7. derive selected Property Offsets and Runtime Semantic Discovery results
   without rescanning either registry.

Default `dumper run` uses the exact-identity Build-Pinned SDK Capture from ADR
0014. It verifies timestamp, image size, and SHA-256 before applying the one
reviewed definition, performs fixed live sanity checks and one complete walk of
each registry, transactionally publishes `DUMP/`, `NamesDump.txt`, and
`ObjectsDump.txt`, then stops. It needs no Pattern Catalog and emits no semantic
SDK index.

The explicit `dumper run --semantic-discovery` boundary has two deep operations.
`LiveCapture` owns bootstrap,
the one complete walk of each registry, and reflection declarations. The CLI
then writes the SDK and `sdk-index.json`, closes the first attachment, reloads
and verifies the JSON, and reattaches to the same PID. `LiveRuntimeCapture` owns
GWorld and the requested World, Level, Actor, and component Runtime Semantic
Discovery without rescanning either registry.

The detached Offset Generator never needs the ephemeral UWorld address: it
consumes the resulting typed runtime records and derives reflected Property
Offsets from the SDK. A missing runtime record requires a new capture, not an
offline guess. See ADR 0013 for the SDK-first failure and provenance contract.

Every supported runtime detector is attempted once. Optional failures are
recorded as typed omissions so `sdk-dump` can preserve a valid SDK; full offset
generation fails when its selection manifest requires an omitted result.

The read-only `../reference/TslDumper` is a behavioral and output-format oracle.
Its patterns can inform narrowly authorized current-invocation candidate
enumeration, but its matches, addresses, keys, layouts, and offsets are not
accepted evidence by themselves.

See
[`docs/adr/0007-single-pass-profile-driven-sdk-dump.md`](docs/adr/0007-single-pass-profile-driven-sdk-dump.md)
and [`docs/CONTEXT.md`](docs/CONTEXT.md).

## Discovery authority

Semantic-discovery values must come from exactly one of the closed authority
classes defined by ADR 0009:

- Bootstrap Semantic Discovery;
- GObjects Reflection; or
- Runtime Semantic Discovery.

ADR 0014 separately permits one reviewed current-build definition only for the
default SDK/dump outputs, behind a complete timestamp/image-size/SHA-256 gate.
That route never emits semantic provenance or runtime offsets and never falls
back to semantic discovery.

ADR 0010 permits the semantic route's pattern families to enumerate candidates
for XeDecrypt, GNames, GObjects, UObject decoder/layout code sites,
reflection-layout access sites, and GWorld. The implementation must decode each
candidate from current instructions and require exactly one live semantic
survivor. Layout offsets, transforms, and keys cannot be supplied by the YAML.

The semantic route's source for those families is a schema-versioned YAML
Pattern Catalog loaded and validated by the CLI before process attachment. It
contains patterns and bounded decoding grammars, never resolved addresses,
keys, layouts, offsets, or fallback values. An invalid or incomplete catalog
stops the dump before artifacts are generated. All applicable alternatives are
evaluated and equivalent decoded candidates are deduplicated; YAML order never
selects the winner.

Each entry supplies a stable ID, authorized target kind, AOB, and a closed typed
decoder name. Instruction-aware decoding is implemented in Rust; the YAML does
not carry scripts or raw displacement-offset recipes.

Decoders return typed XeDecrypt, GNames, GObjects, UObjectLayout,
ReflectionLayout, or GWorld candidates. Each is accepted only by its
target-specific live semantic validator, never by generic pointer plausibility
or reinterpretation as another target kind.

Ghidra and Cheat Engine are research/test adapters. Their decoded observations
may be turned into reviewed, version-controlled pattern families, decoder
fixtures, and post-selection assertions. Production does not invoke either tool
and never accepts a tool-observed address or value as authority.

## Current implementation status

The self-contained current-schema replay crosses `LiveCapture`, real SDK JSON
serialization/deserialization, `LiveRuntimeCapture`, and detached generation.
A fresh semantic-discovery run still requires a reviewed, fully covered
current-invocation Pattern Catalog and live acceptance evidence. The default
run instead fails closed unless the attached reconstructed image exactly matches
the single reviewed build-pinned definition.

## Commands

```text
dumper run
dumper run --semantic-discovery --pattern-catalog pattern-catalog.yaml
dumper sdk-dump
dumper pe-dump
dumper pattern-catalog init
dumper offset-generator
```

`dumper pe-dump` is the independent research path for reconstructing the current
live module as `output/TslGame_dump.exe`; it does not enter SDK discovery.

`dumper run` (or invoking the binary with no subcommand) produces the pinned C++
SDK and text dumps. Add `--dump-pe` to publish the already identity-checked
reconstructed image with them. Semantic-only options such as
`--pattern-catalog`, runtime sampling, `--selections`, and `--generate` require
the explicit `--semantic-discovery` route.

Initialize a no-overwrite review draft from the repository research with:

```powershell
cargo run --offline -- pattern-catalog init --output pattern-catalog.yaml
```

Add `--probe` to attach read-only and report the current module's raw and decoded
match accounting before the draft is written. A seed with no decodable match
aborts probed initialization. The repository research currently seeds
XeDecrypt, GNames, and GWorld only. The generated file intentionally omits
`g_objects`, `u_object_layout`, and `reflection_layout`; semantic capture remains
fail-closed until reviewed entries for all three are added. The probe does not
turn a pattern match into semantic authority and never writes live addresses
into the catalog.

Use `cargo test --all-targets` for the self-contained suite. Live validation
requires an explicitly available TslGame process and the selected Memory
Transport.
