# ADR 0016: Layer core offsets and runtime enrichment

## Status

Accepted

## Context

The smallest useful generated artifact needs XeDecrypt, GNames, ChunkSize,
GObjects, and GWorld storage. Actor ownership paths require additional live
gameplay state and should not prevent those core results from becoming usable.

## Decision

Generation has two authoritative completeness boundaries. The **Core Offset
Catalog** contains exactly five top-level outputs: `XENUINE_DECRYPT`, `UWORLD`,
`GNAMES`, `CHUNK_SIZE`, and `GOBJECTS`. Supporting UObject/FName layout facts,
decoder details, pointer-read geometry, and traversal steps remain nested recipe
or provenance evidence and do not expand that top-level set. The catalog is
published transactionally once those five domain outputs and their required
recipes and evidence are complete. Core live readiness requires a uniquely
validated World but does not require an actor population, LocalPlayers,
PlayerController, or observable movement.

`GNAMES` is the ordered typed GNames Root Recipe. It is not a scalar RVA and
does not create additional top-level compatibility constants for its inner
storage or pointer-read geometry.

`GOBJECTS` is the typed GObjects Registry Recipe. The other three core outputs,
`XENUINE_DECRYPT`, `UWORLD`, and `CHUNK_SIZE`, are scalars. This preserves five
top-level outputs while retaining the geometry required to consume both live
registries.

`CHUNK_SIZE` counts `FNameEntry` pointer slots per GNames chunk. It is not a
byte size or GObjects property, and core acceptance requires the live GNames
walk to validate that geometry.

`XENUINE_DECRYPT` is the primary routine-pointer storage RVA, not a callable
code-entry RVA. Consumers read a `u64` at `module_base + XENUINE_DECRYPT` to
obtain the current callable routine. `UWORLD` is the module-relative RVA of the
encrypted GWorld storage. Its fixed consumer contract is read both storages,
apply that routine to the encrypted value, then obtain the ephemeral live
`UWorld` pointer. The decrypted pointer is used for current-invocation
validation only and is not generated or serialized.

Actor Container/Actor Array and the GameInstance, LocalPlayers, and
PlayerController ownership path form a separate runtime-path enrichment. An
incomplete enrichment does not block a complete Core Offset Catalog. It is
published as authoritative enrichment only when its required path is complete;
otherwise its attempted results and dependency failures appear only in the
Discovery Report. Enrichment readiness additionally requires a Level, a valid
Actor Container/Actor Array, GameInstance, LocalPlayers, and PlayerController.

The enrichment contract is one rooted tree. It starts with a typed `uworld`
path from encrypted module storage through XeDecrypt to the validated live
`UWorld`. The ownership branch continues through `game_instance`,
`local_players`, and `player_controller`; the sibling `actors` branch continues
from UWorld through CurrentLevel, Actor Container, and Actor Array. Each field
is a relative continuation from its declared source role and does not duplicate
the Module-to-UWorld prefix. Core publication always performs the same live
`UWorld` validation even when a later enrichment dependency fails and the
enrichment is therefore omitted.

The `actors` path is accepted only when Actor Array data is non-null and
readable, its bounded geometry satisfies `0 < count <= capacity`, and at least
one non-null element resolves to an `AActor`-derived UObject. Empty or merely
array-shaped memory remains diagnostic rather than authoritative enrichment.

The `local_players` path requires array `count >= 1`, follows element `[0]`
only, and validates the decoded element and controller as `ULocalPlayer` and
`APlayerController`. Later elements are not candidates. A null, unreadable, or
semantically invalid index-zero chain prevents enrichment publication and is
reported with the corresponding typed detector outcome.

The required real live proof is based on these invariants, not a named gameplay
mode. A lobby-only run qualifies when UWorld, ActorLevel, a non-empty valid
Actor Array, `LocalPlayers[0]`, and PlayerController all validate. An active
match and observable movement are not required; a lobby lacking an enrichment
invariant proves only the core layer.

Operational core success with `RUNTIME_ENRICHMENT = None` demonstrates graceful
degradation but does not close this implementation milestone. Delivery
acceptance requires automated coverage plus one current live run whose
generated Rust contains `RUNTIME_ENRICHMENT = Some(...)` and whose provenance
contains the identical complete tree.

Core and enrichment share one generated Rust/provenance pair. The pair always
contains the complete core layer and contains runtime enrichment only when that
entire path is accepted. An incomplete enrichment contributes no constants or
recipes to the generated pair; its typed outcomes remain in the Discovery
Report. No separate runtime-path artifact is published.

The full production command treats `--output` as one destination directory for
the SDK and offset data. It uses fixed offset filenames `offsets.rs`,
`offsets-provenance.json`, and `offsets-discovery-report.json` alongside
`sdk-index.json`, `NamesDump.txt`, `ObjectsDump.txt`, and the `DUMP/` tree. No
additional full-pipeline option selects an individual offset file.

The default Discovery Report contains aggregate candidate accounting, accepted
evidence, dependency state, predicates, and rejection summaries. The explicit
`--debug-discovery` flag adds per-candidate raw/Xe-decoded values and ephemeral
live addresses in hexadecimal. These debug details remain diagnostic and are
excluded from offsets provenance.

The default command fails before attachment when the output directory is not
empty and names `--force-output` in its remediation message. With that explicit
flag, Dumper stages and replaces only its managed artifact set, including the
complete `DUMP/` tree, while preserving unrelated files. It never recursively
clears the destination directory, and old/new managed artifacts cannot be
mixed across captures.

Generated Rust exposes enrichment through a stable
`Option<RuntimeEnrichment>` contract. It is `Some` only when the complete
enrichment path and matching provenance are present, and `None` otherwise. Core
symbols do not change shape based on enrichment availability.

The generated Rust and offsets-provenance JSON adopt the schema-5 catalog shape.
This is an intentional compile-time/schema-version break from the prior flat
scalar catalog. No legacy `GNAMES`, `GOBJECTS`, or GNames geometry aliases are
retained with their old scalar types.

The production full pipeline does not load `offset-selections.yaml` or any other
Offset Selection Manifest. Its five core outputs and optional Runtime
Enrichment tree are fixed domain contracts. Arbitrary reflected/gameplay
offsets remain discoverable in the SDK and manageable through the separate
selector/TUI workflow; they cannot add production catalog fields.

For the fixed enrichment, SDK declarations nominate CurrentLevel, GameInstance,
LocalPlayers, and PlayerController member candidates, while reviewed
GWorld/pattern/native detectors nominate UWorld and the unreflected Actor
Container/Actor Array edges. All nominated paths require current live non-null
semantic validation; SDK presence alone never authorizes publication.

The World-to-Level edge uses the canonical role `ActorLevel`. CurrentLevel and
PersistentLevel declarations are one normalized candidate only when they share
the member offset and resolve to the exact same live `ULevel`, with both aliases
retained as evidence. If they resolve to different valid Levels, enrichment is
ambiguous and is not published.

## Consequences

Consumers can depend explicitly on the core layer without implying that live
ownership traversal succeeded. They must use the generated layer metadata to
detect whether complete runtime enrichment is present. The Discovery Report is
always diagnostic and never upgrades a partial enrichment into current
authority.
