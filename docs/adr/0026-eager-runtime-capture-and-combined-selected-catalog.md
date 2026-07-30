---
status: accepted
date: 2026-07-28
implementation: pending
---

# Capture runtime eagerly before detached selection and publish one combined selected catalog

> ADR 0031 supersedes this decision only for the interactive route's initial
> attachment lifetime and TUI-observed bounded reattachment. Headless eager
> capture, complete all-target accounting, Runtime Publication Selection, and
> the combined transactional publication contract remain in force.

## Context

The semantic selector workflow currently emits the SDK, detaches, asks the TUI
which Runtime Discovery Targets to run, reattaches, and publishes only the
caller-selected catalog. The current capture proves that all five Core Offset
Catalog facts are accepted in `sdk-index.json`, but the interactive branch emits
`selected-offsets.rs` without them and does not emit the fixed `offsets.rs`
pair. The second attachment also repeats module capture and XeDecrypt setup
after an arbitrarily long TUI pause, even though no registry walk is repeated.

The desired consumer contract is one physical `selected-offsets.rs` containing
the complete fixed Core recipes, required compatibility projections, and the
caller-selected aliases and runtime recipes. Core and supporting items must look
like ordinary layout items while remaining non-deletable and non-renamable.

This ADR records the implemented production architecture and schema migration.

## Decision

### One live attachment with a durable SDK checkpoint

Current-Invocation Semantic Authority uses one live attachment:

```text
attach A
  -> Bootstrap Semantic Discovery
  -> one complete GNames Walk
  -> one complete GObjects Walk
  -> reflection declaration capture
  -> verify, publish, and reload the base SDK index
  -> discover GWorld
  -> attempt every supported Runtime Discovery Target once
  -> verify and publish the enriched SDK index
detach A
  -> open the TUI over detached accepted evidence and typed omissions
  -> save publication intent
  -> publish the combined selected artifact bundle
```

The durable SDK checkpoint remains before GWorld and World-rooted work. A
GWorld or optional detector failure therefore cannot discard a valid SDK. The
same attachment may cross that durable checkpoint because attachment lifetime
is not authority: the verified JSON boundary, capture provenance, module
identity, and deep-module interfaces enforce the phase ordering.

There is no process attachment while the TUI is open. The TUI never directs an
individual memory read. Because runtime work finishes before detachment, there
is no retained live-address handoff, numeric-PID reuse gap, or TUI-time stale
Object Snapshot between runtime phases.

### Eager runtime outcomes and detached publication selection

Attachment A attempts every runtime target supported by the current capture
capabilities. GWorld remains the required root dependency. If GWorld is
unresolved, dependent detectors receive typed blocked outcomes without running.
Other targets run once in dependency order and produce either one accepted
typed recipe or a typed `missing`, `ambiguous`, `unsupported`, or `read_failed`
outcome.

The old TUI-authored **Runtime Discovery Request** is replaced in this workflow
by **Runtime Publication Selection**: detached intent choosing which already
captured results enter the consumer artifact. The enriched SDK index records
the complete attempted-target set and every outcome. The manifest records only
publication/layout intent; it never stores a resolved value or live address.

Unavailable targets remain visible and retain their requested layout position
for future captures. They do not emit an authority-bearing Rust symbol. Their
typed omission remains in provenance and the Discovery Report. An optional
target failure does not suppress accepted selected items.

### Combined physical artifact with preserved authority sections

For the semantic selector workflow, `selected-offsets.rs` becomes a
**Combined Selected Offset Catalog**. It contains, in one physical Rust file:

1. the five mandatory Core Offset Catalog outputs;
2. mandatory Core Supporting Projections;
3. always-planned accepted decoder functions; and
4. caller-selected reflected aliases, runtime aliases, and complete Runtime
   Path Recipes.

The five Core outputs remain exactly:

```text
XENUINE_DECRYPT
UWORLD
GNAMES
CHUNK_SIZE
GOBJECTS
```

Supporting projections do not expand that five-output domain contract. They
are one-way consumer conveniences derived from fields or validated checkpoints
inside accepted recipes:

```text
GNAMES_INNER_STORAGE
GOBJECTS_ARRAY_STORAGE
GOBJECTS_COUNT_STORAGE
```

Every Core and Core Supporting item is mandatory, non-deletable, and
non-renamable. It participates in the same grouped layout, details, navigation,
and ordering interactions as other items. Users may move or reorder locked
items. New and migrated manifests place them in a `Core` group without routing
them through `Unassigned`, in this default order:

```text
XENUINE_DECRYPT
UWORLD
GNAMES
GNAMES_INNER_STORAGE
CHUNK_SIZE
GOBJECTS
GOBJECTS_ARRAY_STORAGE
GOBJECTS_COUNT_STORAGE
```

