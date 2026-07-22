# SDK dump via `sdk-dump` subcommand ported from TslDumper

**Status:** Superseded in part by ADR 0008. The Rust-native GObjects Walk and
TslDumper-compatible C++ package rendering remain accepted; later shared
catalog/profile behavior is retired.

The Dumper gains a `sdk-dump` subcommand that generates complete C++ SDK headers (class/struct/enum definitions, function signatures, property types, padding, names/objects text dumps) from a live game connection. Ports the reference TslDumper's GObjects-based reflection walking logic to Rust, organized by UE4 package. ADR 0003 later made the resulting SDK Snapshot canonical for normal Offset Manifest generation as well as C++ rendering.

## Considered Options

- **Extend `run` to also generate SDK** -- superseded by ADR 0003 for capture: `run` and `sdk-dump` now share one GObjects-derived SDK Snapshot pipeline, while their user-facing output profiles remain separate.
- **C++ FFI to reference TslDumper** -- rejected because maintaining a C++ binary callout adds a build dependency and IPC complexity for what is ~400 lines of core logic.
- **Rust-native through GWorld reflection** -- rejected because `reflection.rs` walks only loaded classes from GWorld (incomplete SDK), does not resolve property types, and does not generate C++.

## Consequences

- The old GWorld-based reflection merge path was retired after all authoritative callers moved to exact SDK Snapshot resolution. The deprecated `reflection-walk` command name remains only as a compatibility profile.
- UE4 internal struct offsets (UObject.Class, UStruct.Children, UProperty.Offset, etc.) extracted from hardcoded constants into a shared `pipeline.toml` section for both `run` and `sdk-dump`.
- Performance: batched driver reads per class, parallel class processing via rayon, pre-cached GNames HashMap -- targeting 5-10s full SDK dump vs. 30-60s for the reference.
- Output mirrors the reference format: `{Package}_classes.h`, `{Package}_struct.h`, `NamesDump.txt`, `ObjectsDump.txt`.
