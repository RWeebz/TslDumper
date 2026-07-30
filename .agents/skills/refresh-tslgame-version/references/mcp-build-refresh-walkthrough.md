# Ghidra MCP and Cheat Engine MCP build-refresh walkthrough

Use this procedure to rediscover TslGame build-sensitive facts. Do not copy a
previous build's RVA, member offset, key, transform, layout, or match index into
the new result. Old research may explain a semantic consumer and may confirm an
independently recovered result; it may not nominate or rank one.

## Contents

1. [Safety and authority](#1-safety-and-authority)
2. [Open and lock one build](#2-open-and-lock-one-build)
3. [Discover Ghidra MCP capabilities](#3-discover-ghidra-mcp-capabilities)
4. [Recover a candidate from static semantics](#4-recover-a-candidate-from-static-semantics)
5. [Build and cross-scan an AOB](#5-build-and-cross-scan-an-aob)
6. [Decode every match](#6-decode-every-match)
7. [Close the candidate with live semantics](#7-close-the-candidate-with-live-semantics)
8. [Family walkthroughs](#8-family-walkthroughs)
9. [Promote or stop](#9-promote-or-stop)
10. [Evidence capture](#10-evidence-capture)

## 1. Safety and authority

- Obtain a user-authorized static executable and a user-authorized running
  process. Obtain separate authorization before importing into or otherwise
  mutating a Ghidra project; access to the executable alone does not imply it.
- Keep Cheat Engine read-only. Use process/module enumeration, AOB scanning,
  disassembly, address information, protection queries, and memory reads only.
- Never call Cheat Engine tools for writes, allocation, injection, Auto
  Assembler, debugger control, pausing, code execution, or Lua evaluation.
- Treat every PID, virtual address, load base, and live pointer as ephemeral
  evidence. Record a module-relative RVA only in build-scoped research, never
  as semantic selection input.
- Treat Ghidra and Cheat Engine as independent research adapters. The Pattern
  Catalog enumerates typed candidates; repository decoders and exactly-one live
  semantic validation establish Current-Invocation Semantic Authority.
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

### 2.2 Open the matching static program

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

Use the capability-discovery procedure below to obtain Ghidra program-info,
memory-map, and byte-read tools. Record:

- program path and executable path;
- image base and image range;
- PE timestamp and `SizeOfImage`;
- `.text` name, RVA, size, and SHA-256;
- SHA-256 of the authorized static file; and
- the live module path, PID, base, and size.

Compare the Ghidra and Cheat Engine PE-header bytes and at least one candidate
code window byte-for-byte. Explain any mapped-image versus file-layout
difference. Do not proceed when the timestamp, image size, `.text` identity, or
inspected code bytes identify different builds.

## 3. Discover Ghidra MCP capabilities

Ghidra analysis tools are registered dynamically after connecting to an
instance. Never hardcode their names into this workflow. Search the connected
instance's catalog with short capability queries:

```text
mcp__ghidra_mcp__search_tools({query: "program info", limit: 10})
mcp__ghidra_mcp__search_tools({query: "memory blocks", limit: 10})
mcp__ghidra_mcp__search_tools({query: "read bytes", limit: 10})
mcp__ghidra_mcp__search_tools({query: "search bytes", limit: 10})
mcp__ghidra_mcp__search_tools({query: "instructions", limit: 10})
mcp__ghidra_mcp__search_tools({query: "decompile", limit: 10})
mcp__ghidra_mcp__search_tools({query: "references", limit: 10})
```

For each required capability:

1. Select the smallest read-only tool whose returned schema fits the task.
2. Load its group with `mcp__ghidra_mcp__load_tool_group` if the search result
   says it is not loaded.
3. Verify it with `mcp__ghidra_mcp__check_tools`.
4. Record the exact selected tool name and argument schema in the evidence note.
5. Use the returned schema exactly; do not guess argument names.

Require tools for program identity, memory blocks, byte reads, wildcard byte
search, instruction listing, decompilation, and incoming/outgoing references.
If `search_tools` returns no matches, first verify that `connect_instance`
succeeded. Stop rather than substituting remembered tool names.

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
3. Locate the new consumer independently. Prefer reference traversal,
   call-graph neighborhoods, stable strings or imports, repeated operand shape,
   and decompiler data flow. Use an old address only after independent recovery
   to measure relocation or confirm equivalence.
4. Inspect the complete containing function and all relevant callers/callees.
   A plausible isolated load, store, mask, or table is not a role proof.
5. Trace each candidate value from its load or computation to its immediate
   consumer. Record source register, width, signedness, transform order, branch
   control, RIP-relative target, and downstream use.
6. Find at least one rejection witness: a nearby instruction or function with a
   similar byte shape but the wrong data flow. This prevents overfitting the AOB
   to a single positive site.
7. Save the minimal static window that contains the role-defining data flow.

Use static decompilation to understand the function and instruction listings to
derive exact bytes. When they disagree, trust neither until the instruction
boundaries and types are corrected.

## 5. Build and cross-scan an AOB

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

### 5.2 Scan in Ghidra

Call the dynamically discovered wildcard byte-search tool against executable
memory blocks. Record the exact pattern, block scope, raw match count, every
match address, containing function, and instruction alignment. Inspect every
match with the selected instruction/decompiler tools.

### 5.3 Scan the live module

Use the same pattern, without converting it to a second syntax:

```text
mcp__cheatengine_mcp__aob_scan_module({
  module_name: "TslGame.exe",
  pattern: "<space-separated bytes and ?? wildcards>"
})
```

Do not use the `*_unique` variant as an acceptance shortcut. Paginate or refine
only when the returned result is explicitly truncated. For every match call:

```text
mcp__cheatengine_mcp__get_address_info({address: "<match>", include_modules: true, include_sections: true})
mcp__cheatengine_mcp__get_memory_protection({address: "<match>"})
mcp__cheatengine_mcp__disassemble({address: "<match>", count: <bounded instruction count>})
mcp__cheatengine_mcp__read_memory({address: "<match>", size: <exact candidate window>})
```

Require static/live match counts, RVAs, instruction boundaries, and bytes to
agree. Investigate a mismatch before changing the pattern.

When several families are ready, batch independent static searches and live AOB
scans in the same MCP round trip where the adapter permits it. Keep each
family's raw matches and decoder results separate in evidence.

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
   `target = next_instruction + sign_extended_displacement` in both disassembly
   views. This check audits the decoder; it does not replace it.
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

## 8. Family walkthroughs

### 8.1 XeDecrypt

1. In Ghidra, recover consumers that load or guard a callable routine through
   storage and then apply it to pointer-shaped values. Trace RIP-relative
   storage, optional keyed slots, key materialization, calling convention, and
   bounded function extent.
2. Reject zero-filled/repeated tables and bare prologues that lack the consumer
   relationship. Treat data signatures as navigation only.
3. Cross-scan the consumer AOB, decode every storage/ABI candidate, and
   canonicalize aliases only when routine entry points, keyed roles, ABI shape,
   and executable extent agree.
4. In Cheat Engine, read storage and routine bytes, confirm executable
   protection, and exercise deterministic inverse/round-trip behavior through
   the repository's bounded decrypt-copy validator.
5. Accept one routine family, not one arbitrary storage site.

### 8.2 GNames

1. In Ghidra, recover FName accessors or constructors whose data flow exposes
   ordered root dereferences, count/chunk relationships, and entry lookup. Trace
   the complete root recipe rather than one intermediate global.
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
   not promote a build-pinned width until Ghidra's consumer operand size agrees.
7. Resolve samples across multiple chunks through the decoded entry layout.
   Require valid headers/payloads and independent Unreal anchors including
   `None`; printability alone is not acceptance.
8. Add a replay whose valid low dword counts have nonzero adjacent padding.
   Require the 4-byte recipe to complete and an accidental 8-byte read to reject
   the poisoned field.
9. Normalize duplicate consumers only when their full root recipe and live pool
   identity agree.

### 8.3 GObjects

1. In Ghidra, start from consumers that decode a UObject InternalIndex and
   compare it with a global count. Trace the coherent nearby array storage,
   count/capacity relationship, and item access; do not combine globals from
   unrelated functions.
2. Decode array storage and count relationships from every matching site.
3. In Cheat Engine, validate bounded count/capacity, readable item geometry,
   pointer decoding, and several distributed slots.
4. For each sampled non-null UObject, require decoded InternalIndex equal to
   its slot and retain exact pointer membership. Continue into class, name, and
   outer invariants before accepting the registry candidate.

### 8.4 UObjectLayout

1. In Ghidra, recover repeated UObject consumers for InternalIndex, Class,
   FName index/number, Outer, flags, object size, and every transform. Follow
   each decoded field to its role-specific consumer; adjacency is insufficient.
2. Construct one coherent layout tuple per consumer family. Never build a
   cross-product from individually plausible offsets or transforms.
3. In Cheat Engine, apply each tuple to several exact GObjects members spread
   across the registry. Require slot/index agreement, name resolution, class
   closure, and acyclic outer chains.
4. Use same-base/varying-number cohorts and downstream FName word ordering to
   distinguish name index from number. Reject a field merely resembling an old
   decoder output.

### 8.5 ReflectionLayout

1. Classify the current reflection ABI before decoding member roles. In Ghidra,
   recover coherent aggregate link walks, property link/setup-offset consumers,
   enum-name consumers, Boolean encoding, and native-dispatch FunctionFlags
   consumers.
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

1. In Ghidra, recover world-lifecycle code and enumerate its direct
   RIP-relative stores. Preserve all store targets that fit the closed decoder;
   do not pick the most familiar address.
2. Cross-scan and decode every direct-store target. Canonicalize sites only when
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
   identities. Use Ghidra consumers to prove width, recipe, and downstream use
   when such code evidence exists; a readable Cheat Engine value is not a role
   proof by itself.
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
4. both tools report accounted match sets;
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

- exact Ghidra instance/project/program and selected dynamic tool names;
- exact Cheat Engine process/module identity and read-only declaration;
- static/live PE and `.text` identity comparison;
- semantic anchor and complete consumer/data-flow explanation;
- candidate AOB plus fixed/wildcard rationale;
- all static/live raw matches and containing functions;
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