### Complete GNames and GObjects recipes

`GNAMES` remains the complete outer-to-inner GNames Root Recipe. Its starting
storage is the accessor-derived outer storage, not a shortened intermediate
cell. The accepted current capture starts at `0x12082ED0`, applies three
decode stages with two dereferences, and reaches the live heap root. The live
heap root remains ephemeral.

`GNAMES_INNER_STORAGE` exposes the independently validated module-resident
checkpoint at `0x12082EB0`. It is the cell reached after the first two
decode/dereference stages. It must be captured as typed current-invocation
evidence during root validation. Generation must never derive it by subtracting
`0x20`, copying an External Behavioral Reference, or reading prior output.

`GOBJECTS` remains the complete GObjects Registry Recipe: array storage,
count-storage relation, array-root decoding, item stride, UObject-pointer member
and decoding, and optional consumed slot identity. Its scalar projections are
derived from the accepted recipe and cannot feed discovery.

### Unified provenance, report, and transaction

The following files form one all-or-nothing publication transaction:

```text
selected-offsets.rs
selected-offsets-provenance.json
selected-offsets-discovery-report.json
selected-offsets-runtime-sdk.h
```

The provenance document has distinct `core`, `core_supporting`, and `selected`
sections but one authority model, build identity, and capture ID. Every emitted
Rust symbol or function has exactly one matching provenance entry, including
supporting projections. The report contains Core detector status and optional
selected-target outcomes.

Any unresolved mandatory Core output or supporting projection blocks the whole
combined bundle. Optional selected-target failure does not: no unresolved Rust
symbol is emitted, while its typed omission remains visible. Validation of the
entire Rust/provenance symbol bijection, layout, report, and runtime SDK occurs
before any prior combined bundle is replaced.

## Illustrative generated Rust

