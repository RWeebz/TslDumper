# Build-Agnostic TslGame Access, Traversal, and Enumeration

**Date:** 2026-07-28

**Status:** Research recommendation

**Scope:** The current-invocation semantic discovery route, its memory access boundary, registry traversal, SDK enumeration, runtime discovery, and publication. This note does not change the intentionally build-pinned compatibility route.

## Executive answer

The dumper cannot truthfully promise that it contains *no hardcoded knowledge*. It must know how to find the intended process, read a Windows PE image, decode the supported TslGame/Unreal dialects, recognize semantic anchors, and stay within operational safety limits. More importantly, discovery has a real bootstrap dependency: some target facts cannot be validated until earlier target facts have already been recovered ([normative bootstrap policy](../CONTEXT.md#L922), [ADR 0009](../adr/0009-runtime-semantic-offset-authority.md)).

The useful, enforceable guarantee is narrower and stronger:

> On the semantic route, no build-specific address, RVA, key, layout offset, count, stride, class identity, or fallback value may be accepted as authority. Every target fact must be derived from the current process instance, represented as a typed capability, validated semantically, proven unique, and bound to the same capture epoch before it can enable downstream reads.

That guarantee needs five changes around the already-good discovery architecture:

1. Separate **target values**, **supported-dialect assumptions**, **semantic intent**, and **safety policy** in both types and modules.
2. Finish moving residual walker geometry—especially GNames pointer cells and payload/header geometry, GObjects count width and pointer width, and linked-list bounds—out of implicit source constants and into validated recipes or safety policy.
3. Add a **registry epoch seal** around the one permitted GNames and GObjects walks. Per-slot stability is necessary, but it does not prove that the registry root, counts, or chunk table stayed stable for the whole walk.
4. Make the capability dependency graph executable: unresolved or ambiguous prerequisites must block downstream reads and produce a typed diagnostic, never invoke a default.
5. Certify each game update with relocation, ambiguity, stale-value poisoning, capture-stability, and transactional-publication tests—not merely a successful dump on one machine.

The existing semantic route already implements much of this: candidate-only patterns, typed traversal recipes, staged snapshots, exact accounting, retained-snapshot SDK generation, dependency-closed runtime selection, and fail-closed publication. The remaining work is to turn those conventions into structural invariants that CI can enforce.

## What “hardcoded” must mean

Treating every literal as equally suspect would move useful policy into data files without improving correctness. The relevant distinction is whether a value can select or interpret target state.

| Category | Examples | Required treatment |
|---|---|---|
| **Build-specific target fact** | absolute VA, RVA, decrypted global, encryption key, object stride, field offset, target count, known class pointer, copied output | Prohibited as an authority on the semantic route. Derive from the current invocation, validate, and bind to evidence. No fallback. |
| **Supported-dialect assumption** | x86-64 pointer cell width, count encoding, FName entry header and payload geometry, FUObjectItem recipe family, reflection link grammar, supported instruction decoders | Allowed only in a closed, versioned dialect definition. A detector selects exactly one dialect from live evidence; unsupported or ambiguous evidence fails closed. |
| **Semantic intent** | expected executable/module identity, exact `World`/`Class`/`Package` anchors, property ownership rules, desired runtime targets | Necessary. Keep as typed target profiles and semantic validators. It must constrain attachment and meaning, not provide numeric target values. |
| **Safety policy** | maximum candidates, maximum bytes, retry budget, traversal/cycle bound, capture timeout | Necessary and intentionally source-owned or operator-owned. Keep in `CaptureSafetyPolicy`, separate from engine ABI and discovery recipes. |

This is consistent with the repository's current distinction between operational safety and engine ABI ([`CaptureSafetyPolicy`](../../src/capture_profile.rs#L16)) and with the rule that semantic authorities may not accept static or fallback target values ([domain policy](../CONTEXT.md#L45)). It also makes review possible: any literal that affects a target address or byte interpretation belongs to a dialect or a discovered recipe; any literal that only limits work belongs to policy.

The default `run` route currently remains intentionally Reviewed Build-Pinned SDK Authority ([route selection](../../src/main.rs#L225), [pinned execution branch](../../src/main.rs#L397)). Therefore a repository-wide claim of “no hardcoding” would be false. Initially scope the guarantee to `run --semantic-discovery`. If the product later wants the guarantee to describe ordinary `run`, make semantic discovery the default and require an explicit compatibility flag for the pinned route; that is a product/ADR decision, not a refactor hidden inside discovery.

## Current baseline and residual hardcoding

### What already supports a build-agnostic route

- Pattern Catalog entries are candidate locators only: the catalog cannot carry a selected target value, and all alternatives are decoded before semantic selection ([catalog contract](../../src/pattern_catalog.rs#L1), [catalog validation](../../src/pattern_catalog.rs#L483), [capture enumeration](../../src/pattern_catalog.rs#L869)). Equivalent instruction sites canonicalize to one semantic target while distinct recipes remain distinct candidates ([canonicalization test](../../src/pattern_catalog.rs#L1533), [distinct-recipe test](../../src/pattern_catalog.rs#L1714)).
- Production bootstrap derives XeDecrypt and GNames from the live capture, then proves roots and counts semantically before accepting exactly one candidate ([bootstrap path](../../src/bootstrap_discovery.rs#L4125)).
- GNames and GObjects are walked once under typestate control; reflection and SDK generation consume retained snapshots instead of silently returning to live registries ([SDK runtime stages](../../src/sdk_runtime.rs#L49), [SDK generator inputs](../../src/sdk_dump.rs#L302)).
- GWorld is catalog-located but semantically selected by exact retained `World` identity; a first-non-null or writable-memory fallback is prohibited ([GWorld discovery](../../src/gworld.rs#L231)).
- Runtime target selection is dependency-closed, and publication requires unique core evidence while optional enrichment is atomic ([selection compiler](../../src/runtime_selection.rs#L134), [core resolution](../../src/runtime_publication.rs#L474), [optional enrichment](../../src/runtime_publication.rs#L798)). Publication writes the evidence report first and commits the authoritative pair only after success ([transaction boundary](../../src/runtime_publication.rs#L2211)).
- Live memory is accessed through a transport-neutral `MemoryReader`; captured regions are immutable for local validation and mapping changes are handled with bounded retries ([reader contract](../../src/memory.rs#L340), [captured ranges](../../src/memory.rs#L412)).

These are the right foundations. They remove the most dangerous kind of hardcoding: values that silently continue to look plausible after a game update.

### Residual target and dialect assumptions

| Area | Current residual | Risk | Recommended destination |
|---|---|---|---|
| Target binding | Semantic PID selection still names `TslGame.exe` and the `UnrealWindow` class in source ([selection](../../src/main.rs#L992), [window lookup](../../src/memory.rs#L975)); module validation uses the exact TslGame module name. | It is semantic intent, not a layout offset, but it is hidden and difficult to version or test. | A closed `TargetProfile`/`TargetBinding` supplied to attach and validated against executable, module, window, PE identity, and process-instance evidence. Do not relax it to arbitrary-process auto-attach. |
| GNames | The walker reads 8-byte chunk and entry pointer cells and interprets an entry header/payload at fixed geometry, including payload at `+0x10` ([walk](../../src/names.rs#L581), [on-demand resolution](../../src/names.rs#L834)). Count width is closed to 4 or 8 bytes ([initialization](../../src/names.rs#L90)). | A layout change can corrupt traversal even if root discovery succeeds. | Extend `GNamesRecipe` with pointer-cell width, count encoding, header decoding, payload offset/encoding, block/slot geometry, and invariant validators. Select exactly one recipe from live evidence. |
| GObjects | Initialization reads an `i32` count and a 64-bit array pointer ([initialization](../../src/objects.rs#L475)); item pointer captures are fixed at 8 bytes ([walk](../../src/objects.rs#L729)). Item stride and object offset are already discovered. | Count or pointer-cell ABI changes remain implicit. | Extend `GObjectsRecipe` with count encoding/signedness, root pointer width, item pointer width, and optional serial/stability fields. |
| Registry consistency | Initialization reads roots/counts once. GObjects double-reads each item pointer, but neither registry is sealed by re-reading root/count/chunk metadata after the full walk ([GNames one-walk boundary](../../src/names.rs#L819), [GObjects per-slot stability](../../src/objects.rs#L729)). | A registry mutation can produce a locally plausible mixed-epoch snapshot. | Add start/end `RegistryEpochSeal` evidence and bounded full-walk retry. Never publish a mixed epoch. |
| Discovery envelopes | Root/count windows, decoder grammars, early-UObject and reflection search envelopes, runtime array/tail windows are source-owned supported dialects. | Reviewers may mistake an expanded envelope for harmless tuning; overly broad envelopes increase accidental candidates. | Put them in versioned dialect types with independent semantic validators and candidate budgets. Expansion requires negative evidence and an ADR/research update. |
| SDK traversal policy | Linked-field collection has a fixed traversal bound in SDK generation ([linked traversal](../../src/sdk_dump.rs#L734)). | This is a safety bound hidden beside ABI logic. | Move it to `CaptureSafetyPolicy`; keep cycle and out-of-snapshot failures semantic. |
| Pinned compatibility route | Ordinary `run` selects exact PE identity and fixed recipes ([pinned branch](../../src/main.rs#L397)). | Users can mistake compatibility behavior for current-invocation semantic discovery. | Keep it explicitly named and isolated, or change the product default. Never share its values with semantic modules. |

Supported dialects are not a loophole for reintroducing build-specific values. A dialect may describe *how to interpret evidence*, but it must not say “for build X, use offset Y.” New game builds should normally select an existing dialect with newly located live candidates. A new dialect is warranted only when byte-level interpretation or validation grammar genuinely changes.

## Required architecture

### Capability pipeline

Make the dependency graph the only way to acquire authority:

```text
TargetProfile
  -> TargetSession(process-instance lease)
  -> CapturedModule(PE identity + immutable ranges)
  -> XeDecryptRecipe
  -> GNamesRecipe -> sealed NameSnapshot
  -> GObjectsRecipe + UObjectLayout -> sealed ObjectSnapshot
  -> ReflectionLayout -> SDK Snapshot
  -> GWorldRecipe + exact World identity
  -> runtime target recipes
  -> validated runtime catalog
  -> transactional publication
```

Every arrow represents both a data dependency and permission to read. A later detector cannot receive a raw `MemoryReader` plus ad hoc integers; it receives a session-scoped reader and validated prerequisite capabilities. A blocked node performs no downstream reads.

Use one outcome algebra throughout discovery:

```text
DiscoveryOutcome<T> =
    Unique(ValidatedCapability<T>, Evidence)
  | Missing(Accounting, Diagnostics)
  | Ambiguous(CandidateSet, Accounting, Diagnostics)
  | Unsupported(DialectOrDependency, Diagnostics)
  | ReadFailed(TransportOutcome, AddressContext)
```

The existing snapshot statuses and evidence records already provide most of this shape ([traversal status](../../src/sdk_runtime.rs#L15), [snapshot accounting](../../src/sdk_snapshot.rs#L80), [evidence validation](../../src/sdk_snapshot.rs#L1613)). Standardizing it closes two failure-prone seams: translating ambiguity into a guessed first candidate, and translating dependency failure into a generic empty collection.

Each `ValidatedCapability<T>` should contain:

- process-instance and module/build identity;
- capture epoch/range identity;
- typed recipe or semantic value, using RVA where code location is required;
- detector/dialect version;
- complete candidate accounting and rejected-candidate reasons;
- semantic validators executed and their outcomes;
- prerequisite capability identities;
- stability/epoch evidence where live mutable state was read.

Constructors for validated capabilities should be private to detectors/validators. Consumers get typed accessors, not a way to manufacture “validated” recipes from integers.

### Access invariants

1. **Process-instance lease, not PID identity.** Attachment must retain an open process handle and bind all evidence to executable/module identity. Windows documents that a process handle remains valid until closed and that a PID is valid only for the process lifetime ([Microsoft: Process Handles and Identifiers](https://learn.microsoft.com/en-us/windows/win32/procthread/process-handles-and-identifiers)). Detach or process exit invalidates every capability.
2. **Least sufficient rights and exact read outcomes.** `OpenProcess` checks requested rights, and `ReadProcessMemory` requires read access and fails if the requested area is not accessible ([Microsoft: OpenProcess](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-openprocess), [Microsoft: ReadProcessMemory](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-readprocessmemory)). Preserve the current exact-length and transport-outcome contract; never treat zero-filled driver output as a successful pointer.
3. **RVA plus current module base, never persisted VA.** PE virtual addresses depend on the image base, while RVAs remain relative to the loaded image ([Microsoft: PE Format](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format)). Store catalog sites and evidence as module identity + RVA; recompute VAs only inside the bound session. The runtime handoff already refuses serialized absolute addresses ([handoff](../../src/live_capture.rs#L36)).
4. **Memory map is a diagnostic and safety input.** `VirtualQueryEx` reports the state/protection/type of consecutive page regions ([Microsoft: VirtualQueryEx](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-virtualqueryex)). Use it to classify or preflight reads and detect mapping changes, never as proof that a candidate has the intended semantic role.
5. **Captured bytes are immutable.** Candidate decoding and local structure validation operate only on explicit captured ranges. Hidden live reads from parsers are prohibited. If an additional range is needed, return a typed range request to the capture coordinator.
6. **Checked address arithmetic.** Every base + offset, index * stride, range end, and count conversion is checked before a read. Canonicality, module/range membership, alignment, and mapping requirements are explicit validators, not incidental exceptions.

### Traversal and epoch invariants

`ReadProcessMemory` specifies a read of the requested byte range; it does not provide a cross-call transaction. It is therefore an inference—not an OS guarantee—that several individually successful reads describe one registry state. TslGame's object array is also mutable; Epic documents an internal object-array lock, recycled indices, and serial numbers for `FUObjectArray` ([Epic: FUObjectArray](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/CoreUObject/FUObjectArray?lang=en-US)). An external dumper cannot assume it participates in that engine lock.

Add a `RegistryEpochSeal` for both GNames and GObjects:

1. At walk start, capture the raw registry storage, decoded root(s), count/capacity, chunk/block table identity, and any available epoch/serial metadata using the selected recipe.
2. Validate the start metadata semantically: non-null/canonical roots, supported encodings, count/capacity relations, policy limits, and mapped ranges.
3. Walk exactly the declared index domain. Record one terminal outcome per index. For mutable pointer slots, retain the current before/after read and optional serial verification.
4. At walk end, re-read and decode the same metadata fields.
5. Accept only if start and end seals are identical under the recipe's equality rule and all accounting invariants hold. Otherwise discard the entire snapshot and retry the whole walk within policy.
6. On retry exhaustion, return `UnstableEpoch`; do not publish the partial snapshot and do not silently revisit individual slots later.

The seal does not pretend to create perfect atomicity. It is an explicit, testable detection envelope. If a future dialect exposes a reliable generation counter or lock-compatible snapshot mechanism, add it as a stronger epoch strategy behind the same interface.

Other traversal invariants:

- One declared registry walk per accepted capture stage; retries create a new candidate epoch and discard the old one.
- Exact terminal accounting: `accepted + semantically_rejected + unreadable + unstable == declared_count`, with no duplicate or missing index.
- No first-match semantics. Enumerate the complete bounded candidate set, canonicalize equivalent evidence, validate each candidate, and require exactly one semantic survivor.
- Enumeration order is never authority. Epic's public `TObjectIterator` documentation explicitly says iteration order is indeterminate ([Epic: TObjectIterator](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/CoreUObject/TObjectIterator?lang=en-US)).
- Names are decoded through the selected dialect and validated against exact anchor roles. `FName` exposes name semantics, not a stable external-memory offset contract ([Epic: FName](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/Core/FName)).
- Object class, name, outer, superclass, child/property link, and ownership edges must resolve inside the retained snapshot unless the recipe explicitly marks an external terminal. Cycles, broken closure, duplicate ownership, and out-of-snapshot links are hard validation failures.
- Reflection only describes opted-in Unreal metadata; it is not a complete C++ layout oracle ([Epic: Reflection System](https://dev.epicgames.com/documentation/en-us/unreal-engine/reflection-system-in-unreal-engine)). Therefore infer only declared reflection facts, check aggregate size/alignment/super closure, and label generated property spans as reflected spans, as the current generator does ([aggregate validation](../../src/sdk_dump.rs#L541), [rendering](../../src/sdk_dump.rs#L1443)).
- World selection uses exact retained semantic identity and context evidence. Unreal supports multiple world contexts whose current worlds can change ([Epic: FWorldContext](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/Engine/FWorldContext), [Epic: EWorldType](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/Engine/EWorldType__Type?lang=en-US)); a non-null pointer or first candidate is insufficient.

### Semantic validator matrix

| Capability | Required semantic proof before uniqueness |
|---|---|
| Target session/module | Expected profile matches process executable, module name, PE machine/sections, captured module identity, and retained process instance. |
| XeDecrypt | Candidate code decodes under a supported instruction grammar; live calls decrypt several independent encrypted samples into canonical, mapped, role-consistent pointers; equivalent sites canonicalize; one distinct recipe survives. |
| GNames | Recipe decodes storage/root/counts under one dialect; counts/capacities and block geometry agree; exact required anchors decode with valid strings and stable indices; full walk closes accounting and epoch seal. |
| UObject/GObjects | Root/count/item recipe agrees structurally; sampled items yield canonical object pointers; object index equals slot; name indices resolve in the retained NameSnapshot; class/outer relations are plausible and closed; exact metaclass anchors exist; full walk closes accounting and epoch seal. |
| Reflection | Competing field/link roles are tested across many retained objects; class/struct/property roles satisfy exact anchors, ownership, acyclic traversal, sizes, alignment, and superclass closure; one tuple survives. |
| SDK snapshot | All emitted declarations derive from retained Name/Object snapshots and the selected reflection layout; collisions, broken links, impossible spans, and missing dependencies are terminal. |
| GWorld | Candidate decrypts/loads to the exact retained `World` class/object identity and satisfies world/level/context relations; all catalog alternatives are accounted; exactly one survives. |
| Runtime target | Recipe produces the expected semantic field/array/edge across multiple independent objects; pointer/array geometry, count/capacity, owner/element type, bounds, and dependency closure all pass. |
| Publication | Evidence root matches build/capture/session; every core target is `Unique`; optional groups are complete and atomic; provenance/dependencies validate; report is durable before authoritative output replaces the prior pair. |

Multiple independent objects are important. A candidate that works for only the known exemplar is fingerprinting, not semantic validation. Each detector should define a minimum diversity set—different classes, inheritance depths, counts, empty/non-empty arrays, and null/non-null optional edges—bounded by policy.

## Capability dependencies and failure behavior

The dependency graph must be visible in the evidence report and enforced at runtime:

| Failed capability | Downstream behavior |
|---|---|
| Target/module capture | No pattern decode or target memory reads. |
| XeDecrypt | GNames, GObjects, GWorld, and encrypted runtime paths become `Unsupported(Dependency)` with no reads. |
| GNames | No name-dependent GObjects selection, reflection, SDK, or World identity validation. |
| GObjects/UObject layout | No object snapshot, reflection, SDK, GWorld semantic selection, or runtime object traversal. |
| Reflection | Core SDK publication fails; runtime targets independent of reflection may be reported as evidence but cannot bypass their declared dependencies. |
| Core runtime target | Write diagnostics/report only; do not replace the authoritative runtime catalog pair. |
| Optional enrichment | Publish no part of that enrichment group; core publication may proceed if independent and valid. |
| Epoch seal | Discard that complete walk, retry within policy, then fail `UnstableEpoch`; never publish partial or mixed-epoch data. |

Diagnostics should distinguish `Missing`, `Ambiguous`, `UnsupportedDialect`, `DependencyBlocked`, `ReadFailed`, `UnstableEpoch`, and `InvariantViolation`. Each must contain candidate counts, rejection reasons, relevant RVAs/ranges (not persisted live VAs), transport outcome, prerequisites, and remediation guidance. Existing evidence validation already requires actionable diagnostics for unresolved records ([snapshot evidence](../../src/sdk_snapshot.rs#L1613)); extend the same requirement to bootstrap and traversal stages.

Failure must preserve the last known-good files but make their staleness unambiguous. The current report-first/pair-later transaction and rollback behavior is the correct model ([pair rollback](../../src/runtime_publication.rs#L2235)). A failed current invocation must never relabel an older artifact as current.

## Update certification protocol

A game update is certified for semantic discovery only after all gates pass:

1. **Bind the invocation.** Capture process-instance, module base, stable PE identity, section map, transport, profile, and safety policy. Reject a changed process/module before reading target structures.
2. **Decode catalog candidates offline.** Validate schema and full family coverage before live reads. Decode every alternative inside immutable `.text` bytes, canonicalize equivalent targets, and preserve every distinct typed recipe.
3. **Change locators narrowly.** Update/add an AOB only to enumerate candidates. It may contain masks, capture operands, decoder kind, semantic target, and evidence; it may not contain a selected address, result offset, key, or build fallback. Preserve both accepted and rejected research evidence.
4. **Introduce a dialect only when required.** First test whether the new build selects an existing dialect with new evidence. A new dialect requires byte fixtures, positive and negative validators, ambiguity cases, and a documented compatibility envelope.
5. **Bootstrap live semantics.** Validate XeDecrypt and GNames, then GObjects/UObject, then reflection, in dependency order. Require complete candidate accounting and exactly one survivor at each authority boundary.
6. **Seal full walks.** Run the single GNames and GObjects enumerations with start/end epoch seals, per-slot checks, bounded whole-walk retries, and exact terminal accounting.
7. **Prove relational semantics.** Exercise anchors, metaclass roots, ownership, inheritance, reflected spans, World identity, runtime arrays/edges, and dependency closure across diverse retained objects.
8. **Run adversarial tests.** Inject missing, duplicated, equivalent, and semantically false candidates; reorder catalog and evidence inputs; mutate root/count/chunk metadata mid-walk; force unreadable/paged/zero-pointer transport outcomes; and verify deterministic fail-closed results.
9. **Run relocation/metamorphic tests.** Relocate every authority-bearing numeric field in fixtures—module base, registry storage, pointer cells, count fields, chunk/block tables, item stride/object offset, entry payload/header geometry, UObject/reflection fields, GWorld, and runtime arrays—without editing production constants. The same semantic records must be recovered or a declared unsupported dialect must result.
10. **Poison stale authority.** Replace known current RVAs, offsets, keys, and old generated output with plausible wrong values in test inputs. Prove that no semantic selection or publication changes because production code cannot read those values.
11. **Verify transport equivalence.** Replay identical captured bytes through process and driver readers and require identical semantic outcomes and accounting. Transport-specific failure codes may differ, selected target facts may not.
12. **Publish transactionally.** Persist the complete evidence report first. Replace the SDK/runtime authoritative artifacts only if all core evidence, dependency, provenance, stability, and uniqueness gates pass.
13. **Retain the oracle.** Keep the previous build fixtures and failures as regression oracles. A new update must not broaden old evidence into ambiguity or make a previously rejected false candidate valid without explicit review.

Certification should output a machine-readable manifest containing the build/capture identity, target profile, dialect versions selected, Pattern Catalog digest, safety-policy digest, candidate accounting, epoch seals, validated capabilities and dependency hashes, tests executed, and artifact digests. It records evidence; it is never an input that supplies target values to a later discovery run.

## CI and architectural enforcement

Add checks that make violations difficult to express:

- **Dependency/import barrier:** semantic production modules cannot import pinned SDK authorities, `current_engine`/verified-version constants, legacy discovery, generated artifacts, or fixture directories. Tests may consume those only as oracles.
- **Schema barrier:** Pattern Catalog and handoff schemas reject any result-bearing field such as selected VA/RVA, recovered key, chosen layout, or fallback offset.
- **Type barrier:** walkers accept `ValidatedRecipe<GNames>`, `ValidatedRecipe<GObjects>`, and retained prerequisite snapshots—not public structs constructible from arbitrary integers.
- **Read-permission barrier:** detector contexts expose only ranges/capabilities enabled by satisfied dependencies. A dependency-blocked detector has no reader token.
- **Policy barrier:** safety bounds come from `CaptureSafetyPolicy`; ABI/dialect modules cannot import product limits, and safety policy cannot encode target offsets.
- **Relocation suite:** every target-bearing address and layout field moves independently in fixtures while semantic output remains invariant.
- **Permutation suite:** catalog, evidence, object, and candidate order changes do not affect selection or publication bytes.
- **Ambiguity suite:** two distinct semantically valid recipes always produce `Ambiguous`; they are never broken by order, lowest RVA, or first match.
- **Epoch suite:** root, count, capacity, chunk table, item pointer, and optional serial changes at each possible read boundary either trigger a whole-walk retry or `UnstableEpoch`.
- **No-downstream-read suite:** inject each prerequisite failure and assert the exact read trace stops at the declared capability boundary.
- **Stale-value poison suite:** recognizable values from the current build and prior reports are absent from semantic production constants and cannot influence output.

Existing tests already cover important portions: relocation, candidate canonicalization, order-invariant publication, unstable object slots, transport-equivalent captures, paged read classification, build mismatch before reads, ambiguity, and report-only core failure. The missing emphasis is systematic relocation of the residual GNames/GObjects dialect fields, full-walk epoch mutation, stale-authority poisoning, and architectural import/read barriers.

## Phased implementation plan

### Phase 0 — Define and measure the guarantee

- Adopt the four-way classification in this note and state that the guarantee initially applies to `--semantic-discovery`.
- Add an inventory test/report that identifies numeric literals and dependencies in authority-bearing modules. Review findings manually by category; do not use a naive “no hex literals” rule.
- Record the capability graph and outcome algebra in `docs/CONTEXT.md` and an ADR.

**Exit:** every existing constant in the semantic route is classified as discovered target fact, supported dialect, semantic intent, or safety policy; unclassified authority-bearing values fail review.

### Phase 1 — Strengthen boundaries without changing discovery

- Introduce `TargetProfile`, session/process-instance identity, typed capability IDs, and the common `DiscoveryOutcome<T>`.
- Make validated recipe constructors detector-private.
- Enforce pinned/legacy/fixture import barriers and downstream read tracing in CI.
- Move the SDK linked traversal bound into `CaptureSafetyPolicy`.

**Exit:** pinned values cannot flow into semantic modules, and blocked dependencies provably cannot issue reads.

### Phase 2 — Complete dialect recipes

- Extend GNames recipes with pointer/count/header/payload/block geometry and encoding.
- Extend GObjects recipes with count encoding, root/item pointer widths, and stability/serial strategy.
- Group current bootstrap, reflection, and runtime envelopes into versioned supported-dialect definitions with narrow validators.
- Add relocation, incompatible-dialect, and ambiguity fixtures for every new field.

**Exit:** walkers contain no implicit target-interpretation geometry; they execute a unique validated recipe or return `Unsupported`/`Ambiguous`.

### Phase 3 — Add sealed capture epochs

- Implement start/end `RegistryEpochSeal` evidence for GNames and GObjects.
- Add bounded full-walk retries and retain per-slot object stability.
- Propagate epoch identity into NameSnapshot, ObjectSnapshot, SDK evidence, runtime selection, and publication provenance.

**Exit:** registry mutation cannot yield an authoritative mixed-epoch dump in the mutation test matrix.

### Phase 4 — Certify semantic validators and publication

- Define the minimum diversity set and proof obligations for each capability in the validator matrix.
- Add stale-value poisoning, candidate/evidence permutations, semantic false positives, incomplete capabilities, and old-artifact preservation tests.
- Generate the certification manifest and require it for “supported current build” status.

**Exit:** a new build is accepted only through current-invocation evidence, semantic uniqueness, dependency closure, epoch stability, and transactional publication.

### Phase 5 — Decide the product default

- If product policy requires ordinary usage to be build-agnostic, make semantic discovery the default and put build-pinned execution behind an explicit compatibility option.
- Keep the pinned implementation isolated for replay/emergency recovery or retire it in a separate reviewed change.

**Exit:** user-facing terminology and route selection accurately describe the guarantee.

## Irreducible pinned inputs

Even after all phases, these inputs remain deliberately reviewed and versioned:

- Windows process/driver transport behavior, PE parsing, x86-64/little-endian assumptions, canonical-address rules, and supported instruction grammars;
- a target profile describing the intended executable/module/window identity and anti-misattachment constraints;
- the supported TslGame/Unreal dialect set for name registries, object arrays, reflection links, encryption/decryption, World discovery, and runtime arrays/edges;
- Pattern Catalog AOBs and decode recipes as narrow candidate enumerators, never selected results;
- semantic anchor vocabulary and role constraints used to prove name, metaclass, property, World, level, and runtime meaning;
- operational safety policy: candidate/range/byte/count bounds, retry budgets, timeouts, and maximum traversal work;
- build-pinned compatibility inputs, while that explicit route continues to exist.

These are not update-specific shortcuts. They define what the dumper knows how to interpret and how much work it is permitted to do. If a new build lies outside that envelope, the correct output is actionable `Unsupported`, not a guess.

## Recommended acceptance statement

After Phases 1–4, the project can make this auditable claim:

> For semantic discovery, TslGame access, traversal, enumeration, SDK recovery, and runtime publication use no accepted build-specific target values or fallbacks. All target facts are derived from the attached process instance, validated against retained semantic evidence, required to be unique and dependency-complete, sealed against detected registry mutation, and published transactionally. Source-owned values are limited to reviewed target intent, supported dialect definitions, candidate-location grammars, and operational safety policy; inputs outside those envelopes fail closed.

That is stronger than “we removed the offsets.” It covers the entire authority chain—from process attachment through traversal and enumeration to the bytes users eventually consume.

## Sources

### Repository authority and evidence

- [Normative domain policy and glossary](../CONTEXT.md)
- [ADR 0009: runtime semantic offset authority](../adr/0009-runtime-semantic-offset-authority.md)
- [ADR 0010: pattern-assisted bootstrap discovery](../adr/0010-pattern-assisted-bootstrap-discovery.md)
- [ADR 0015: typed runtime path artifacts](../adr/0015-typed-runtime-path-artifacts.md)
- [ADR 0016: layered core offsets and runtime enrichment](../adr/0016-layer-core-offsets-and-runtime-enrichment.md)
- [ADR 0021: fingerprint stable code and bind runtime decrypt routines](../adr/0021-fingerprint-stable-code-and-bound-runtime-decrypt-routines.md)
- [Hardcoded data and pattern-search audit](tslgame-hardcoded-data-and-pattern-searching-audit.md)
- [SDK runtime layout architecture research](sdk-runtime-layout-architecture-20260727.md)
- [Runtime attachment, World selection, and catalog publication research](runtime-attachment-world-selection-and-catalog-publication-20260728.md)

### External primary sources

- Microsoft, [ReadProcessMemory](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-readprocessmemory)
- Microsoft, [VirtualQueryEx](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-virtualqueryex)
- Microsoft, [PE Format](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format)
- Microsoft, [Process Handles and Identifiers](https://learn.microsoft.com/en-us/windows/win32/procthread/process-handles-and-identifiers)
- Microsoft, [OpenProcess](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-openprocess)
- Epic Games, [Reflection System in Unreal Engine](https://dev.epicgames.com/documentation/unreal-engine/reflection-system-in-unreal-engine)
- Epic Games, [FUObjectArray](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/CoreUObject/FUObjectArray?lang=en-US)
- Epic Games, [TObjectIterator](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/CoreUObject/TObjectIterator?lang=en-US)
- Epic Games, [FName](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/Core/FName)
- Epic Games, [FWorldContext](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/Engine/FWorldContext)
- Epic Games, [EWorldType](https://dev.epicgames.com/documentation/en-us/unreal-engine/API/Runtime/Engine/EWorldType__Type?lang=en-US)
