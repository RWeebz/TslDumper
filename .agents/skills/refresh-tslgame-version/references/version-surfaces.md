# TslGame version-sensitive surfaces

Use this map to inventory a whole-build refresh. Treat `docs/CONTEXT.md` and its
ADRs as normative when a path or category changes.

## Authority routing

| Surface | Primary files | Refresh concern |
| --- | --- | --- |
| CLI route separation | `src/main.rs` | Default pinned route and explicit semantic route must not rescue one another. |
| Build-pinned definition | `src/pinned_sdk.rs` | Complete PE/code identity, three locators, extraction programs, layouts, transforms, flags, and sanity checks. |
| Semantic Pattern Catalog | `pattern-catalog.yaml`, `src/pattern_catalog.rs` | AOBs enumerate typed candidates; closed decoders and live semantics establish authority. |
| Live capture orchestration | `src/live_capture.rs` | Catalog-only bootstrap entry points, retained walks, transactional publication. |
| Runtime publication | `src/runtime_publication.rs` | Evidence completeness, provenance, and no partial publication. |
| Native runtime members and mirrors | `src/runtime_offsets.rs`, `src/runtime_publication.rs`, `src/selected_publication.rs` | Bounded reflected-gap/tail discovery, typed recipes, independent downstream closure, and reflected-primary versus compatibility-mirror publication. |
| Refresh capture handoff | `.agents/skills/refresh-tslgame-version/scripts/run_refresh_capture.ps1` | Keeps pinned/semantic CLI contracts separate, records elevation state, and validates route-specific artifacts. |
| Surface inventory/diff | `.agents/skills/refresh-tslgame-version/scripts/snapshot_version_surfaces.py`, `compare_version_surfaces.py` | Deterministic before/after accounting for version-sensitive changes. |

## Pattern families

| Family | Catalog target | Owning validation surfaces |
| --- | --- | --- |
| XeDecrypt | `xe_decrypt` | `src/pattern_catalog.rs`, `src/bootstrap_discovery.rs`, decrypt routine handling |
| GNames | `g_names` | `src/bootstrap_discovery.rs`, `src/names.rs` |
| GObjects | `g_objects` | `src/bootstrap_discovery.rs`, object walk/snapshot code |
| UObjectLayout | `u_object_layout` | `src/bootstrap_discovery.rs`, `src/engine.rs` historical oracles |
| ReflectionLayout | `reflection_layout` | `src/reflection_layout.rs`, reflection replay fixtures |
| GWorld | `g_world` | `src/gworld.rs`, ownership/runtime traversal |

Read and follow `.agents/skills/refresh-pattern-catalog/SKILL.md` plus its family
checklist for each family. The root catalog currently has multiple entries for
some families; inventory entries rather than assuming the old count remains
correct.

## Layout traps that fail quietly

These are the reflection-layout mistakes that produce a *plausible* capture
rather than an error, so nothing tells you they happened. Check each one
explicitly on a new build.

**Do not assume the previous build's ABI generation.** This engine has now moved
in both directions: 2609.1.1.65 used FField-backed reflection with a
`TArray<FField*>`, and 0x6AA24AEC reverted to UObject-backed `UProperty` on the
`UField::Next` chain. Decide which one you are on before trusting any offset:
if the property objects appear in GObjects with class names like
`EnumProperty`/`StructProperty`, they are UObjects and `ChildProperties` is the
same list as `Children`.

**Do not assume stock UE field order.** 0x6AA24AEC uses the classic 0x28 UObject
layout but with **Outer and Class swapped** relative to stock. Distinguish them
by nullability, not by position: `ClassPrivate` is never null, `OuterPrivate` is
null for exactly the top-level packages (~4.5% of objects). Confirm with the
`Class(Class(x))` fixpoint.

