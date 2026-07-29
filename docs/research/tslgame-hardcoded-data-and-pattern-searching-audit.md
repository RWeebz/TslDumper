# TslGame hardcoded data and pattern-searching audit

**Date:** 2026-07-28

**Status:** Research only. This note describes the current dirty worktree as it existed on 2026-07-28; it is not a clean-commit inventory and does not change production authority.

**Scope:** Inventory current TslGame build-sensitive constants, AOB/signature-search surfaces, non-AOB discovery assumptions, presentation/selection configuration, and legacy/test/research oracles. Assess next-version risk and define the scope of a future whole-version refresh skill.

## Executive conclusion

The repository does not have one uniform “hardcoded offsets” mechanism. It has two deliberately separate production authority models plus several non-authoritative configuration and evidence surfaces:

1. The default **Reviewed Build-Pinned SDK Authority** is intentionally a mixed hardcoded-plus-AOB implementation. It admits exactly one reviewed build through a complete PE/code identity gate, uses three fixed AOB locators plus fixed registry/layout/decryption recipes, and stops after SDK publication.
2. Explicit `run --semantic-discovery` uses **Current-Invocation Semantic Authority**. Its Pattern Catalog currently contains nine authorized AOB entries, but those AOBs enumerate typed candidates only. Closed instruction decoders derive candidates, and live semantics must select exactly one.
3. Gameplay/runtime member values are ordinarily discovered without AOBs. They come from exact captured declarations, retained object/name identities, bounded live probes, and typed Runtime Semantic Discovery.
4. The Canonical Name Catalog and Offset Manifest contain build-sensitive exact names, fingerprints, and selection intent. They are presentation or consumer intent, not numeric discovery authority.
5. Numerous source-owned bounds and ABI assumptions constrain semantic discovery. These are not stored results, but they are version-sensitive and can make a new target fail closed if its shape falls outside the envelope.
6. Legacy constants, replay fixtures, historical HTML, and text-form version scanning must be inventoried separately so they are not confused with executable production AOB authority.

