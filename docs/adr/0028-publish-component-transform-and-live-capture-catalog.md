---
status: accepted
date: 2026-07-28
---

# Publish Component Transform and a live-runtime capture catalog

## Context

The component-transform detector already derives two native offsets from
retained live Actor samples: the Scene Component `ComponentToWorld` transform
field and the translation member inside that transform. The eager
`LiveRuntimeCapture` path did not request or invoke the detector, so neither
discovery could enter the enriched SDK index or selected publication.

The external coverage contract also contains `TRAJECTORY_GRAVITY_Z`. The
current SDK has an exact reflected `GravityScale` field at the historical
numeric value, but its exact owner is the unrelated TslGame AnimInstance class
`*2a398b1137`. Numeric equality cannot turn that field into trajectory
authority. Operators nevertheless need both facts visible together for later
research. They also need a machine-readable inventory showing which target
families and discoveries were actually attempted by eager live capture.

## Decision

Offset Manifest schema 10 adds the dependency-closed **Component Transform**
runtime target. It depends on Actor List, runs the existing component-transform
detector once over retained Actor samples, and owns the
`ComponentToWorld` and `RootComponentTranslation` discoveries. A failed Actor
List prerequisite produces typed unsupported records for both discoveries.

An accepted Component Transform target publishes one complete recipe plus:

- `COMPONENT_TO_WORLD`, authorized by the Scene Component to transform edge;
- `ACTOR_ROOT_COMPONENT_POSITION`, authorized by the checked sum of the
  transform-field and translation-member edges.

The second alias is deterministic runtime-path composition. Its provenance
retains both edge indices and validation recomputes the sum. Neither alias is a
fabricated reflected SDK property.

External Consumer Coverage version 2 maps those two symbols to Runtime
Semantic Discovery. It adds a typed `suspicious_candidate` mapping for
`TRAJECTORY_GRAVITY_Z`, pointing at the separately selected exact reflected
item `GRAVITY_SCALE`. Suspicious classification is presentation and diagnostic
metadata only: `GRAVITY_SCALE` emits with its own GObjects Reflection authority,
while `TRAJECTORY_GRAVITY_Z` remains unavailable and emits no constant. A
unique future trajectory discovery makes the suspicious mapping stale and
fails closed until reviewed.

The selected Discovery Report advances to schema 5 and contains
`live_runtime_capture_catalog`. Its `eager_targets` list exactly matches the
capture request. Every entry records the target outcome, whether the target is
included in dependency-closed publication, and the status of each required
runtime discovery. Catalog validation cross-checks target identities,
discovery ownership, repeated discovery statuses, target outcomes, and the
publication request.

SDK index schema 17 records the expanded closed runtime-target set; schema 16
remains readable for pinned exact-reflection workflows but cannot satisfy the
new eager semantic-capture contract. Combined selected provenance advances to
schema 11 because runtime composition authority and coverage mappings are part
of its wire contract.
All four selected artifacts remain one transaction. Existing artifacts must be
regenerated from a new matching live capture; old output is never relabeled or
backfilled from historical numbers.

This decision supersedes ADR 0027 only for Component To World and Actor Root
Component Position, which are no longer intentionally unresolved. Bone Array
and Component Velocity remain unresolved. Trajectory Gravity remains without
runtime authority but is now represented by the suspicious-candidate outcome.

## Consequences

- Eager capture attempts component-transform discovery once per live capture.
- Selected Rust exposes component world transform and root position only after
  the complete target recipe is uniquely accepted.
- The `Suspicious` layout group can show the exact `GRAVITY_SCALE` field beside
  the non-emitted trajectory placeholder without conflating their semantics.
- JSON consumers can distinguish live-captured target families from deferred
  discoveries without inferring behavior from source code.
- A fresh live capture is required before checked-in output can adopt the new
  schemas and component values.

## Verification

Tests cover eager request closure, detector invocation through
`LiveRuntimeCapture`, typed target recipe construction, both runtime aliases,
composition tamper rejection, the exact GravityScale reflection path,
suspicious non-emission, complete 44-symbol coverage, live-capture JSON catalog
round-trip validation, generated Rust/C++ compilation, and transactional
rollback.

## Rejected alternatives

- Treating `GravityScale` as `TrajectoryGravityZ` was rejected because their
  owners and semantics differ.
- Publishing only the final composed root-position number was rejected because
  it would erase the two-edge runtime recipe.
- Maintaining a separate hand-edited live-capture JSON file was rejected
  because it could drift from the verified capture request and outcomes.
