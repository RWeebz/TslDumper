# Cheat-Engine-first (with Lua) build-refresh walkthrough

Use this procedure to rediscover TslGame build-sensitive facts. Do not copy a
previous build's RVA, member offset, key, transform, layout, or match index into
the new result. Old research may explain a semantic consumer and may confirm an
independently recovered result; it may not nominate or rank one.

## Tool preference (repeat of the SKILL anchor)

1. **Cheat Engine MCP** — enumeration, PE reads, AOB scans, disassembly,
   protection queries, bounded typed reads.
2. **Cheat Engine MCP + Lua scripting** — shellcode-copy Xenuine primitive
   (executed **inside Cheat Engine's own process**, never in the target),
   anchor-based memory scans, encrypted-form searches, BitMix verification
   loops. See the SKILL for the reference Lua transcription.
3. **Ghidra MCP** — last resort. Bounded decompilation of a specific
   function window that Cheat Engine could not disambiguate on its own.
   Ghidra byte search, references, instruction listing, memory-map, and
   byte-read tools remain out of scope regardless of tier.

Every step below assumes the tiers above have been exhausted before you
move down. When a step reads "Decompile the containing function", that
is a tier-3 escalation — first ensure the Cheat Engine + Lua techniques
in §Cheat Engine Lua techniques cannot answer the same question.

## Contents

1. [Safety and authority](#1-safety-and-authority)
2. [Open and lock one build](#2-open-and-lock-one-build)
3. [Discover the bounded MCP capabilities](#3-discover-the-bounded-mcp-capabilities)
4. [Recover a candidate from static semantics](#4-recover-a-candidate-from-static-semantics)
5. [Build and scan an AOB](#5-build-and-scan-an-aob)
6. [Decode every match](#6-decode-every-match)
7. [Close the candidate with live semantics](#7-close-the-candidate-with-live-semantics)
8. [Family walkthroughs](#8-family-walkthroughs)
9. [Promote or stop](#9-promote-or-stop)
10. [Evidence capture](#10-evidence-capture)

## 1. Safety and authority

- Obtain a user-authorized static executable and a user-authorized running
  process. Obtain separate authorization before importing into or otherwise
  mutating a Ghidra project; access to the executable alone does not imply it.
- Keep Cheat Engine read-only **on the target process**. Use process/module
  enumeration, AOB scanning, disassembly, address information, protection
  queries, and memory reads on the target. Never invoke Cheat Engine tools
  that write, allocate pages, inject a thread, run Auto Assembler, control
  the debugger, pause execution, or execute code **against TslGame.exe**.
- Cheat Engine's **Lua scripting** environment is authorized for
  computations that run **inside Cheat Engine's own process**: the
  shellcode-copy Xenuine primitive, structural memory scans, encrypted-form
  searches, BitMix verification. The target's memory is only ever read.
  Record every such invocation in the evidence note as "Cheat Engine Lua
  <purpose>"; do not describe it as a target-process action.
- Ghidra is the final fallback. Open it only to decompile a bounded
  function nominated by Cheat Engine + Lua evidence when those tiers
  cannot resolve the question. Do not use Ghidra byte search, references,
  instruction listing, memory-map inspection, or byte reads.
- Treat every PID, virtual address, load base, and live pointer as ephemeral
  evidence. Record a module-relative RVA only in build-scoped research, never
  as semantic selection input.
- Treat the Ghidra decompiler as static role evidence and Cheat Engine as the
  primary enumeration/live adapter. The Pattern Catalog enumerates typed
  candidates; repository decoders and exactly-one live semantic validation
  establish Current-Invocation Semantic Authority.
- Use the capture runner documented in `capture-runner.md` for repository
  captures. Check Windows elevation during the baseline phase and never launch
  more than one pending sudo/UAC handoff.
- Stop with `blocked` when either tool is missing, the images differ, a required
  region is unreadable, decoder coverage is unsupported, or more than one
  distinct candidate remains viable.

## 2. Open and lock one build

### 2.1 Attach Cheat Engine without a debugger

Call the configured tools in this order:

```text
mcp__cheatengine_mcp__get_process_list({})
mcp__cheatengine_mcp__open_process({process_id_or_name: "<selected PID or TslGame.exe>"})
mcp__cheatengine_mcp__get_process_info({})
mcp__cheatengine_mcp__enum_modules({offset: 0, limit: 100})
mcp__cheatengine_mcp__get_module_size({module_name: "TslGame.exe"})
```

Select the main process deliberately when more than one process has the same
name. Record the selected path, PID, architecture, module base, and image size.
Do not use a foreground-process heuristic. If `enum_modules` reports more than
100 modules, repeat it with `offset` advanced by `returned` until all `total`
modules are accounted for.

Read the 64-byte DOS header first, decode `e_lfanew`, then read a bounded 512-byte
PE-header window at `module_base + e_lfanew`:

```text
mcp__cheatengine_mcp__read_memory({address: "<module-base>", size: 64})
mcp__cheatengine_mcp__read_memory({address: "<module-base + decoded e_lfanew>", size: 512})
```

Verify `MZ`, read `e_lfanew`, then decode the PE signature, COFF timestamp, and
optional-header `SizeOfImage`. These are PE-format fields, not TslGame offsets.
Reject malformed or truncated headers.

### 2.2 PE-dump first, then open the matching static program

Create the build-scoped PE dump before Ghidra analysis. Record its path,
timestamp, image size, `.text` identity, and hash. The dumped image is the
static handoff for this workflow; do not begin by searching an unrelated open
program.

Start with:

```text
mcp__ghidra_mcp__list_instances({})
mcp__ghidra_mcp__connect_instance({project: "<selected project>"})
```

If no instance exists, stop and ask the user to start Ghidra with the MCP bridge.
If the exact program is not already open, ask for authorization to mutate the
selected project. Only after that authorization, import the authorized binary:

```text
mcp__ghidra_mcp__import_file({
  file_path: "<absolute authorized executable path>",
  project_folder: "/<build-scoped folder>",
  auto_analyze: true
})
```

Wait for auto-analysis to finish. Do not reuse an open program merely because
its filename matches.

### 2.3 Prove static/live identity

Use Cheat Engine PE reads plus the dumped file and Ghidra's selected-program
identity. Record:

- program path and executable path;
- image base and image range;
- PE timestamp and `SizeOfImage`;
- `.text` name, RVA, size, and SHA-256;
- SHA-256 of the authorized static file; and
- the live module path, PID, base, and size.

Compare the dump and Cheat Engine PE identity and at least one candidate code
window byte-for-byte. Ghidra must be opened on that same dump. Explain any
mapped-image versus file-layout difference. Do not proceed when the timestamp,
image size, `.text` identity, or inspected code bytes identify different builds.

## 3. Discover the bounded MCP capabilities

Resolve Cheat Engine capabilities first and reuse them for the build:

```text
process/module enumeration
AOB module scan with a bounded result limit
bounded disassembly
address/section/protection information
bounded byte, integer, pointer, and string reads
```

Start scans and tool searches with a limit of 100 whenever supported. When a
result says it is truncated, paginate or refine while retaining the earlier
accounting. Never retry a timed-out bounded search without a limit.

Ghidra analysis tools are registered dynamically after connecting. Resolve only
the decompiler capability with a short query:

```text
mcp__ghidra_mcp__search_tools({query: "decompile", limit: 10})
```

For the decompiler:

1. Select the smallest read-only tool whose returned schema fits the task.
2. Load its group with `mcp__ghidra_mcp__load_tool_group` if the search result
   says it is not loaded.
3. Verify it with `mcp__ghidra_mcp__check_tools`.
4. Record the exact selected tool name and argument schema in the evidence note.
5. Use the returned schema exactly; do not guess argument names.

Do not resolve or invoke Ghidra byte search, reference search, instruction
listing, memory-map, or byte-read tools. If decompiler search returns no match,
first verify that `connect_instance` succeeded. Static promotion is blocked
until bounded function decompilation works.

Resolve this capability map once per connected build and reuse it across every
family. Re-resolve only after the instance, program, or loaded tool groups
change. Record the map immediately so a resumed refresh does not repeat tool
discovery.

## 4. Recover a candidate from static semantics

Repeat this loop for every catalog entry and every pinned locator:

1. Write the target's semantic role in plain language before searching. For
   example, describe the consumer relationship, not its former address.
2. Read the family research listed by `$refresh-pattern-catalog`. Extract only
   stable behavioral anchors: caller/callee roles, branch relationships,
   register flow, data structure relationships, and downstream consumers.
3. Locate candidate consumers through bounded Cheat Engine AOB scans and
   disassembly. Convert each live address to a module-relative RVA, map that RVA
   into the dumped static image, and decompile the containing function in
   Ghidra. Use an old address only after independent recovery to measure
   relocation or confirm equivalence.
4. Decompile the complete containing function and any additional bounded
   function nominated by its calls. A plausible isolated CE load, store, mask,
   or table is not a role proof.
5. Trace each candidate value from its load or computation to its immediate
   consumer. Record source register, width, signedness, transform order, branch
   control, RIP-relative target, and downstream use.
6. Find at least one rejection witness: a nearby instruction or function with a
   similar byte shape but the wrong data flow. This prevents overfitting the AOB
   to a single positive site.
7. Save the minimal CE byte/disassembly window and the corresponding bounded
   Ghidra decompilation that contain the role-defining data flow.

Use Ghidra decompilation to understand the function. Derive exact bytes and
instruction boundaries from Cheat Engine. When CE disassembly and decompiled
types disagree, trust neither until the role and operand width are reconciled.

## 5. Build and scan an AOB

### 5.1 Classify every byte

Create a byte-by-byte rationale table. Fix bytes only when they express stable
semantic structure, such as opcode sequence, operand width, register flow, or a
role-defining branch relationship. Wildcard bytes that encode:

- RIP-relative and branch displacements;
- absolute addresses or image-base-dependent values;
- compiler cookies and security material;
- encryption keys, masks, rotations, or transform immediates expected to vary;
- build-varying member displacements that the closed decoder must derive; or
- padding and unrelated neighboring instructions.

Do not wildcard until one match remains. Start from semantics, then measure
match cardinality. Conversely, do not fix a current key or displacement merely
because it makes the pattern unique.

### 5.2 Scan the live module

Use the same pattern, without converting it to a second syntax:

```text
mcp__cheatengine_mcp__aob_scan_module({
  module_name: "TslGame.exe",
  pattern: "<space-separated bytes and ?? wildcards>"
})
```

Pass `limit: 100` or the adapter's equivalent only when the discovered schema
supports it. If no result-bound parameter exists, first narrow the executable
section/window or strengthen the semantic prefix before scanning. Do not
use the `*_unique` variant as an acceptance shortcut. Paginate or refine only
when the returned result is explicitly truncated. For every match call:

```text
mcp__cheatengine_mcp__get_address_info({address: "<match>", include_modules: true, include_sections: true})
mcp__cheatengine_mcp__get_memory_protection({address: "<match>"})
mcp__cheatengine_mcp__disassemble({address: "<match>", count: <bounded instruction count>})
mcp__cheatengine_mcp__read_memory({address: "<match>", size: <exact candidate window>})
```

Require every CE match to have an accounted RVA, instruction boundary, exact
byte window, repository decoder result, and containing-function decompilation.
Investigate a CE/decompiler role mismatch before changing the pattern.

Prefer one family and one bounded scan at a time so a broad request cannot time
out and discard unrelated progress. Keep each family's raw matches and decoder
results separate in evidence.

## 6. Decode every match

Before decoding, resolve the current repository-owned decoder, validator, and
replay entry point instead of assuming a remembered command:

```text
rg -n "<catalog target>|<decoder kind>|<family name>" pattern-catalog.yaml src tests
cargo test -- --list
```

Read the catalog entry and the owning source from `version-surfaces.md`, then
record the exact decoder function, semantic validator, focused test filter, and
highest replay boundary. If no executable replay seam reaches the typed
validator, add that seam and its fixture before catalog promotion.

1. Run every raw site through the resolved closed target-specific decoder.
   Do not hand-copy a displacement result into configuration.
2. Capture exact bytes as a positive replay fixture and add truncated,
   malformed, out-of-range, and alias/ambiguity negatives.
3. For each RIP-relative instruction, independently verify
   `target = next_instruction + sign_extended_displacement` from the CE bytes
   and disassembly, then confirm the target's role in Ghidra's decompilation.
   This check audits the decoder; it does not replace it.
4. Record every decoded storage target, pointer recipe, transform program,
   layout tuple, or direct-store target with its raw-site provenance.
5. Canonicalize sites only when their complete typed decoded identity is equal.
   Equal addresses with different recipes are not automatically aliases.
6. If the current decoder rejects the new instruction shape, stop catalog
   promotion. Implement a new bounded decoder grammar and replay tests as a
   separately reviewable change; never encode extraction offsets in YAML.

## 7. Close the candidate with live semantics

Use Cheat Engine only for bounded reads that independently confirm what the
repository validator observes:

```text
mcp__cheatengine_mcp__read_pointer({address: "<candidate storage>"})
mcp__cheatengine_mcp__read_integer({address: "<typed field>", type: "dword"})
mcp__cheatengine_mcp__read_memory({address: "<bounded object or code window>", size: <bounded size>})
mcp__cheatengine_mcp__read_string({address: "<validated payload>", max_length: <bound>, encoding: "utf8"})
```

Use `read_pointer_chain` only for an already decoded, bounded recipe and record
every step. Do not blind-scan writable memory for a familiar pointer. Apply the
repository's Capture Safety Policy to counts, payload lengths, link depth, and
sample sizes.

For each decoded candidate record `pass`, `reject`, or `unreadable` for every
family invariant. Normalize equivalent passing aliases, then require exactly
one distinct viable identity. A unique AOB match, readable pointer, old-value
equality, or familiar string is insufficient.

## 7a. Cheat Engine Lua techniques (tier-2, before Ghidra)

Reach these techniques after the classic AoB probe returns nothing, or
returns a matching site that resolves to an unpopulated candidate
(all-zero slots, missing count-array parity, or a live count that
doesn't match sampled contents).

### 7a.1 Shellcode-copy Xenuine primitive

Copy the target's XeDecrypt routine bytes into Cheat Engine's own
process, patch the prologue so the key is consumed from `RCX`, and
invoke via `executeCodeLocalEx`. This gives you `xe(key, value) -> plain`
without ever creating a thread inside TslGame.exe. See the SKILL for the
Lua reference implementation, or
[`../../../external/src/game/decrypt.rs`](../../../external/src/game/decrypt.rs)
for the pipeline in Rust.

Use it to:

- Turn an unknown BitMix/Xe formula into a testable oracle (encode a
  known plaintext, search the module for the resulting ciphertext,
  confirm by decrypting that ciphertext back).
- Recover encrypted static-storage RVAs when the raw pointer never
  lives in memory as literal bytes.

### 7a.2 Anchor-based memory scan

When a family's classic consumer AoB has drifted to a subsidiary
registry, anchor the search on something you already know:

- A cached class pointer from a static RVA (`DAT_7ff717d776f8` holds
  `BoolProperty` in the observed build).
- A known FName index (e.g., `3 = BoolProperty` from prior refresh
  notes) whose decoded value should appear at a specific slot of the
  correct array.

Search the process heap for stride-N arrays whose slot at the expected
InternalIndex equals the anchor pointer. The array base you recover is
the real primary registry.

### 7a.3 Encrypted-form static-storage search

Once the shellcode-copy primitive is set up, compute
`Xe_encrypt(raw_pointer)` (or the specific per-key encrypt for another
Xenuine variant) and `AOBScan` for those bytes. Any hit inside the
module's `.data`/`.rdata` is a candidate static that holds the encrypted
pointer.

### 7a.4 Adjacent-field triangulation

When you find an encrypted static, dump ±0x80 around it as qwords,
apply the discovered Xe key to each, and look for known-good decoded
neighbours (array pointer + capacity + count). Structs like
FUObjectArray almost always co-locate these three fields.

### 7a.5 Cohort-based BitMix verification

For a structural question ("what offset holds InternalIndex now?",
"which decoder applies to Class?"), sample 8-16 UObjects drawn from
disjoint slots of the primary array. Apply each candidate BitMix at
every 4-byte offset. Accept only the offset+decoder pair where the
decoded values agree with the sampled slots' indices (for
InternalIndex) or resolve to pointers with a TslGame vtable (for Class
and Outer).

Ghidra escalation happens only when these five techniques cannot
answer the question.

## 8. Family walkthroughs

### 8.1 XeDecrypt

1. In Cheat Engine, enumerate bounded consumer candidates that load or guard a
   callable routine through storage. Use CE disassembly to trace RIP-relative
   storage, optional keyed slots, key materialization, calling convention, and
   bounded function extent. If Cheat Engine disassembly alone cannot classify a
   candidate — for example when nested control flow crosses multiple basic
   blocks — escalate that single candidate to Ghidra decompilation.
2. Reject zero-filled/repeated tables and bare prologues that lack the consumer
   relationship. Treat data signatures as navigation only.
3. Scan the consumer AOB in Cheat Engine, decode every storage/ABI candidate, and
   canonicalize aliases only when routine entry points, keyed roles, ABI shape,
   and executable extent agree.
4. In Cheat Engine, read storage and routine bytes, confirm executable
   protection, and exercise deterministic inverse/round-trip behavior through
   the repository's bounded decrypt-copy validator.
5. Once one XeDecrypt storage RVA is accepted, set up the **shellcode-copy
   Xenuine primitive** (see §7a.1) *before* moving on to the GNames,
   GObjects, or UObject families. Every subsequent structural family
   benefits from having `xe(key, value)` available.
6. Accept one routine family, not one arbitrary storage site.

### 8.2 GNames

1. In Cheat Engine, enumerate FName accessor/constructor candidates and inspect
   their bounded disassembly. Retain those whose data flow (visible in CE
   disassembly alone) exposes ordered root dereferences, count/chunk
   relationships, and entry lookup. If a candidate's dataflow cannot be
   classified from CE disassembly, escalate that single candidate to Ghidra
   decompilation. Trace the complete root recipe rather than one intermediate
   global.
2. Find the coherent consumers of the element and chunk counts. Record the exact
   load instructions, operand sizes, signedness, and downstream comparisons.
   An accessor that reads only `root + chunks_offset` does not prove either
   count width.
3. Decode every accessor site into a root recipe and geometry candidate. Keep
   root traversal (`inner_storage_rva` and its resume operation) separate from
   count-field metadata. Do not import a historical chunk size or count.
4. In Cheat Engine, read eight bytes at each bounded count address and record
   low/high dwords. Decode both the dword and qword candidates. A zero high
   dword can be padding; a successful qword read alone is not width evidence.
5. Require positive
   counts, exact count/chunk geometry, canonical non-overlapping fields, and
   readable bounded chunks.
6. If dword and qword candidates produce the same complete geometry, retain the
   narrowest sufficient semantic read and preserve the alias in evidence. Do
   not promote a build-pinned width until CE instruction width and the Ghidra
   decompiled use agree.
7. Resolve samples across multiple chunks through the decoded entry layout.
   Require valid headers/payloads and independent Unreal anchors including
   `None`; printability alone is not acceptance.
8. Add a replay whose valid low dword counts have nonzero adjacent padding.
   Require the 4-byte recipe to complete and an accidental 8-byte read to reject
   the poisoned field.
9. Normalize duplicate consumers only when their full root recipe and live pool
   identity agree.
10. When publishing legacy external compatibility constants, derive
    `GNAMES` from the accepted `inner_storage_rva` only for a consumer that
    explicitly resumes at that checkpoint, and derive `GNAMES_PTR_READ` from
    `chunks_member_offset`. Validate IDs `1`, `2`, and `3` as `ByteProperty`,
    `IntProperty`, and `BoolProperty`; do not hard-code live class addresses.

### 8.3 GObjects

1. In Cheat Engine, enumerate bounded consumers that decode a UObject
   InternalIndex and compare it with a global count. From CE disassembly
   alone, trace the coherent nearby array storage, count/capacity
   relationship, and item access; do not combine globals from unrelated
   functions. Ghidra decompilation is a per-candidate escalation, not the
   default step.
2. Decode array storage and count relationships from every matching site.
3. In Cheat Engine, validate bounded count/capacity, readable item geometry,
   pointer decoding, and several distributed slots.
4. **Verify that the array is actually populated.** A matching consumer AoB
   can point to a subsidiary registry (per-frame cache, pending-destruction
   queue, subsystem-private array) whose slots are all-null even when its
   `count` field is non-zero. Sample slots at well-known indices —
   `BoolProperty`, `ByteProperty`, `IntProperty` at their catalogued
   FName IDs — and only accept the candidate whose slots hold real
   UObject pointers with TslGame vtables.
5. **If the classic consumer AoB points only at subsidiary registries**,
   escalate to the §7a.2 anchor-based memory scan: read a cached UClass
   pointer from a known static RVA (e.g. `BoolProperty` at its cache
   slot), decode its InternalIndex, and search the process heap for
   stride-N arrays holding that pointer at that index. The array base
   you recover is the primary GObjects.
6. Once the primary array is located, use §7a.3 encrypted-form search
   with the shellcode-copy Xenuine primitive to find the encrypted
   static that holds the array pointer, then §7a.4 adjacent-field
   triangulation to lift the count / capacity / delta from neighbouring
   qwords.
7. For each sampled non-null UObject, require decoded InternalIndex equal to
   its slot and retain exact pointer membership. Continue into class, name,
   and outer invariants before accepting the registry candidate.

### 8.4 UObjectLayout

1. Use Cheat Engine to enumerate repeated UObject consumer sites for
   InternalIndex, Class, FName index/number, Outer, flags, object size, and every
   transform. From CE disassembly alone, follow each decoded field to its
   role-specific consumer; adjacency is insufficient. When CE cannot cleanly
   classify a field's role, escalate that single consumer site to Ghidra.
2. **Prefer the shellcode-copy verification loop over per-consumer Ghidra
   dives.** For each candidate offset+decoder pair, decode a known UObject's
   field and check that the result is a canonical heap pointer with a
   TslGame vtable (for Class/Outer) or matches its sampled slot (for
   InternalIndex). This is the §7a.5 cohort BitMix verification and it
   scales far better than reading one Ghidra decompilation per candidate.
3. Recovering BitMix constants: search the module with an AoB that
   matches the general BitMix shape
   (`48 B? <imm64> 48 33 ?? 48 8B ?? 48 C1 C? ??`), then read the two
   `48 B?` immediates from a hit to get K1/K2 and the `48 C1 C? ??`
   operand to get the rotate amount. Distinct decoder pairs (Class vs
   Outer vs Name) surface as distinct K1/K2 pairs across hits.
4. Construct one coherent layout tuple per consumer family. Never build a
   cross-product from individually plausible offsets or transforms.
5. In Cheat Engine, apply each tuple to several exact GObjects members spread
   across the registry. Require slot/index agreement, name resolution, class
   closure, and acyclic outer chains.
6. Use same-base/varying-number cohorts and downstream FName word ordering to
   distinguish name index from number. Reject a field merely resembling an old
   decoder output.

### 8.5 ReflectionLayout

1. Classify the current reflection ABI before decoding member roles. Enumerate
   bounded consumer sites in Cheat Engine and recover the coherent aggregate
   link walks, property link/setup-offset consumers, enum-name consumers,
   Boolean encoding, and native-dispatch FunctionFlags consumers from CE
   disassembly. Ghidra decompilation is the escalation path for a single
   consumer whose control flow CE cannot lay out; it is not the default step.
2. Trace the role-defining downstream use. For example, generic mask overlap is
   weaker than a branch whose tested UFunction flows into native invocation.
3. Decode complete layout candidates and preserve which sites prove which
   roles. Reject incomplete or cross-family tuples.
4. In Cheat Engine and the retained Object Snapshot, validate exact class,
   struct, property, enum, and function declarations; bounds/alignment; link
   closure; setup-offset results; Boolean encoding; enum orientation; and
   function-role distinctions.
5. Require exactly one complete layout. Do not select the candidate that closes
   the most roles when none closes all required roles.

### 8.6 GWorld

1. Use Cheat Engine to enumerate bounded direct RIP-relative store candidates in
   world-lifecycle code. Decompile each containing function in Ghidra to prove
   its lifecycle role. Preserve all store targets that fit the closed decoder;
   do not pick the most familiar address.
2. Scan and decode every direct-store target in Cheat Engine. Canonicalize sites only when
   they identify the same typed storage recipe.
3. In Cheat Engine, read each candidate storage using its decoded Raw/Xe recipe.
   Require the result to be the exact retained `World` identity.
4. Close World-to-Level ownership and the downstream actor-container/array
   invariants. Reject readable globals, stale worlds, and pointer-shaped values
   that do not close the retained graph. Apply the native-field procedure below
   when reflection leaves a gap or a second coordinate currently mirrors a
   reflected World member.

### 8.7 Unreflected native fields and compatibility mirrors

1. State the semantic role before searching. Recover the exact aggregate size
   and every reflected occupied interval, then enumerate only aligned qwords in
   their complement and any separately bounded native tail. Treat a generated
   padding region as a finite candidate envelope, never as proof of either
   uselessness or meaning.
2. Probe each bounded candidate with only the repository-supported Raw and
   current-Xe recipes. Preserve unreadable, noncanonical, decode-rejected, and
   structurally rejected candidates in the accounting.
3. Close the candidate through its role-specific grammar: exact retained
   GObjects identities where applicable, array Data/Count/Capacity bounds,
   pointer-element recipes, ownership, ordering, and required head or class
   identities. Use CE instruction width and Ghidra-decompiled consumers to prove
   recipe and downstream use when code evidence exists; a readable Cheat Engine
   value is not a role proof by itself.
4. When reflection already declares the role, keep that coordinate primary. An
   unreflected coordinate holding the same encrypted qword or decoded pointer is
   only a mirror candidate until the complete typed identity and recipe agree.
   Do not relabel the reflected field as stale from a same-state comparison.
5. Sample repeated stable frames and record state transitions separately. Test
   map travel, level streaming, teardown, and world/level recreation when the
   workflow claims an equivalent fallback. Until those transitions pass,
   publish only build-and-observed-state compatibility and label the remaining
   lifecycle states untested. Any divergence rejects equivalence and remains
   evidence rather than being normalized away.
6. Derive every downstream native edge independently. In particular, equality
   between primary and mirrored CurrentLevel payloads does not derive a
   Level-to-Actor-Container member. Require that edge to close its own bounded
   candidate envelope, pointer recipe, Actor-array grammar, exact retained Actor
   identities, and ownership/order predicates.
7. Require exactly one complete path after equivalent recipe aliases are
   normalized. Return missing when none closes and ambiguous when distinct paths
   remain. A familiar offset, equal qword, canonical pointer, or readable array
   is never sufficient alone.
8. Keep this procedure outside the Pattern Catalog unless an actual catalog
   locator family changed. Never add a member-offset AOB, numeric selector
   fallback, or external-consumer value as a semantic discovery input.

## 9. Promote or stop

Promote a family only when all gates are green:

1. static and live image identity agrees;
2. the semantic consumer is explained;
3. the AOB has a byte-level wildcard rationale;
4. Cheat Engine reports one complete bounded match set and every containing
   function has an accounted Ghidra decompilation;
5. the closed decoder handles every raw match;
6. aliases normalize by complete typed identity;
7. exactly one distinct candidate passes all live invariants;
8. positive and adversarial replay fixtures pass; and
9. authority-specific publication and rollback tests pass.

Update the Pattern Catalog only after those gates. Update Build-Pinned Authority
separately and only behind its complete reviewed identity conjunction. Never
allow a pinned value to seed or rescue the semantic route.

For a whole-build refresh, promote in this order:

1. close catalog decoders and live semantics;
2. run a successful semantic capture with generated offsets;
3. promote and freeze the reviewed pinned definition;
4. run the default pinned route without semantic/post-SDK flags; and
5. compare the two artifact sets at their shared SDK/build surfaces.

Choose `partial` when useful families close but the whole build does not. Choose
`blocked` for missing tool/image evidence, unsupported decoder grammar, or
unresolved ambiguity. Preserve the investigation either way.

## 10. Evidence capture

In the build-scoped research note, include:

- exact Ghidra instance/project/program and selected decompiler tool name;
- exact Cheat Engine process/module identity and read-only declaration;
- static/live PE and `.text` identity comparison;
- semantic anchor and complete consumer/data-flow explanation;
- candidate AOB plus fixed/wildcard rationale;
- all CE raw matches, bytes, disassembly, and containing static functions;
- decoder output for every match and alias normalization;
- bounded live probe observations and sample counts;
- accepted identity or explicit rejection/blocker;
- replay fixture paths and focused/full test results; and
- every rejected pattern or hypothesis worth preventing next time.

Summarize tool responses; do not paste unbounded dumps. Preserve enough raw
bytes and addresses in the build-scoped note or fixture to reproduce the
research, labeling all absolute addresses ephemeral.

Update this note after each closed family and after each semantic invariant
failure. On resume, continue from the last proven boundary rather than repeating
completed scans or live probes.
