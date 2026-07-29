---
status: accepted
---

# Persist the Selected Offset Layout separately from provenance

> Superseded in part by ADR 0026: Core and Core Supporting identities now
> participate in the same physical combined layout. ADR 0027 advances the
> manifest to schema 9 for External Consumer Coverage intent. ADR 0029
> separates stable layout identity from emitted output name and enabled state.

The caller-selected generator currently renders one globally name-sorted item
list, while consumer files such as an `address.rs` are arranged by explicit
consumer concerns. The Offset Manifest will therefore carry a Selected Offset
Layout: ordered named groups containing ordered generated-symbol keys. Layout
is presentation intent only; it never produces, ranks, validates, or changes an
offset, and it is never inferred from an SDK owner, value, Offset Source, or
provenance kind.

The versioned manifest and Selected Offset Catalog provenance advance together
to schema 6. Every planned selected-catalog symbol belongs to exactly one group,
aliases and recipes share the existing unique symbol namespace, and generated
items follow group order and then item order. A selected target whose item is
unavailable keeps its layout position as an unavailable TUI placeholder but is
not emitted as a stale value. Unassigned, duplicated, unknown, or orphaned
layout keys permit save-only work but block generation. Schema-5 manifests can
be opened only in an explicit interactive migration review that places their
symbols in an Unassigned work queue; noninteractive generation does not invent
a layout or rewrite the manifest silently.

Generated selected Rust remains a flat consumer API. Support types stay before
the value sections; each group renders as a comment heading separated by a
blank line, and every emitted alias or recipe has a deterministic human-readable
Offset Source comment derived from its typed authority. The companion
provenance retains the ordered layout and complete typed evidence. The original
separate-artifact rule below is historical; ADR 0026 replaces it with one
physical combined artifact while preserving distinct typed authority sections
and prohibiting copied External Behavioral Reference values.

`DecryptNameIndex` and `DecryptNameNumber` are always-planned selected-catalog
items in the initial `Name Decoders` group. They are emitted as executable Rust
functions, not numeric constants, only when the detached SDK snapshot contains
unique, complete `UObjectLayout` bootstrap evidence for the corresponding
32-bit decoder programs. Their input roles, input offsets, bit-mix programs,
and semantic evidence remain typed in companion provenance; layout never
manufactures or edits any of them.

The TUI separates persistent layout order from temporary view sorting. Its
Layout view defaults to generated order and may preview sorts by name, value,
source, or status without changing the manifest; applying one preview to the
selected Layout Group is an explicit edit. Returning to layout order exposes
the persisted result. SDK Browser, Layout, and Details surfaces retain
independent vertical viewport state. The focused or mouse-hovered surface
supports Up/Down, Page Up/Page Down, Home/End, and mouse wheel navigation. Long
exact paths and runtime recipes wrap and scroll in the Details surface instead
of introducing horizontal scrolling. ADR 0025 supersedes this final viewport
choice while retaining the independent-pane requirement.

Changing an item's Layout Group is deliberate destination selection rather
than repeated mutation. From an item, `m` opens a filterable group picker in
manifest order, includes the reserved `Unassigned` group, and preselects the
current group. Enter atomically appends the item to the chosen group, selecting
the current group is a no-op, and Escape cancels without dirtying the manifest.
After a successful move the destination is expanded, and the same item remains
selected and visible there.

Manual layout sorting uses a grab-and-drop interaction that works without
terminal-specific modifier keys. Space grabs the selected group or item;
Up/Down and Home/End move it within its valid scope; Enter or Space commits;
Escape restores the pre-grab order. Named groups move only among named groups
before the fixed `Unassigned` work queue, and items move only inside their
current group; cross-group movement uses the destination picker. Selection is
tracked by stable group name or item key across reassignment, movement,
collapse, and applied sorts rather than by a transient visible row index.

The grouped Layout surface contains only planned or emitted selected-catalog
symbols. Runtime-target and compatibility controls, plus read-only bootstrap
and runtime evidence, remain in separate views and never become layout groups.
The SDK Browser may preview order by declaration path, name, numeric offset, or
type; those browser sorts never affect generated output.

The SDK Browser is an SDK Declaration Tree rather than a flattened property
list. Package nodes contain class/struct aggregate nodes. Each aggregate shows
its reflection metaclass separately, then exposes typed relationship rows for
its exact immediate `extends` relation and every captured `implements`
relation. Enter on a relationship navigates to that exact aggregate identity.
Declarations are grouped into `Declared here` and collapsible `Inherited from
<exact owner>` sections, one per ancestor with inheritance distance and the
ancestor chain available in Details. Only inline-aggregate property rows can
open a composed offset breadcrumb.

The SDK index stores relationship endpoints as exact package/kind/name
identities; a display-oriented C++ super name is insufficient and is never
resolved by choosing the first same-named aggregate. `overrides` is shown only
for a function relation directly supported by captured evidence. The browser
does not use a generic `polymorphic` badge, infer interface implementation, or
infer an override from equal names. Missing, ambiguous, or cyclic relationship
evidence is visible and does not silently flatten into inherited declarations.

Packages and aggregates are collapsed initially, and search exposes matching
ancestor and relationship paths. Browser sorts reorder siblings within their
declaration section without changing package, aggregate, or inheritance
hierarchy; consumer-authored manual order exists only in the Selected Offset
Layout. Tree expansion, relationship navigation, sort state, and viewport are
transient TUI state and never enter the Offset Manifest.

Layout behavior lives behind one pure in-process module interface. Given the
manifest layout and the planned or emitted selected-catalog items, that module
returns either a review projection or a validated grouped catalog. It owns
migration staging, assignment validation, reconciliation, and final ordering;
the TUI, resolver, Rust renderer, and provenance serializer do not each
reinterpret raw layout fields.

## Considered options

- Deriving groups from declaring owner or provenance was rejected because
  discovery identity does not encode consumer intent.
- Cycling an item through groups on each key press was rejected because it
  mutates before the destination is known, scales poorly, and cannot offer a
  clean cancel path.
- Keeping global lexicographic output or letting a transient TUI sort silently
  control generation was rejected because neither preserves a reviewable
  address-style layout.
- A bare `inherited` or `polymorphic` flag was rejected because it loses the
  exact ancestor, relation kind, and evidence boundary and can misstate
  interface or override behavior.
- Merging the fixed Core Offset Catalog into selected output was rejected
  because it would blur the separate authority and publication contracts in
  ADRs 0016 and 0017.

## Consequences

Changing layout becomes a reviewable manifest edit without changing offset
authority. The schema break is explicit, existing manifests require one layout
review, and generated Rust/provenance remain deterministic and transactional.
The SDK index must also advance when exact aggregate relationships are added;
an older display-name-only super link cannot be promoted into exact inheritance
or interface evidence and requires a new capture.
