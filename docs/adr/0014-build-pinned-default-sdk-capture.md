# ADR 0014: Make exact-identity build-pinned SDK capture the default

## Status

Accepted; identity fingerprint amended by ADR 0021 and the no-index/no-TUI
clause amended by ADR 0022

## Date

2026-07-25

## Context

The semantic-discovery pipeline remains the strongest route for deriving and
proving layouts on an unfamiliar build, but the current live capture is blocked
in property-role selection after the bootstrap roots and registry walks have
already been researched. The immediate product milestone is narrower: emit a
usable C++ SDK, NamesDump, and ObjectsDump for one reviewed TslGame build quickly
and predictably.

ADR 0009 intentionally prohibited a build identity, source constants, and AOB
uniqueness from becoming production authority. That remains the right rule for
semantic discovery and generated gameplay/runtime offsets. It prevents a stale
known value from masquerading as current semantic evidence. For the default SDK
milestone, however, operators explicitly accept manual maintenance on every
build change. Keeping the default SDK behind the unresolved generalized selector
would make that research dependency part of the product contract.

The reviewed target has PE timestamp `0x6A59CC87` and
`SizeOfImage = 0x19CE9000`. ADR 0021 replaces this ADR's original full mapped
image hash gate with the stable reviewed `.text` identity because runtime
decryption and writable state make whole reconstructed images invocation-local.
Current-build research also records narrow locators and the complete registry,
UObject, and V3 reflection recipes required by the existing traversal and
renderer.

## Decision

Implicit execution and explicit `run` select a **Build-Pinned SDK Capture**.
`run --semantic-discovery` selects the preserved semantic pipeline. The routes
are explicit and there is no fallback in either direction.

One production current-build definition owns the pinned module identity,
XeDecrypt/GNames/GObjects locators and recipes, pointer transforms, registry
geometry, UObject layout, V3 reflection layout, and the expected shape of the
closed 50-case address-selected `UProperty::SetupOffset` program. Comments cite
the reviewed current-build research. The archived engine definition remains a
test fixture and is not used by this route.

Pinned authority becomes usable only after the complete stable code identity
matches: timestamp, image size, and reviewed `.text` name/RVA/size/SHA-256. The
identity check precedes locator resolution, pinned registry/layout reads, and
artifact writes. A mismatch reports every expected and observed field.

After that gate, the operation:

1. resolves only XeDecrypt, GNames, and GObjects with bounded locators, then
   decodes the V3 program from the identity-gated reviewed site RVA;
2. rejects zero matches, excessive matches, out-of-range extraction, unreadable
   results, companion-geometry disagreement, or multiple distinct targets;
3. verifies bounded registry metadata and name zero `None`;
4. checks fixed pre-walk samples for slot/internal-index agreement, class/outer
   membership, UObject flags readability, UStruct sizes/alignment and links,
   UObject-backed property links, shapes, flags, and decoded offsets;
5. performs exactly one complete GNames Walk and one complete GObjects Walk;
6. captures reflection declarations and renders only from retained records; and
7. stages the complete C++ SDK, NamesDump, ObjectsDump, and optional PE Dump in a
   sibling directory before transactionally promoting it with rollback on
   publication errors.

Pinned capture does not emit `sdk-index.json`, Bootstrap Discovery records, or
Runtime Discovery records. It does not reattach, discover GWorld, open the
selection UI, or invoke the Offset Generator. Build-pinned values therefore
never claim semantic provenance and cannot be consumed as runtime-offset
authority.

The Pattern Catalog, semantic role selector, two-attachment runtime handoff,
GWorld discovery, and detached generation retain their current behavior under
`run --semantic-discovery` and the other existing command contracts. Options
that belong only to those phases are rejected when the default pinned route is
selected.

## Consequences

- The common current-build SDK workflow is short, bounded, and does not require
  a Pattern Catalog.
- Every build change fails closed until a maintainer deliberately reviews and
  updates the single definition and its frozen fixture.
- A narrow locator tolerates address relocation within the exact image without
  introducing candidate ranking or generalized discovery.
- Cheap live checks catch corrupt roots and obvious stale layout data, but they
  do not claim the generality of semantic derivation.
- The complete output set is transactional. Any identity, bootstrap, sanity,
  traversal, reflection, or render failure preserves the previous successful
  artifacts.
- Semantic discovery remains available for research and future-build recovery;
  a pinned failure never starts it automatically.

## Supersedes

This ADR supersedes ADR 0009 only where ADR 0009 prohibits reviewed static
authority for the exact-identity-gated default SDK capture described here. ADR
0009's closed current-invocation authority model remains fully accepted for
`--semantic-discovery`, SDK indexes, Property Offset generation, Native Offset
generation, GWorld, and all Runtime Semantic Discovery.

This ADR also narrows ADR 0013's statement that production `run` always performs
the semantic two-attachment pipeline. That ordering remains accepted for
`run --semantic-discovery`; default `run` stops after the one-attachment pinned
SDK publication boundary.

## Rejected alternatives

- **Automatically fall back to semantic discovery** — rejected because a quick
  production run could silently become a long research capture and obscure the
  real pinned-definition failure.
- **Match only timestamp and image size** — rejected because distinct binaries
  can share coarse PE metadata; the stable `.text` fingerprint remains part of
  the conjunction.
- **Copy the archived fixture or sibling TslDumper numbers** — rejected because
  they target other code and are behavioral/output references only.
- **Persist a build-pinned SDK index using semantic record kinds** — rejected
  because it would mislabel manual build authority and allow downstream tools
  to consume provenance that was never derived semantically.
- **Publish files as the renderer writes them** — rejected because a partial
  refresh can destroy the last usable SDK.
