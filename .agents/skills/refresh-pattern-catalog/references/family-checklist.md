# Pattern Catalog family checklist

Use this routing reference after selecting one target family. Read the listed
research notes completely; they are evidence records, while `docs/CONTEXT.md`
and ADR 0010 remain normative policy.

| Family | Catalog target | Closed decoder | Primary research notes |
| --- | --- | --- | --- |
| XeDecrypt | `xe_decrypt` | `xe_decrypt_storage_v1` | `docs/research/tslgame-production-aob-research.md` |
| GNames | `g_names` | `gnames_unreal_names_accessor_v1` | `docs/research/tslgame-production-aob-research.md`, `docs/research/tslgame-name-index-generator-evidence.md` |
| GObjects | `g_objects` | `g_objects_storage_v1` | `docs/research/tslgame-current-index-and-world-path-research.md`, `docs/research/first-milestone-live-acceptance.md` |
| UObjectLayout | `u_object_layout` | `u_object_layout_v1` | `docs/research/tslgame-current-index-and-world-path-research.md`, `docs/research/tslgame-reflection-name-decoder-research.md` |
| ReflectionLayout | `reflection_layout` | `reflection_layout_v1` | `docs/research/tslgame-reflection-name-decoder-research.md`, `docs/research/first-milestone-reflection-and-runtime-acceptance.md` |
| GWorld | `g_world` | `g_world_direct_store_v1` | `docs/research/tslgame-production-gworld-aob-research.md`, `docs/research/tslgame-current-index-and-world-path-research.md` |

## Semantic closure by family

### XeDecrypt

- Decode a RIP-relative routine-storage candidate from a classified consumer.
- Require canonical readable routine pointers, accepted RIP-relative key
  materialization, compatible default/keyed ABI shapes, and bounded returns.
- Normalize interchangeable storage aliases only when their routine entry
  points, keyed slot roles, ABI shape, and executable extent agree.
- Initialize only through the existing bounded patched executable copy and
  validate deterministic pointer behavior before downstream use.

### GNames

- Decode the storage/root recipe and ordered decrypt/dereference steps from
  classified accessors or consumers.
- Require canonical roots, non-overlapping fields, positive bounded counts, and
  exact chunk-count/element-count geometry.
- Sample entries across bounded chunks and require valid headers, payloads, and
  independent Unreal name anchors including `None`.
- Canonicalize duplicate consumer sites only when the complete retained recipe
  and semantic pool identity agree.

### GObjects

- Decode array-storage and count relationships from the same coherent consumer
  family; do not combine unrelated nearby globals.
- Require canonical array storage, bounded count/capacity, supported item
  geometry, and readable sampled items.
- Complete the retained GObjects Walk and require slot/internal-index agreement
  plus class and outer-chain invariants on exact named anchors.

### UObjectLayout

- Recover one coherent tuple for object size; internal index; class; FName
  index/number; outer; and their decoded transforms.
- Require several exact objects to agree on slot index, class closure, names,
  and acyclic outer chains.
- Reject cross-product tuples assembled from unrelated consumers even when each
  individual offset is plausible.

### ReflectionLayout

- Classify the current reflection ABI before accepting declaration offsets.
- Require coherent aggregate links, child/property traversal, property bounds,
  alignment, type data, boolean encoding, enum names, and function flags.
- Validate exact declarations through the retained Object Snapshot; do not infer
  layout solely from engine version or one readable node.

### GWorld

- Decode direct-store targets from classified world-update code and enumerate
  every bounded candidate.
- Require a canonical world object, exact class/name evidence, a coherent
  world-to-level ownership chain, and downstream actor-container invariants.
- Reject a readable global that cannot close the retained ownership semantics.

## Evidence record

For every attempted refresh, record:

- PE timestamp, image size, and hash;
- tool/program identity and whether static/live bytes agreed;
- exact candidate AOB and why each byte is fixed or wildcarded;
- raw match counts and addresses from both tools;
- decoded targets and their instruction relationships;
- semantic probes, sample sizes, and pass/fail results;
- normalized alias count and distinct viable identity count;
- accepted candidate or the explicit fail-closed reason; and
- rejected patterns, including data signatures and over-broad consumers.

Never copy ephemeral PIDs or load addresses into production configuration. They
may appear in build-scoped research notes when clearly labeled ephemeral.
