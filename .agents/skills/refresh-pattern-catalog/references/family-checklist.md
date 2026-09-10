# Pattern Catalog family checklist

Use this routing reference after selecting one target family. Read the listed
research notes completely; they are evidence records, while `docs/CONTEXT.md`
and ADR 0010 remain normative policy.

Resolve the exact current decoder variant from `pattern-catalog.yaml` and
`PatternDecoderKind` before research. The decoder-owner column is deliberately
variant-neutral so this checklist does not silently become authority after a
build update.

| Family | Catalog target | Closed decoder owner | Primary research notes |
| --- | --- | --- | --- |
| XeDecrypt | `xe_decrypt` | `PatternDecoderKind::XeDecryptStorage*` | `docs/research/tslgame-production-aob-research.md`, latest build-refresh evidence |
| GNames | `g_names` | `PatternDecoderKind::GNamesUnrealNamesAccessor*` | `docs/research/tslgame-production-aob-research.md`, `docs/research/tslgame-name-index-generator-evidence.md`, latest build-refresh evidence |
| GObjects | `g_objects` | `PatternDecoderKind::GObjectsStorage*` | `docs/research/tslgame-current-index-and-world-path-research.md`, `docs/research/first-milestone-live-acceptance.md`, latest build-refresh evidence |
| UObjectLayout | `u_object_layout` | `PatternDecoderKind::UObjectLayout*` | `docs/research/tslgame-current-index-and-world-path-research.md`, `docs/research/tslgame-reflection-name-decoder-research.md`, latest build-refresh evidence |
| ReflectionLayout | `reflection_layout` | `PatternDecoderKind::ReflectionLayout*` | `docs/research/tslgame-reflection-name-decoder-research.md`, `docs/research/first-milestone-reflection-and-runtime-acceptance.md`, latest build-refresh evidence |
| GWorld | `g_world` | `PatternDecoderKind::GWorldDirectStore*` | `docs/research/tslgame-production-gworld-aob-research.md`, `docs/research/tslgame-current-index-and-world-path-research.md`, latest build-refresh evidence |

Find the latest build-refresh note with:

```text
Get-ChildItem docs/research/tslgame-build-refresh-*.md |
  Sort-Object LastWriteTime -Descending |
  Select-Object -First 1
```

Historical decoder variants and catalog entries may remain for frozen replay.
Record whether each is zero-match, unchanged-but-revalidated, or intentionally
historical; do not delete it merely because a newer variant is current.

## Tool boundary

- **Tier 1 — Cheat Engine MCP.** Process/module identity, searches capped
  at 100 results where supported, AOB scans, bytes, disassembly,
  address/protection checks, and bounded live probes on the target.
- **Tier 2 — Cheat Engine MCP + Lua scripting.** The shellcode-copy
  Xenuine primitive (executed inside CE's own process, not the target),
  anchor-based memory scans, encrypted-form searches, adjacent-field
  triangulation, and cohort BitMix verification (see the parent SKILL
  and walkthrough §7a). This tier resolves most structural drifts
  without opening Ghidra.
- **Tier 3 — Ghidra MCP.** Reach for this only when tiers 1 and 2 cannot
  answer the question. Bounded decompilation of a static function
  selected by a CE-derived module-relative RVA. Do not use Ghidra
  search, xrefs/references, instruction listing, memory maps, or byte
  reads regardless of tier.
- Use the repository driver transport for complete registry walks and bulk
  capture so MCP timeouts do not turn partial reads into evidence.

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
- Trace the element-count and chunk-count consumers separately and record their
  CE instruction operand sizes and Ghidra-decompiled use. Root accessors that
  only recover the chunk pointer do not prove count width.
- Read eight bytes at each live count field and record the low and high dwords.
  A zero high dword is a padding hypothesis, not proof of a 64-bit field. When
  4-byte and 8-byte probes decode the same geometry, retain the narrowest
  sufficient semantic read; require static operand-width evidence before
  build-pinned promotion.
- Require canonical roots, non-overlapping fields, positive bounded counts, and
  exact chunk-count/element-count geometry.
- Keep count-field width independent from `inner_storage_rva` and
  `inner_resume_operation`; those describe the earlier root traversal.
- Sample entries across bounded chunks and require valid headers, payloads, and
  independent Unreal name anchors including `None`.
- Canonicalize duplicate consumer sites only when the complete retained recipe
  and semantic pool identity agree.
- Add a padding-poison replay: valid low dword counts, nonzero adjacent dwords,
  and a successful complete GNames walk through the 4-byte recipe.
- Treat external `GNAMES_PTR_READ` as the derived
  `GNAMES.chunks_member_offset`, not an independent search target. Validate
  `ByteProperty`, `IntProperty`, and `BoolProperty` through name IDs 1, 2, and 3
  rather than hard-coding live class addresses.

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
- CE process/module identity, PE-dump/Ghidra program identity, and whether the
  CE bytes agree with the dump;
- exact candidate AOB and why each byte is fixed or wildcarded;
- complete bounded CE match counts and addresses plus the Ghidra decompilation
  result for every containing static function;
- decoded targets and their instruction relationships;
- semantic probes, sample sizes, and pass/fail results;
- normalized alias count and distinct viable identity count;
- accepted candidate or the explicit fail-closed reason; and
- rejected patterns, including data signatures and over-broad consumers.

Never copy ephemeral PIDs or load addresses into production configuration. They
may appear in build-scoped research notes when clearly labeled ephemeral.