**`uproperty_type_data` is the expensive one to get wrong.** The
PropertyLink/NextRef chains sit at lower offsets and hold *pointers to sibling
properties*, so a wrong choice still dereferences to something that looks like a
property and produces no error at all. On 0x6AA24AEC picking `+0x50` instead of
`+0x88` silently dropped 20,530 properties; correcting it took omissions to 307.
Validate by requiring a `StructProperty` to resolve to a `ScriptStruct`, an
`ArrayProperty` to an inner property, and an `ObjectProperty` to a `Class` —
check all three, because the wrong offset satisfies none of them.

**Watch `reflection_omissions` as a signal, not a statistic.** A four-figure
omission count on a build whose capture otherwise succeeds is a layout bug, not
noise. Diff it against the previous refresh before promoting anything.

**Property offsets may not be a field at all.** If no candidate dword in the
property object looks like a plausible offset, the build is using an
address-selected cipher; see `decoder-recovery-gf2.md` for how to get ground
truth cheaply, and `PropertyOffsetEncoding` for the representations already
modelled.

## Non-AOB discovery envelopes

Audit these as admissibility rules, not as accepted numeric results:

- `src/bootstrap_discovery.rs`: Xe routine bounds, GNames root/count/chunk
  geometry, GObjects count proximity, FUObjectItem stride, early UObject window,
  and catalog instruction windows.
- `src/reflection_layout.rs`: member/search windows, SetupOffset grammar,
  property/function flags, and program-step limits.
- `src/names.rs`: name-entry header/payload geometry and chunk pointer slots.
- `src/runtime_offsets.rs`: exact aggregate bounds and reflected occupied
  intervals, their aligned SDK-gap/tail complement, pointer recipe families,
  TArray geometry, sample limits, ownership/member role specs, and independent
  native-edge closure.
- `src/runtime_publication.rs` and `src/selected_publication.rs`: typed
  primary/mirror classification, candidate accounting, lifecycle evidence, and
  no partial or ambiguous publication.
- `src/live_capture.rs`: exact semantic member roles and capture-stage closure.
- `src/capture_profile.rs`: registry counts, payload/read bounds, link depth,
  batching, and sampling policy.

When a new build falls outside one envelope, require evidence for the new ABI
shape and tests that reject neighboring false shapes.

## Presentation and consumer intent

- `canonical-name-catalog.toml` and `src/canonical_names.rs`: exact build scopes
  and structural fingerprints. These may contain numeric predicates but cannot
  influence discovery.
- `offset-selections.yaml`: exact/hashed declaration selectors, runtime targets,
  compatibility, aliases, and selected layout. It must not store resolved
  numeric offsets.
- Generated selected-offset/provenance outputs and user-scoped external
  consumers: audit reflected-primary versus compatibility coordinates and
  record lifecycle coverage. Treat them as confirmation or publication outputs,
  never as discovery, ranking, or tie-breaking inputs.
- `src/sdk_dump.rs`: Unreal property-class to emitted C++ vocabulary. Revalidate
  when the reflection ABI or property classes change.

## Duplicates, fixtures, and historical oracles

Compare rather than blindly synchronize:

- Root `pattern-catalog.yaml` versus research-init seeds and catalog test
  constants in `src/pattern_catalog.rs`.
- Pinned AOB constants in `src/pinned_sdk.rs` versus semantically related catalog
  entries. Differences may be intentional because their authority contracts
  differ; document them.
- Legacy constants in `src/bootstrap.rs`, `src/bootstrap_discovery.rs`, and
  `src/engine.rs`. Confirm production does not begin consuming them.
- `tests/fixtures/pinned_sdk/` and `tests/fixtures/reflection_layout/`.
- Build-scoped notes under `docs/research/` and external reference artifacts.

Known RVAs, old offsets, generated dumps, and historical fixtures may validate a
new result after independent discovery. They must never generate, rank, or break
a tie between production candidates.

## Route-specific artifact expectations

The semantic route owns generated offsets and runtime discovery evidence. The
default pinned route owns reviewed exact-build SDK publication and intentionally
does not generate offsets. Compare only their shared SDK/build surfaces; do not
treat route-specific artifact differences as drift.