This taxonomy follows the normative distinction between **Build-Pinned SDK Capture**, **Signature Scanning**, **Pattern Catalog**, **Runtime Semantic Discovery**, **Canonical Name Catalog**, **Offset Manifest**, and **Capture Safety Policy** in [the domain policy](../CONTEXT.md#L8-L91), [its scanning/catalog definitions](../CONTEXT.md#L128-L187), and [its runtime authority rules](../CONTEXT.md#L841-L878).

## 1. Current CLI authority routing

The CLI has no automatic fallback between production authority models.

- Command selection makes `BuildPinned` the default and selects `SemanticDiscovery` only when explicitly requested ([`src/main.rs`](../../src/main.rs#L220-L250)).
- The default branch calls `pinned_sdk::capture_live`, retaining the reviewed build-pinned contract through publication ([`src/main.rs`](../../src/main.rs#L392-L448)).
- The semantic branch requires a Pattern Catalog and rejects a supplied selection manifest for the full semantic route ([`src/main.rs`](../../src/main.rs#L451-L511)). In particular, the production full semantic pipeline does not consume `offset-selections.yaml`; selection remains a detached/TUI concern.
- Startup requires both the canonical-name catalog and the Pattern Catalog at their mandatory paths ([`src/main.rs`](../../src/main.rs#L716-L727)).

This agrees with the normative rule that implicit execution and `run` use Reviewed Build-Pinned SDK Authority, while `run --semantic-discovery` uses Current-Invocation Semantic Authority, with no automatic rescue from one model into the other ([`docs/CONTEXT.md`](../CONTEXT.md#L8-L33)).

## 2. Default Build-Pinned SDK Capture: mixed constants and AOB locators

The default route is not “all static offsets” and is not semantic discovery. It is a complete build identity gate followed by bounded fixed locators and reviewed layouts.

### 2.1 Pinned definition and identity

The source-defined current pinned definition contains:

- PE timestamp `0x6A59CC87`;
- `SizeOfImage` `0x19CE9000`;
- reviewed `.text` name, RVA, size, and SHA-256;
- pinned definition ID and version; and
- three AOB locators for XeDecrypt, GNames, and GObjects.

These facts are declared together near the top of [`src/pinned_sdk.rs`](../../src/pinned_sdk.rs#L21-L37). Capture proceeds only after timestamp, image size, and the reviewed `.text` identity all match; the conjunction is enforced before use of the reviewed recipes ([`src/pinned_sdk.rs`](../../src/pinned_sdk.rs#L312-L345)). A future build therefore requires an intentional pinned-definition update even if some locator bytes happen to remain valid.

### 2.2 Fixed extraction and layout program

The pinned implementation also source-owns the locator extraction offsets and maximum-match counts, the expected GNames root keys, and the fixed reflection setup-site RVA `0x00644CF0` plus its expected program shape. The same block contains reviewed UObject flags, FUObjectItem geometry, GNames chunk/count/key geometry, and the GObjects traversal recipe ([`src/pinned_sdk.rs`](../../src/pinned_sdk.rs#L231-L395)).

The remaining fixed definition includes the UObject/reflection layout and the `BitMix` transforms applied to reviewed fields ([`src/pinned_sdk.rs`](../../src/pinned_sdk.rs#L447-L531)). These numeric facts are legitimate only inside the complete pinned identity/sanity boundary. They must not enter, rank, or rescue semantic discovery.

### 2.3 Classification

The pinned route is therefore **mixed hardcoded + AOB**:

- hardcoded identity and reviewed ABI/layout/decryption recipes;
- three bounded AOBs that locate narrow current-build code/storage sites; and
- live sanity/walk/render checks before transactional publication.

Its AOBs are fixed locators after identity, not Pattern Catalog candidates and not Runtime Semantic Discovery. The domain policy states this distinct narrower use explicitly ([`docs/CONTEXT.md`](../CONTEXT.md#L128-L150)).

## 3. Production semantic route: Pattern Catalog AOBs

### 3.1 Current catalog inventory

The root [`pattern-catalog.yaml`](../../pattern-catalog.yaml#L9-L53) contains nine AOB entries:

| Authorized target | Entries |
|---|---:|
| XeDecrypt | 1 |
| GNames | 1 |
| GObjects | 1 |
| UObjectLayout | 3 |
| ReflectionLayout | 2 |
| GWorld | 1 |
| **Total** | **9** |

The catalog is intentionally narrow. Its module boundary says patterns may enumerate current-invocation candidates but may not directly become authority; the same source also fixes catalog schema and search-bound constants ([`src/pattern_catalog.rs`](../../src/pattern_catalog.rs#L1-L22)). Target kinds and decoder kinds are closed enums rather than arbitrary YAML programs ([`src/pattern_catalog.rs`](../../src/pattern_catalog.rs#L56-L137)).

Catalog loading validates the schema, entries, target/decoder compatibility, IDs, AOB syntax, and configured limits ([`src/pattern_catalog.rs`](../../src/pattern_catalog.rs#L496-L540)). Production decoding evaluates all applicable matches and produces typed candidates for every supported family ([`src/pattern_catalog.rs`](../../src/pattern_catalog.rs#L845-L891)).

### 3.2 Selection semantics

The live pre-GNames and UObject bootstrap paths consume catalog-derived candidates rather than legacy current-build helpers ([`src/live_capture.rs`](../../src/live_capture.rs#L132-L181)). The acceptance chain is:

```text
AOB family
  -> enumerate every bounded match
  -> closed instruction decoder
  -> typed target candidate
  -> canonicalize proven equivalents
  -> bounded live structural/semantic validation
  -> exactly one accepted identity, or fail closed
```

Thus a unique AOB match is useful enumeration evidence, but is not sufficient authority. Match order, a known RVA, catalog order, or similarity to a past build cannot break ambiguity. This is the defining distinction between Signature Scanning and Bootstrap Semantic Discovery in the [current-invocation invariant](../CONTEXT.md#L39-L91) and [Pattern Catalog contract](../CONTEXT.md#L152-L187).

### 3.3 What must be refreshed

A next-version refresh must treat the AOB and its decoder grammar as one contract. Stable bytes can fail because the surrounding instruction shape changed; a decoder can remain syntactically successful yet nominate candidates that no longer satisfy live semantics. Refreshing only the YAML string is incomplete.

## 4. Runtime and non-AOB semantic discovery

### 4.1 GWorld

GWorld uses the catalog only to nominate storage candidates. Acceptance retains the exact `/Script/Engine.World` identity and applies the current Xe decoding/traversal contract before selecting one live World ([`src/gworld.rs`](../../src/gworld.rs#L215-L330)). The selected absolute UWorld pointer is ephemeral validation state; the detached result is the admissible storage-relative recipe/evidence.

### 4.2 Ownership and gameplay paths

The runtime-offset module derives the actor path from exact SDK declarations and live retained identities rather than from gameplay AOBs ([`src/runtime_offsets.rs`](../../src/runtime_offsets.rs#L277-L900)). Later ownership discovery uses exact names and bounded gap scans ([`src/runtime_offsets.rs`](../../src/runtime_offsets.rs#L3246-L3509)), while candidate nomination for other members comes from an exact declaration or an SDK-gap search ([`src/runtime_offsets.rs`](../../src/runtime_offsets.rs#L3821-L3910)).

`LiveCapture` still contains source-owned semantic member specifications for:

- `PlayerController::AcknowledgedPawn`;
- `Controller::Pawn`;
- `PlayerController::PlayerCameraManager`; and
- Actor `RootComponent`.

Those specifications describe semantic roles and exact declaration/search intent, not accepted numeric offsets ([`src/live_capture.rs`](../../src/live_capture.rs#L631-L804)). The production implementation does not add ordinary gameplay AOBs for these paths.

### 4.3 Consequence

Runtime numeric gameplay offsets are **derived values**, not production constants. The hardcoded/version-sensitive inputs are exact names, role specifications, admissible pointer recipes, probe bounds, and ABI hypotheses. A next-version refresh should update those inputs only when new live evidence requires it; it must not copy observed numeric results into source or the Offset Manifest.

## 5. Hardcoded selector and presentation configuration

### 5.1 Canonical Name Catalog

The root [`canonical-name-catalog.toml`](../../canonical-name-catalog.toml#L5-L61) currently contains two build scopes and two exact alias fingerprints. The fingerprints include numeric offset/flag predicates, so they are build-sensitive even though they are presentation-only.

The canonical-name module loads the required catalog, requires a compatible build scope, and resolves exact structural matches ([`src/canonical_names.rs`](../../src/canonical_names.rs#L172-L212)). It cannot generate, rank, validate, or repair discovery. That separation is the normative Canonical Name Catalog contract ([`docs/CONTEXT.md`](../CONTEXT.md#L504-L533)).

### 5.2 Offset Manifest / selection file

The current [`offset-selections.yaml`](../../offset-selections.yaml) contains 106 reflection selection entries. Its exact owner/property selector paths contain 54 hashed components. The file also names four runtime targets—`local_pawn`, `camera_manager`, `root_component`, and `component_transform`—and arranges requested outputs into consumer layout groups ([`offset-selections.yaml`](../../offset-selections.yaml#L3), [`offset-selections.yaml`](../../offset-selections.yaml#L1076)).

The manifest asks for semantic results but does **not** store the resulting numeric offsets. Its stable aliases, exact/hashed declaration selectors, runtime target names, compatibility setting, and layout are consumer intent. The full semantic CLI route expressly rejects a selection manifest ([`src/main.rs`](../../src/main.rs#L451-L459)); it is not a hidden input to the fixed production Core Offset Catalog.

## 6. Hardcoded discovery envelopes and ABI assumptions

These constants do not supply accepted values, but they bound what production can discover. They are version-sensitive because a valid new layout outside the envelope produces missing/unsupported results.

### 6.1 Bootstrap discovery

- The module begins with shared bounds and a legacy TslGame profile containing current-build constants ([`src/bootstrap_discovery.rs`](../../src/bootstrap_discovery.rs#L91-L124)). The legacy profile is classified separately in section 7.
- Production GNames probing scans root-member offsets from `0` through `0x100`, evaluates count-field offsets, and permits 4- or 8-byte count widths ([`src/bootstrap_discovery.rs`](../../src/bootstrap_discovery.rs#L2279-L2562)).
- GObjects count-target discovery searches within `±0x100` of the nominated relationship ([`src/bootstrap_discovery.rs`](../../src/bootstrap_discovery.rs#L2675-L2727)).
- Plain FUObjectItem/UObject probing assumes item strides from `0x8` through `0x40` and searches core UObject evidence in the first `0x40` bytes ([`src/bootstrap_discovery.rs`](../../src/bootstrap_discovery.rs#L3191-L3509)).
- Catalog-assisted UObject discovery uses a fixed `0x180` code window around relevant sites ([`src/bootstrap_discovery.rs`](../../src/bootstrap_discovery.rs#L3815-L3852)).

### 6.2 Reflection and names ABI

- Reflection discovery fixes a maximum member offset of `0x400`, search windows, and the `CPF_PARM` / `FUNC_NATIVE` flag assumptions ([`src/reflection_layout.rs`](../../src/reflection_layout.rs#L20-L27)). Additional function-flag selection logic contains further exact flag relationships and validation hypotheses ([`src/reflection_layout.rs`](../../src/reflection_layout.rs#L2031-L2070)).
- GNames walking assumes an entry header/payload relationship at `+0x10` and validates payloads under that geometry ([`src/names.rs`](../../src/names.rs#L690-L759)). Chunk table entries are pointer-sized ([`src/names.rs`](../../src/names.rs#L876-L884)).

### 6.3 Runtime paths and arrays

- Runtime discovery has source-owned policy bounds near the module boundary ([`src/runtime_offsets.rs`](../../src/runtime_offsets.rs#L15-L28)).
- Runtime pointer hypotheses are closed to Raw and the current Xe pointer-recipe families ([`src/runtime_offsets.rs`](../../src/runtime_offsets.rs#L200-L233)). A new encoding family requires a reviewed implementation and tests; it cannot be inferred as an arbitrary transform.
- Array discovery performs a bounded search over candidate TArray geometry ([`src/runtime_offsets.rs`](../../src/runtime_offsets.rs#L5054-L5521)). The Actor GC tail specifically assumes the conventional `data/count/capacity` prefix at `+0`, `+8`, and `+12` and searches a `0x40` tail window.

### 6.4 Capture safety policy

Capture safety limits—registry cardinality, payload/read bounds, link depth, batching, and sampling—are source-owned policy rather than engine layout ([`src/capture_profile.rs`](../../src/capture_profile.rs#L16-L40), [`src/capture_profile.rs`](../../src/capture_profile.rs#L105-L126)). They are usually lower version-refresh risk, but become relevant when a legitimate target exceeds a configured limit.

## 7. Legacy, test, fixture, and research-only values

These surfaces are important audit inputs but are not production authority for the catalog-based `LiveCapture` route.

### 7.1 Legacy engine/bootstrap definitions

The `engine` module identifies its static definitions as historical/replay oracles rather than current production discovery authority ([`src/engine.rs`](../../src/engine.rs#L1-L16)). `EngineDefinition` and `current_engine` are compiled only for tests ([`src/engine.rs`](../../src/engine.rs#L368-L380)). `verified_tsl_uobject_layout` remains available to the legacy bootstrap helper ([`src/engine.rs`](../../src/engine.rs#L463-L531)), not to the catalog-only production path.

`bootstrap_discovery.rs` retains current-build legacy constants and helper functions such as `verified_tsl_gnames_recipe`, `verified_tsl_gobjects_recipe`, and `verified_tsl_uobject_tuple` ([`src/bootstrap_discovery.rs`](../../src/bootstrap_discovery.rs#L2104-L2145), [`src/bootstrap_discovery.rs`](../../src/bootstrap_discovery.rs#L2734-L2805), [`src/bootstrap_discovery.rs`](../../src/bootstrap_discovery.rs#L3539-L3784)). Call-site inspection confines them to legacy discovery functions; `LiveCapture` instead calls the catalog-only entry points cited in section 3.

The older bootstrap module has legacy XeDecrypt/GObjects AOB constants near its boundary. Its GWorld constant is test-only ([`src/bootstrap.rs`](../../src/bootstrap.rs#L20-L40)). These are not additional production semantic Pattern Catalog entries.

### 7.2 Pattern-catalog initialization seeds

`src/pattern_catalog.rs` contains a root research seed that duplicates three patterns used by the `pattern-catalog init` workflow ([`src/pattern_catalog.rs`](../../src/pattern_catalog.rs#L25-L53)). This is a duplication surface: a refresh workflow must compare generated/seeded content with the canonical root YAML and fail if the duplicated definitions disagree.

### 7.3 Frozen replay evidence and reference material

Pinned and reflection replay fixtures preserve current-build instruction bytes and corruption cases, for example [`current_gnames_accessor.hex`](../../tests/fixtures/pinned_sdk/current_gnames_accessor.hex#L1), [`current_gobjects_consumer.hex`](../../tests/fixtures/pinned_sdk/current_gobjects_consumer.hex#L1), [`current_build_20260724_setup_offset.hex`](../../tests/fixtures/reflection_layout/current_build_20260724_setup_offset.hex#L1), and [`current_build_20260727_function_flags.hex`](../../tests/fixtures/reflection_layout/current_build_20260727_function_flags.hex#L1). They are frozen test evidence and post-discovery oracles, not fallback inputs.

[Full Offset Tree HTML](../../Full%20Offset%20Tree_%5Bunknowncheats.me%5D_.html#L1) is research/reference material. It is not compiled or consumed as executable production discovery authority.

The normative policy permits known RVAs, layouts, transforms, signatures, and reference-project values only as post-discovery test/debug oracles; they may not generate, rank, or select a production value ([`docs/CONTEXT.md`](../CONTEXT.md#L965-L987)).

## 8. Text scanning that is not AOB scanning

Game-version detection separately scans `.rdata` for textual version candidates with a slash-separated, four-segment `YYYY/MM/.../...`-like format ([`src/game_version.rs`](../../src/game_version.rs#L5-L10), [`src/game_version.rs`](../../src/game_version.rs#L15-L177)). This is bounded text parsing over a data section, not wildcard byte-pattern/AOB scanning and not offset discovery. It should be counted in a broad “scanning” inventory, but not in the nine-entry Pattern Catalog tally.

## 9. Next-version risk ranking

| Risk | Surface | Why it matters on a new TslGame build |
|---|---|---|
| **Critical** | Pinned definition | Default capture necessarily rejects a changed timestamp/image/code identity; its fixed locators, layouts, and transforms must be intentionally re-reviewed. |
| **Critical** | Nine Pattern Catalog AOBs and closed decoder grammars | Compiler/code-shape changes can produce zero matches, new ambiguity, or unsupported instruction forms even when the semantic target still exists. |
| **High** | Canonical build scopes and exact alias fingerprints | A new build scope is required, and offset/flag/name fingerprints may change. Failure blocks required presentation/publication but must never influence discovery. |
| **High** | Semantic probe envelopes and ABI assumptions | New count widths, strides, offsets, pointer encodings, array geometry, flags, or code-window distances can fall outside the accepted search space and fail closed. |
| **Medium** | Offset selectors and hashed owner/property names | Reflected spelling and composition can change. These affect detached selection intent, not the fixed full semantic pipeline or stored numeric results. |
| **Lower** | Capture Safety Policy | Usually build-independent resource protection; refresh only when valid target size/depth exceeds a limit, with resource/failure-path evidence. |

The key negative finding is equally important: production does not contain a catalog of ordinary numeric gameplay offsets to “update.” Those values are derived per invocation. Refresh work belongs at identity, locator/decoder, semantic-envelope, exact-name/selector, and evidence/test surfaces.

## 10. Implication for a future TslGame version-refresh skill

The existing [`refresh-pattern-catalog` skill](../../.agents/skills/refresh-pattern-catalog/SKILL.md#L1-L22) is deliberately pattern-family focused. It covers one of XeDecrypt, GNames, GObjects, UObjectLayout, ReflectionLayout, or GWorld; it guides static/live AOB research, decoder validation, catalog publication, replay tests, and evidence ([publication and verification steps](../../.agents/skills/refresh-pattern-catalog/SKILL.md#L65-L91)). That is necessary but not sufficient for a whole game-version refresh.

A broader `refresh-tslgame-version` skill should orchestrate the existing pattern skill while also owning identity, pinned recipes, semantic envelopes, presentation catalogs, selection intent, fixtures, tests, and research evidence.

### Staged checklist

#### Stage 0 — Freeze scope and authority

- Record the dirty/clean worktree state, target PE timestamp, `SizeOfImage`, reviewed `.text` identity, game-version text, and capture date.
- State whether the task refreshes Reviewed Build-Pinned SDK Authority, Current-Invocation Semantic Authority, or both.
- Refuse any automatic fallback or copying of pinned facts into semantic discovery.

#### Stage 1 — Generate a complete version-sensitive inventory

- Inventory the pinned definition, all executable AOB/pattern constants, Pattern Catalog entries, decoder kinds, semantic bounds, pointer recipes, canonical scopes/fingerprints, manifest selectors, fixtures, and research/reference files.
- Classify every item as production pinned, production semantic policy, presentation/intent, safety policy, legacy/test oracle, or research-only.
- Build a duplication map across root YAML, initialization seeds, legacy constants, pinned locators, fixtures, and documentation examples.
- **Fail immediately if any surface declared as a duplicate disagrees with its canonical pattern definition.** Intentional authority-specific differences must be named and documented as distinct definitions, not silently accepted as drift.

#### Stage 2 — Refresh Reviewed Build-Pinned SDK Authority

- Establish the complete new identity before changing locators or layout values.
- Re-derive and review the three bounded locators, extraction offsets/cardinality limits, GNames/GObjects recipes, UObject/reflection layout, transforms, flags, and sanity samples.
- Update the definition ID/version and frozen replay fixtures as one change set.
- Prove identity mismatch performs no registry reads and a locator/layout/sanity failure leaves prior artifacts unchanged.

#### Stage 3 — Refresh the semantic Pattern Catalog

- Run the existing pattern-refresh workflow once per affected family.
- For each AOB, record wildcard rationale, exact static/live match counts, every decoded target, rejected alternatives, and exactly-one live semantic closure.
- Add a new closed decoder kind only when a reviewed instruction grammar is genuinely new; never embed raw extraction scripts or accepted offsets in YAML.
- Verify all matches are decoded and equivalent aliases are canonicalized before live selection.

#### Stage 4 — Revalidate non-AOB semantic envelopes

- Exercise GNames root/count widths, GObjects count relation, FUObjectItem stride, early UObject layout, reflection members/flags, pointer recipes, array geometry, code windows, and tail/gap scan bounds against the new build.
- Widen or add an ABI adapter only from positive and negative fixtures. Do not widen until “something matches.”
- Prove ordinary gameplay paths still derive from exact declarations/live identities and have not gained unreviewed AOB or numeric fallback inputs.

#### Stage 5 — Refresh presentation and selection inputs

- Add/replace the Canonical Name Catalog build scope and re-prove each exact alias fingerprint. Keep all numeric predicates presentation-only.
- Audit all reflection selectors, especially hashed owner/property components, against the new SDK declaration identities.
- Preserve runtime targets, compatibility intent, and Selected Offset Layout losslessly. Never write resolved numeric offsets back to the manifest.
- Reassert that the full semantic route rejects a supplied selection manifest.

#### Stage 6 — Refresh fixtures, tests, and evidence

- Update pinned, catalog-contract, instruction-decoder, ambiguity, relocation, reflection-layout, and live-capture replay fixtures.
- Preserve old-build fixtures when they are useful historical oracles; label them by build and prevent production imports.
- Update research notes with accepted and rejected candidates, tool observations, provenance, and verification gaps.
- Keep the Full Offset Tree and other external references diagnostic only.

#### Stage 7 — Run integrity gates

- Check the pinned identity conjunction, exactly-once GNames/GObjects walks, catalog schema, all-match decoding, ambiguity behavior, and transactional publication.
- Test zero-match, unsupported decoder, unreadable target, multiple viable identities, and stale/mismatched canonical scope outcomes.
- Check generated constant/provenance bijection and confirm runtime numeric gameplay offsets follow relocation without source/config oracle changes.
- Compare every duplicated pattern surface again after formatting/generation; disagreement is a hard failure.
- Run focused tests, then the full suite, then update the repository knowledge graph only after the version-refresh change set is complete.

#### Stage 8 — Publish a refresh report

- Report every changed identity, pattern, decoder grammar, semantic envelope, canonical fingerprint, selector, fixture, and test.
- Report unchanged-but-revalidated surfaces explicitly.
- List unavailable live/static verification as blockers rather than substituting historical values.
- State which authority model(s) the completed evidence authorizes and which remain unsupported.

## Final audit position

For the current 2026-07-28 dirty worktree, the default route is intentionally and critically build-pinned; the explicit semantic route is pattern-assisted only at its narrow bootstrap/GWorld boundary; ordinary runtime gameplay values remain live-derived. A reliable next-version procedure must therefore refresh more than signatures. It must treat identity, pinned recipes, Pattern Catalog AOBs and decoder grammars, semantic probe envelopes, canonical presentation, selection intent, replay evidence, and duplication integrity as one staged, fail-closed version-refresh program.