The exact types remain generated and versioned; this example fixes the intended
consumer meaning for the currently captured values:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerDecoding {
    Raw,
    Xe { key: Option<u32>, secondary: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RootOperation {
    Decode(PointerDecoding),
    Dereference,
}

pub struct GNamesRootRecipe {
    pub storage_rva: u32,
    pub operations: &'static [RootOperation],
    pub inner_storage_rva: Option<u32>,
    pub inner_resume_operation: usize,
    pub chunks_member_offset: u32,
    pub element_count_member_offset: u32,
    pub chunk_count_member_offset: u32,
    pub count_width: u32,
    pub chunks_pointer: PointerDecoding,
    pub element_count: PointerDecoding,
    pub chunk_count: PointerDecoding,
    pub entry_pointer_decodings: &'static [PointerDecoding],
    pub entry_header: PointerDecoding,
}

const GNAMES_ROOT_OPERATIONS: &[RootOperation] = &[
    RootOperation::Decode(PointerDecoding::Xe {
        key: Some(0x483ECE07), secondary: false,
    }),
    RootOperation::Dereference,
    RootOperation::Decode(PointerDecoding::Xe {
        key: Some(0x483ECE5E), secondary: false,
    }),
    RootOperation::Dereference,
    RootOperation::Decode(PointerDecoding::Xe {
        key: Some(0x483ECE79), secondary: false,
    }),
];

// [Core] mandatory, locked, and non-renamable.
pub const XENUINE_DECRYPT: u32 = 0x1047DA28;
pub const UWORLD: u32 = 0x11DFA228;
pub const GNAMES: GNamesRootRecipe = GNamesRootRecipe {
    storage_rva: 0x12082ED0,
    operations: GNAMES_ROOT_OPERATIONS,
    inner_storage_rva: Some(0x12082EB0),
    inner_resume_operation: 4,
    chunks_member_offset: 0x0,
    element_count_member_offset: 0x10,
    chunk_count_member_offset: 0x8,
    count_width: 0x8,
    chunks_pointer: PointerDecoding::Xe { key: None, secondary: false },
    element_count: PointerDecoding::Xe { key: None, secondary: false },
    chunk_count: PointerDecoding::Xe { key: None, secondary: false },
    entry_pointer_decodings: &[PointerDecoding::Raw],
    entry_header: PointerDecoding::Xe { key: None, secondary: false },
};
pub const GNAMES_INNER_STORAGE: u32 = 0x12082EB0;
pub const CHUNK_SIZE: u32 = 0x41C8;

pub const GOBJECTS: GObjectsRegistryRecipe = GObjectsRegistryRecipe {
    array_storage_rva: 0x11DBACE0,
    count_storage_rva: 0x11DBACE8,
    count_relation: StorageRelation {
        direction: RelativeDirection::After,
        distance: 0x8,
    },
    array_pointer: PointerDecoding::Xe {
        key: Some(0x1), secondary: false,
    },
    item_layout: GObjectsItemLayout {
        stride: 0x18,
        object_pointer_offset: 0x0,
        object_pointer: PointerDecoding::Raw,
        slot_identity: None,
    },
};
pub const GOBJECTS_ARRAY_STORAGE: u32 = 0x11DBACE0;
pub const GOBJECTS_COUNT_STORAGE: u32 = 0x11DBACE8;

// [World] ordinary caller-selected items follow the locked items.
pub const CURRENT_LEVEL: u64 = 0x228;
pub const ACTOR_CONTAINER: u64 = 0x160;
pub const ACTORS_ARRAY: u64 = 0x0;
```

`key: None` means the accepted default current-invocation Xe decoding, not Raw
decoding.

## Illustrative unified provenance

Memory-derived values use canonical uppercase hexadecimal strings. The actual
document retains the complete typed evidence rather than the abbreviated
records shown here:

```json
{
  "schema_version": 9,
  "artifact_kind": "combined_selected_offset_catalog",
  "authority_model": { "kind": "current_invocation_semantic" },
  "capture_id": "capture-20260728-...",
  "layout": {
    "groups": [
      {
        "name": "Core",
        "items": [
          "XENUINE_DECRYPT",
          "UWORLD",
          "GNAMES",
          "GNAMES_INNER_STORAGE",
          "CHUNK_SIZE",
          "GOBJECTS",
          "GOBJECTS_ARRAY_STORAGE",
          "GOBJECTS_COUNT_STORAGE"
        ]
      }
    ]
  },
  "core": {
    "XENUINE_DECRYPT": {
      "value": "0x1047DA28",
      "authority": "bootstrap_semantic"
    },
    "UWORLD": {
      "value": "0x11DFA228",
      "authority": "runtime_semantic"
    },
    "GNAMES": {
      "value": {
        "storage_rva": "0x12082ED0",
        "operations": [
          { "decode": { "key": "0x483ECE07", "secondary": false } },
          "dereference",
          { "decode": { "key": "0x483ECE5E", "secondary": false } },
          "dereference",
          { "decode": { "key": "0x483ECE79", "secondary": false } }
        ],
        "inner_storage": {
          "module_rva": "0x12082EB0",
          "resume_operation": 4
        },
        "chunks_member_offset": "0x0",
        "element_count_member_offset": "0x10",
        "chunk_count_member_offset": "0x8",
        "count_width": "0x8"
      },
      "authority": "bootstrap_semantic"
    },
    "CHUNK_SIZE": {
      "value": "0x41C8",
      "authority": "bootstrap_semantic"
    },
    "GOBJECTS": {
      "value": {
        "array_storage_rva": "0x11DBACE0",
        "count_storage_rva": "0x11DBACE8",
        "array_pointer": {
          "kind": "xe",
          "key": "0x1",
          "secondary": false
        },
        "item_layout": {
          "stride": "0x18",
          "object_pointer_offset": "0x0",
          "object_pointer": { "kind": "raw" }
        }
      },
      "authority": "bootstrap_semantic"
    }
  },
  "core_supporting": {
    "GNAMES_INNER_STORAGE": {
      "value": "0x12082EB0",
      "derived_from": { "item": "GNAMES", "role": "inner_storage" },
      "authority": "bootstrap_semantic"
    },
    "GOBJECTS_ARRAY_STORAGE": {
      "value": "0x11DBACE0",
      "derived_from": { "item": "GOBJECTS", "role": "array_storage" },
      "authority": "bootstrap_semantic"
    },
    "GOBJECTS_COUNT_STORAGE": {
      "value": "0x11DBACE8",
      "derived_from": { "item": "GOBJECTS", "role": "count_storage" },
      "authority": "bootstrap_semantic"
    }
  },
  "selected": {
    "publication_selection": {
      "selected_targets": ["actor_list", "root_component"]
    },
    "items": [
      {
        "kind": "alias",
        "name": "CURRENT_LEVEL",
        "value": "0x228",
        "authority": "gobjects_reflection"
      },
      {
        "kind": "alias",
        "name": "ACTOR_CONTAINER",
        "value": "0x160",
        "authority": "runtime_semantic"
      }
    ]
  }
}
```

## Illustrative TUI

```text
Layout                                      Details
──────────────────────────────────────      ──────────────────────────────
Core
  🔒 XENUINE_DECRYPT                        Bootstrap semantic · unique
  🔒 UWORLD                                 Runtime semantic · unique
  🔒 GNAMES                                 Outer storage: 0x12082ED0
  🔒 GNAMES_INNER_STORAGE                   Inner storage: 0x12082EB0
  🔒 CHUNK_SIZE                             0x41C8 entries
  🔒 GOBJECTS                               Complete registry recipe
  🔒 GOBJECTS_ARRAY_STORAGE                 0x11DBACE0
  🔒 GOBJECTS_COUNT_STORAGE                 0x11DBACE8

World
     CURRENT_LEVEL                          GObjects reflection · unique
     ACTOR_CONTAINER                        Runtime semantic · unique
     ACTORS_ARRAY                           Runtime semantic · unique

Unavailable
     CAMERA_MANAGER_RECIPE                  missing · retained for next capture
```

Locked items support the ordinary move, reorder, details, and evidence
interactions. Delete and rename actions are unavailable for them regardless of
their current Layout Group.

## Failure boundaries

| Outcome | SDK remains usable | TUI opens | Combined bundle replaces prior output |
|---|---:|---:|---:|
| Bootstrap or registry requirement fails before SDK verification | No new complete SDK | No | No |
| SDK publishes; GWorld is missing or ambiguous | Yes | Yes, with Core blocker | No |
| Core succeeds; optional runtime target fails | Yes | Yes, with typed omission | Yes, without that target's Rust symbol |
| Core and selected resolution succeed but bundle validation/promotion fails | Yes | Yes | No; prior bundle remains intact |

## Required migration and verification

Implementation requires explicit schema migrations because old documents cannot
represent eager target accounting, the GNames intermediate checkpoint, locked
Core layout entries, or unified provenance. At minimum, implementation must:

- version the SDK index field that records the validated GNames checkpoint and
  complete eager runtime outcomes;
- migrate the selection manifest by inserting locked Core and supporting items
  directly into `Core`, never `Unassigned`;
- version the combined selected provenance and Discovery Report;
- validate exact build/capture agreement across every combined section;
- prove one complete GNames Walk and one complete GObjects Walk;
- prove every supported runtime detector is attempted at most once in dependency
  order and that blocked targets perform no reads;
- prove no process or driver attachment remains while the TUI runs;
- prove `GNAMES_INNER_STORAGE` follows a relocated live checkpoint rather than
  `storage_rva - 0x20` or a fixture value;
- prove GObjects scalar projections equal their typed recipe fields;
- cover zero, one, and multiple viable GWorld stores;
- cover optional missing/ambiguous/read-failed targets without stale symbols;
- prove locked items cannot be deleted or renamed but can be moved and reordered;
- prove exact Rust/provenance symbol bijection and all-or-nothing rollback for
  the four-file combined bundle.

## Supersedes and preserves

This decision supersedes:

- ADR 0013 only where it requires detachment and a fresh second memory
  attachment between SDK publication and runtime discovery;
- ADR 0017 where the TUI selects Runtime Discovery Targets before live runtime
  work and where the selected catalog is physically separate from Core output;
- ADR 0018 where it rejects Core items in selected output and restricts the
  grouped Layout surface to selected-only items; and
- ADR 0015 only where it forbids the explicitly typed, provenance-bound
  `GNAMES_INNER_STORAGE` and GObjects supporting projections.

It preserves the durable SDK-before-runtime checkpoint, Current-Invocation
Semantic Authority, exactly-once registry walks, exact World identity and
exactly-one GWorld storage acceptance, complete typed recipes, ephemeral live
addresses, fail-closed Core publication, the five-output Core Offset Catalog,
layout as presentation intent, and external values as post-discovery oracles
only. Reviewed Build-Pinned SDK Capture remains outside this eager semantic
workflow and retains its existing authority restrictions.

## Rejected alternatives

- Picking the first non-null retained `UWorld` was rejected because a World
  object address does not identify the encrypted module GWorld storage and
  multiple exact World instances may exist.
- Keeping a full memory attachment open during interactive selection was
  rejected because eager discovery removes the need for live TUI reads.
- Discovering only GWorld before the TUI was rejected because newly selected
  World-rooted targets would require another attachment.
- Emitting Core values without their complete recipes was rejected because
  storage RVAs alone cannot describe encrypted traversal or registry geometry.
- Treating `0x12082EB0` as an alternative `GNAMES` root was rejected because it
  resumes midway through the accepted recipe; it is an explicitly named
  supporting checkpoint.
- Deriving `GNAMES_INNER_STORAGE` as `GNAMES.storage_rva - 0x20` was rejected
  because a current-build numeric relationship is not semantic authority.
- Leaving Core provenance in a separate companion while copying Core Rust into
  `selected-offsets.rs` was rejected because it breaks the direct symbol/evidence
  contract and permits cross-capture composition.
- Emitting `Option::None` or a zero/default value for unresolved optional
  selected symbols was rejected; the typed omission belongs in provenance and
  the report, not an authority-bearing Rust value.
