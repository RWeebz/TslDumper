# Graph Report - Dumper  (2026-07-25)

## Corpus Check
- 152 files · ~204,126 words
- Verdict: corpus is large enough that graph structure adds value.

## Summary
- 2663 nodes · 6540 edges · 149 communities (141 shown, 8 thin omitted)
- Extraction: 100% EXTRACTED · 0% INFERRED · 0% AMBIGUOUS · INFERRED: 12 edges (avg confidence: 0.8)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `fd287791`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- Actor Array Discovery
- Bootstrap Discovery
- Process Memory Transport
- Offset Generation
- Driver Memory Operations
- C++ SDK Emission
- SDK Dump Replay
- Terminal User Interface
- Decryption Support
- Pattern Bootstrap Scanning
- sdk_runtime.rs
- Engine Runtime Discovery
- GNames Registry Discovery
- SDK Runtime Capture
- Command Line Interface
- Bootstrap Evidence Models
- Capture Aggregation
- Runtime Provenance
- Runtime Offset Encoding
- Game Version Detection
- PE Image Dumping
- Architecture Decisions
- gworld.rs
- Pipeline Progress
- Artifact Output
- GWorld Discovery
- gworld.rs
- Formatting Helpers
- Issue Tracking
- Triage Label Vocabulary
- Fail-Closed Results
- HTML Report Format
- Decision
- FakeMemory
- template.sh
- Decision
- game_version.rs
- Decision
- Option
- Decision
- Dumper domain context and offset-authority policy
- pe_dumper.rs
- SdkSnapshot
- Single-pass, profile-driven SDK dump
- CaptureId
- Diagnosing Bugs
- Option
- Steps
- Test-Driven Development
- Process
- discover_fixture_ownership
- Steps
- wayfinder/SKILL.md
- For each issue the user raises
- provenance
- Ask Matt
- Workflow
- Migrate to Shoehorn
- Obsidian Vault
- Steps
- Scaffold Exercises
- to-spec/SKILL.md
- graphify reference: extra exports and benchmark
- Q: Fix all current git pre-commit errors
- Process
- request-refactor-plan/SKILL.md
- <Questionnaire title>
- writing-shape/SKILL.md
- Ubiquitous Language
- Process
- SDK model authority for reflected offsets
- Domain Docs
- Agent skills
- writing-beats/SKILL.md
- graphify reference: query, path, explain
- C++ SDK as the primary automatic output
- Pattern-assisted current-invocation bootstrap discovery
- ADR 0012: Schema 6 persists complete UObject and reflection recipes
- loop-me/SKILL.md
- Schema 5 requires pre-consumption bootstrap evidence
- Issue Tracker
- hitl-loop.template.sh
- GLOSSARY.md Format
- writing-fragments/SKILL.md
- graphify reference: add a URL and watch a folder
- graphify reference: commit hook and native CLAUDE.md integration
- graphify reference: incremental update and cluster-only
- Interactive offset onboarding via `sig-review`
- SDK dump via `sdk-dump` subcommand ported from TslDumper
- graphify reference: GitHub clone and cross-repo merge
- graphify reference: transcribe video and audio
- Q: What Unreal Engine version does the current Tsl/TslGame target use, and can UE 4.23 be confirmed?
- block-dangerous-git.sh
- extraction-spec.md
- agents/triage-labels.md
- pre-commit
- README.md
- Q: Assess current Dumper against ADR 0007 and confirm the Unreal Engine version used by TslGame
- Q: How should Dumper architecturally find GNames, GObjects, FNamePool-like layouts, and decryption while using TslDumper patterns without blind implementation?
- Q: Where should production AOB discovery meet Ghidra and Cheat Engine research while preserving exactly-once capture?
- Q: Where should a runtime-loaded YAML PatternCatalog enter production capture?
- CONTEXT.md
- .new
- discover_fixture_ownership
- discover_component_transform
- provenance
- engine.rs
- CaptureId
- Production bootstrap AOB research: `XeDecrypt` and `GNames`
- Canonical terms
- `GNames`
- First-milestone live acceptance procedure
- First-milestone reflection and runtime acceptance boundary
- RuntimeDiscoveryRecord
- Q: Okay thats for GNames, what about UWorld?
- Q: Continue the Dumper handoff with research and architectural analysis before confirming the full pipeline.
- Q: Where should production AOB discovery meet live Ghidra and Cheat Engine evidence for current XeDecrypt and GNames?
- Q: Trace the full Dumper pipeline from live discovery and GObjects/reflection walking through SDK and generated offsets, then run it elevated to locate the blocker.
- PointerDecrypt
- Q: How do XeDecrypt Pattern Catalog candidates flow into patched-bytecode execution and LiveCapture acceptance?
- Q: As based on the C:/Users/erdha/AppData/Local/Temp/dumper-handoff-dufWiD.md; we haven't test the pipeline from running the dumper. Lets run it and elevate it run as admin
- ADR 0014: Make exact-identity build-pinned SDK capture the default
- Bounded current-build discovery procedure
- GNamesXeKey
- Q: Based on these evidence, why it is showing error? Why can't we have a simple implementation from ../reference/TslDumper; perhaps it does not need many offsets?
- Q: Based on the handoff, should GObjects ambiguity be solved by the offset-generator TUI with CRUD and alias naming?
- Q: What is the percentage of our progress to solve this? Also what are we are kinda fighting for?
- Pattern-assisted current-invocation bootstrap discovery
- Q: What is the simplest way to make default run use a build-pinned current-build SDK path while preserving the existing semantic-discovery pipeline behind an explicit flag, and where are the CLI, capture, and test seams?
- ModuleIdentity
- sha256.rs
- XorKeyDecrypt
- SelectionStatus
- PlainGNamesHeapDecrypt
- ExecutableSection
- .load
- First-milestone reflection and runtime acceptance boundary

## God Nodes (most connected - your core abstractions)
1. `MemoryReader` - 97 edges
2. `PointerDecrypt` - 87 edges
3. `CapturedModule` - 75 edges
4. `ObjectSnapshot` - 63 edges
5. `SdkSnapshot` - 55 edges
6. `FakeMemory` - 45 edges
7. `GNames` - 44 edges
8. `Ue4Layout` - 43 edges
9. `TuiState` - 42 edges
10. `RuntimeDiscoveryRecord` - 40 edges

## Surprising Connections (you probably didn't know these)
- `xe_step()` --references--> `GNamesXeStep`  [EXTRACTED]
  src/pinned_sdk.rs → src/engine.rs
- `exact_identity_mismatch_performs_no_pinned_memory_reads()` --calls--> `NoReadMemory`  [INFERRED]
  src/pinned_sdk.rs → src/live_capture.rs
- `current_locator_sections()` --references--> `ExecutableSection`  [EXTRACTED]
  src/gnames_replay.rs → src/bootstrap.rs
- `capture_single_pass()` --references--> `WritableSection`  [EXTRACTED]
  src/sdk_runtime.rs → src/bootstrap.rs
- `CapturedModule` --references--> `ModuleIdentity`  [EXTRACTED]
  src/bootstrap.rs → src/engine.rs

## Import Cycles
- None detected.

## Communities (149 total, 8 thin omitted)

### Community 0 - "Actor Array Discovery"
Cohesion: 0.07
Nodes (66): catalog_entry(), gworld_record(), append_keyed_call(), catalog_rejects_duplicate_ids_unknown_kinds_and_decoder_mismatches(), catalog_rejects_static_or_executable_shapes_before_any_capture(), complete_catalog(), decode_all_canonicalizes_equivalent_rip_targets_across_sites(), decode_bounded_gnames_root_recipes() (+58 more)

### Community 1 - "Bootstrap Discovery"
Cohesion: 0.06
Nodes (45): HANDLE, AttachedProcess, batch_ranges(), capture_ranges_deduplicates_equal_live_reads(), CapturedRanges, CapturedRead, configure_compute_workers(), CountingMemory (+37 more)

### Community 2 - "Process Memory Transport"
Cohesion: 0.08
Nodes (72): actor_array_path_generates_separate_pointer_and_array_components(), add_bootstrap_outputs(), add_decoder_function(), add_runtime_constant(), catalog_and_rust_have_exact_name_value_bijection_and_fixed_labels(), classify_manifest(), decoder_provenance_comment(), duplicate_exact_declarations_are_ambiguous_even_when_numbers_match() (+64 more)

### Community 3 - "Offset Generation"
Cohesion: 0.09
Nodes (48): command_name(), command_scoped_read_memory_v2_uses_a_fresh_connection_and_returns_classified_result(), complete_page_walk_round_trip_covers_resident_4k_2m_and_1g_mappings(), concurrent_page_table_change_retry_count_and_failing_level_are_preserved(), decoded(), deterministic_demand_zero_page_captures_all_non_resident_evidence(), deterministic_resident_4k_page_walk_captures_all_paging_evidence(), deterministic_untouched_page_becomes_readable_after_target_touch() (+40 more)

### Community 4 - "Driver Memory Operations"
Cohesion: 0.08
Nodes (51): SdkModel, Sized, aggregate_order_places_local_dependencies_before_consumers(), cpp_enum_name(), cpp_identifiers(), cpp_type_name(), decode_address_selected_property_offset(), decode_optional_pointer_with() (+43 more)

### Community 5 - "C++ SDK Emission"
Cohesion: 0.05
Nodes (93): object_read_failure(), object_walk_entry(), ObjectInfo, ObjectSnapshot, ObjectWalkEntry, ObjectWalkStatus, HashMap, Into (+85 more)

### Community 6 - "SDK Dump Replay"
Cohesion: 0.09
Nodes (46): AtomicBool, JoinHandle, capture_and_emit_from_module(), capture_and_emit_replay(), command_scoped_driver_sdk_dump_replay(), compact_driver_fixture(), current_build_fixture(), current_build_module() (+38 more)

### Community 7 - "Terminal User Interface"
Cohesion: 0.10
Nodes (32): CrosstermBackend, Frame, KeyCode, Rect, AliasAction, automatic_discoveries_are_visible_but_not_editable_selections(), BrowserRow, draw() (+24 more)

### Community 8 - "Decryption Support"
Cohesion: 0.15
Nodes (14): CaptureRequest, deferred_omissions_do_not_block_but_a_required_omission_does(), first_milestone_requires_only_included_runtime_results(), OptionalCapability, OutputProfile, ProfileRequirements, requested_deferred_capabilities_are_visible_typed_omissions(), BTreeSet (+6 more)

### Community 9 - "Pattern Bootstrap Scanning"
Cohesion: 0.05
Nodes (40): Branch, Co-location, Cognitive Load, Completion Criterion, Context Load, Context Pointer, Description, Duplication (+32 more)

### Community 10 - "sdk_runtime.rs"
Cohesion: 0.07
Nodes (58): append_gnames_keyed_call(), bind_runtime_dependencies(), current_schema_replay(), current_schema_replay_accepts_zero_only_fname_number_cohort(), current_schema_replay_collapses_runtime_equivalent_gobjects_key_recipes(), current_schema_replay_crosses_sdk_json_then_runtime_reattach_gate(), current_schema_replay_ignores_untyped_reflection_member_prefixes(), current_schema_replay_rejects_distinct_xedecrypt_routine_identities() (+50 more)

### Community 11 - "Engine Runtime Discovery"
Cohesion: 0.07
Nodes (52): OsString, capture_and_emit(), capture_failure_bundle_preserves_the_original_error_and_phase_authority(), CaptureArgs, CapturePhase, Cli, Commands, implicit_and_explicit_run_select_the_pinned_mode_without_a_catalog() (+44 more)

### Community 12 - "GNames Registry Discovery"
Cohesion: 0.11
Nodes (17): Evidence record, GNames, GObjects, GWorld, Pattern Catalog family checklist, ReflectionLayout, Semantic closure by family, UObjectLayout (+9 more)

### Community 13 - "SDK Runtime Capture"
Cohesion: 0.06
Nodes (30): Before exploring, read these, Domain Docs, File structure, Flag ADR conflicts, Use the glossary's vocabulary, Conventions, Issue tracker: GitHub, Pull requests as a triage surface (+22 more)

### Community 14 - "Command Line Interface"
Cohesion: 0.13
Nodes (33): ResolvedBootstrap, capture(), capture_single_pass(), complete_gnames_stage(), complete_gobjects_stage(), complete_reflection_layout_stage(), CompletedGNamesStage, CompletedGObjectsStage (+25 more)

### Community 15 - "Bootstrap Evidence Models"
Cohesion: 0.12
Nodes (23): AtomicU64, c_void, KeyedXeDecryptFn, capture_keyed_shellcode(), DefaultXeDecryptAbi, DefaultXeDecryptFn, is_canonical_user_address(), keyed_default_storage_uses_the_keyed_call_abi() (+15 more)

### Community 16 - "Capture Aggregation"
Cohesion: 0.06
Nodes (29): Bad agent brief, Behavioral, not procedural, Complete acceptance criteria, Durability over precision, Examples, Explicit scope boundaries, Good agent brief (bug), Good agent brief (enhancement) (+21 more)

### Community 17 - "Runtime Provenance"
Cohesion: 0.07
Nodes (27): 1. State the question, 2. Pick the language, 3. Isolate the logic in a portable module, 4. Build the smallest TUI that exposes the state, 5. Make it runnable in one command, 6. Hand it over, 7. Capture the answer and the prototype, Anti-patterns (+19 more)

### Community 18 - "Runtime Offset Encoding"
Cohesion: 0.10
Nodes (21): 2026-07-24 implementation update: SDK-first runtime reattachment, Acceptance gaps and limitations, Actor-container branch, Actor schema and validator do not fit the live shape, Authority boundary, Consumer contract reconciliation, External/Dumper meaning mismatch, GameInstance/LocalPlayers/PlayerController-shaped branch (+13 more)

### Community 19 - "Game Version Detection"
Cohesion: 0.07
Nodes (25): Learning Record Format, Numbering, Optional sections, Supersession, Template, What does _not_ qualify, When to write a learning record, MISSION.md Format (+17 more)

### Community 20 - "PE Image Dumping"
Cohesion: 0.18
Nodes (22): accepts_single_and_double_question_mark_wildcards_identically(), capture_executable_sections(), captured_module_from_image(), current_build_fixture_resolves_all_three_embedded_locators(), decode_pattern_candidates(), decode_rip_relative_target(), decoded_catalog_deduplicates_sites_by_complete_candidate(), decoded_catalog_keeps_distinct_key_immediates_ambiguous() (+14 more)

### Community 21 - "Architecture Decisions"
Cohesion: 0.11
Nodes (32): complete_walk_accounts_for_every_reported_name_id(), current_build_definition_decodes_the_verified_root_metadata_and_entry_header(), CurrentBuildDecrypt, decompose_index(), empty_name_walk_entry(), GNames, GNamesDereferenceEvidence, GNamesInitializationEvidence (+24 more)

### Community 22 - "gworld.rs"
Cohesion: 0.29
Nodes (14): component_velocity_discovers_one_common_two_epoch_member_with_moving_and_stationary_samples(), component_velocity_equal_semantic_members_remain_ambiguous(), component_velocity_follows_member_relocation_without_oracle_input(), component_velocity_omits_when_no_vector_agrees_with_temporal_displacement(), component_velocity_rejects_a_stale_actor_component_identity(), component_velocity_rejects_insufficient_or_unbounded_elapsed_time(), component_velocity_rejects_root_component_identity_change_between_epochs(), component_velocity_reports_read_failed_for_an_incomplete_epoch() (+6 more)

### Community 23 - "Pipeline Progress"
Cohesion: 0.08
Nodes (24): For /graphify add and --watch, For /graphify query, For the commit hook and native CLAUDE.md integration, For --update and --cluster-only, /graphify, Honesty Rules, Interpreter guard for subcommands, Part A - Structural extraction for code files (+16 more)

### Community 24 - "Artifact Output"
Cohesion: 0.09
Nodes (21): 1. In-process, 2. Local-substitutable, 3. Remote but owned (Ports & Adapters), 4. True external (Mock), Deepening, Dependency categories, Seam discipline, Testing strategy: replace, don't layer (+13 more)

### Community 25 - "GWorld Discovery"
Cohesion: 0.14
Nodes (29): ActorArrayCandidate, array_layout_candidates(), decode_pointer(), discover_actor_array_candidate(), discover_actor_array_from_world(), discover_world_ownership(), is_canonical_user_address(), is_exact_instance() (+21 more)

### Community 26 - "gworld.rs"
Cohesion: 0.13
Nodes (22): HashSet, WritableSection, catalog_route_uses_only_authorized_direct_store_targets_without_writable_fallback(), decoded_worlds(), discover(), discover_from_catalog(), duplicate_pattern_sites_for_one_storage_do_not_create_ambiguity(), GWorldDiscovery (+14 more)

### Community 27 - "Formatting Helpers"
Cohesion: 0.09
Nodes (19): ADR Format, Numbering, Optional sections, Template, What qualifies, When to offer an ADR, CONTEXT.md Format, Rules (+11 more)

### Community 28 - "Issue Tracking"
Cohesion: 0.11
Nodes (12): Into, String, unsupported_optional_record(), CaptureId, crate::engine::BitMix64, property(), Default, From (+4 more)

### Community 29 - "Triage Label Vocabulary"
Cohesion: 0.15
Nodes (18): aggregate(), property(), property(), selector_for(), AggregateKind, Artifacts, BoundaryKind, NormalizedType (+10 more)

### Community 30 - "Fail-Closed Results"
Cohesion: 0.29
Nodes (7): closes_to_gobjects_slot(), has_acyclic_outer_chain(), has_metaclass_closure(), probe_plain_uobject_tuples(), probe_uobject_layout(), SemanticUObjectTuple, verified_tsl_uobject_tuple()

### Community 31 - "HTML Report Format"
Cohesion: 0.10
Nodes (18): Call-graph collapse, Candidate card, Cross-section (good for layered shallowness), Diagram patterns, Hand-built boxes-and-arrows (when Mermaid's layout fights you), Header, HTML Report Format, Mass diagram (good for "interface as wide as implementation") (+10 more)

### Community 32 - "Decision"
Cohesion: 0.10
Nodes (19): 10. DecryptCIndex discovery model, 11. Provenance and repair, 1. Scope and output boundary, 2. Self-derived build profiles, 3. Signature and AOB policy, 4. Atomic live probing, 5. Persistent configuration and resolved state, 6. Offset Workbench TUI (+11 more)

### Community 33 - "FakeMemory"
Cohesion: 0.15
Nodes (24): actor_array_path_keeps_the_pointer_boundary_typed(), closed_models_reject_unknown_fields(), DecryptValue, false_boolean_and_zero_layout_members_are_preserved(), fixture(), GObjectsValue, later_walk_success_cannot_retroactively_authorize_gnames_bootstrap(), malformed_duplicate_identities_and_unsupported_schema_are_rejected() (+16 more)

### Community 34 - "template.sh"
Cohesion: 0.22
Nodes (16): ask(), ask_secret(), banner(), _clear(), finish(), note(), open_url(), pause() (+8 more)

### Community 35 - "Decision"
Cohesion: 0.11
Nodes (18): 10. TslDumper is a read-only behavioral oracle, 1. Progress and terminal outcomes are separate, 2. Normal process memory is the default Dumper transport, 3. Live reads and local checking have a hard boundary, 4. GNames validation is a complete walk, 5. Every finalist receives a complete GObjects Walk, 6. Capture epochs prevent mixed live state, 7. Parallelism is bounded and deterministic (+10 more)

### Community 36 - "game_version.rs"
Cohesion: 0.23
Nodes (16): detect_from_memory(), detects_current_live_tslgame_version_through_driver(), extend_version_scan(), find_rdata_section(), find_version_markers(), is_version_char(), parse_version_at(), read_u16() (+8 more)

### Community 37 - "Decision"
Cohesion: 0.11
Nodes (17): 10. Cleanup and repository boundary, 1. Product and command surface, 2. Reference-style bootstrap scanning, 3. Memory and traversal, 4. TslDumper-compatible SDK output, 5. SDK index boundary, 6. Offset Generator scope, 7. Selection manifest and generated Rust (+9 more)

### Community 38 - "Option"
Cohesion: 0.17
Nodes (12): Cheat Engine live semantic closure, Comparison index closes through retained GNames, Exact current-build programs, Ghidra consumer and data-flow evidence, Locked invocation identity, Non-zero number behavior, `OBJECT_ID_2` must remain separate, Production acceptance boundary (+4 more)

### Community 39 - "Decision"
Cohesion: 0.12
Nodes (16): 1. Production authority is closed, 2. Bootstrap is independent semantic discovery, 3. Reflection authority means exact declaration identity, 4. Native offsets use bounded post-walk semantics, 5. Discovery is fail-closed and omission is explicit, 6. Every emitted value has machine-readable provenance, 7. Known values are test/debug oracles only, 8. Tests prove semantic authority (+8 more)

### Community 40 - "Dumper domain context and offset-authority policy"
Cohesion: 0.06
Nodes (33): 1. Bootstrap Semantic Discovery, 2. GObjects Reflection, 3. Runtime Semantic Discovery, Build-Pinned SDK Capture, Candidate accounting and ambiguity, Canonical terms, Capability and encrypted-code independence, Contributor checklist (+25 more)

### Community 41 - "pe_dumper.rs"
Cohesion: 0.24
Nodes (11): parse_sections(), PeDumper, PeDumper<'a, M>, read_u16(), read_u32(), M, Path, Result (+3 more)

### Community 42 - "SdkSnapshot"
Cohesion: 0.11
Nodes (19): 1. UObject `NamePrivate` / FName field decoding, 2026-07-24 reflection-layout promotion update, 2026-07-25 SetupOffset / V3 promotion update, 2. FName component semantics, 3. GNames/FNameEntry decoding, 4. Class pointer decoding, 5. Outer pointer decoding, Acceptance invariants (+11 more)

### Community 43 - "Single-pass, profile-driven SDK dump"
Cohesion: 0.13
Nodes (15): 1. Normal runtime is one linear pipeline, 2. Profiles are exact and manually maintained, 3. Memory transport is explicit, 4. PE Dump and machine-readable output are optional, 5. Traversal errors are reported without restarting the walk, 6. Discovery tooling is outside normal SDK generation, Acceptance criteria, Accepted operational baseline (+7 more)

### Community 44 - "CaptureId"
Cohesion: 0.18
Nodes (11): Archived v2607 target identity is not an engine version, Compiled version records, Conclusion, Consequences for Dumper, Direct engine-version evidence in the archived v2607 image, Embedded metadata strings, Historical TslDumper evidence, Limitations and next proof step (+3 more)

### Community 45 - "Diagnosing Bugs"
Cohesion: 0.14
Nodes (13): Completion criterion — a tight loop that goes red, Diagnosing Bugs, Minimise, Non-deterministic bugs, Phase 1 — Build a feedback loop, Phase 2 — Reproduce + minimise, Phase 3 — Hypothesise, Phase 4 — Instrument (+5 more)

### Community 46 - "Option"
Cohesion: 0.16
Nodes (19): RuntimeDiscoveryOutcome, dependency(), automatic_bootstrap_provenance(), GeneratedProvenance, runtime_dependency(), BootstrapDiscoveryId, CandidateAccounting, DiscoveryDependency (+11 more)

### Community 47 - "Steps"
Cohesion: 0.15
Nodes (12): 1. Detect package manager, 2. Install dependencies, 3. Initialize Husky, 4. Create `.husky/pre-commit`, 5. Create `.lintstagedrc`, 6. Create `.prettierrc` (if missing), 7. Verify, 8. Commit (+4 more)

### Community 48 - "Test-Driven Development"
Cohesion: 0.15
Nodes (10): Designing for Mockability, When to Mock, Anti-patterns, Rules of the loop, Seams — where tests go, Test-Driven Development, What a good test is, Bad Tests (+2 more)

### Community 49 - "Process"
Cohesion: 0.15
Nodes (12): 1. Gather context, 2. Explore the codebase (optional), 3. Draft vertical slices, 4. Quiz the user, 5. Publish the tickets to the configured tracker, Acceptance criteria, Blocked by, <NN> — <Ticket title> (+4 more)

### Community 50 - "discover_fixture_ownership"
Cohesion: 0.12
Nodes (16): Build identity, Class closure, Cross-check against supplied working constants, Current-build accounting, Evidence ledger, Existing direct-store pattern, Ghidra readers, GObjects membership and internal index (+8 more)

### Community 51 - "Steps"
Cohesion: 0.17
Nodes (11): 1. Detect the environment, 2. Install dependency-cruiser, 3. Write the config, 4. Wire it into the checks, 5. Scaffold the example package, 6. Prove the rules bite, 7. Document the convention, Notes (+3 more)

### Community 52 - "wayfinder/SKILL.md"
Cohesion: 0.17
Nodes (11): Chart the map, Fog of war, Invocation, Out of scope, Plan, don't do, Refer by name, The Map, The map body (+3 more)

### Community 53 - "For each issue the user raises"
Cohesion: 0.18
Nodes (10): 1. Listen and lightly clarify, 2. Explore the codebase in the background, 3. Assess scope: single issue or breakdown?, 4. File the GitHub issue(s), 5. Continue the session, For a breakdown (multiple issues), For a single issue, For each issue the user raises (+2 more)

### Community 54 - "provenance"
Cohesion: 0.33
Nodes (6): Commands, Current implementation status, Current target and Unreal Engine lineage, Discovery authority, Dumper, Operational SDK Baseline

### Community 55 - "Ask Matt"
Cohesion: 0.20
Nodes (9): Ask Matt, Codebase health, Context hygiene, Crossing sessions, On-ramps, Precondition, Standalone, The main flow: idea → ship (+1 more)

### Community 56 - "Workflow"
Cohesion: 0.20
Nodes (9): 1. Gather Requirements, 2. Generate Designs (Parallel Sub-Agents), 3. Present Designs, 4. Compare Designs, 5. Synthesize, Anti-Patterns, Design an Interface, Evaluation Criteria (+1 more)

### Community 57 - "Migrate to Shoehorn"
Cohesion: 0.20
Nodes (9): `as Type` → `fromPartial()`, `as unknown as Type` → `fromAny()`, Install, Large objects with few needed properties, Migrate to Shoehorn, Migration patterns, When to use each, Why shoehorn? (+1 more)

### Community 58 - "Obsidian Vault"
Cohesion: 0.20
Nodes (9): Create a new note, Find index notes, Find related notes, Linking, Naming conventions, Obsidian Vault, Search for notes, Vault location (+1 more)

### Community 60 - "Steps"
Cohesion: 0.22
Nodes (8): 1. Ask scope, 2. Copy the hook script, 3. Add hook to settings, 4. Ask about customization, 5. Verify, Setup Git Guardrails, Steps, What Gets Blocked

### Community 61 - "Scaffold Exercises"
Cohesion: 0.22
Nodes (8): Directory naming, Example: stubbing from a plan, Exercise variants, Lint rules summary, Moving/renaming exercises, Required files, Scaffold Exercises, Workflow

### Community 62 - "to-spec/SKILL.md"
Cohesion: 0.22
Nodes (8): Further Notes, Implementation Decisions, Out of Scope, Problem Statement, Process, Solution, Testing Decisions, User Stories

### Community 63 - "graphify reference: extra exports and benchmark"
Cohesion: 0.22
Nodes (8): graphify reference: extra exports and benchmark, Step 6b - Wiki (only if --wiki flag), Step 7 - Neo4j export (only if --neo4j or --neo4j-push flag), Step 7a - FalkorDB export (only if --falkordb or --falkordb-push flag), Step 7b - SVG export (only if --svg flag), Step 7c - GraphML export (only if --graphml flag), Step 7d - MCP server (only if --mcp flag), Step 8 - Token reduction benchmark (only if total_words > 5000)

### Community 64 - "Q: Fix all current git pre-commit errors"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Fix all current git pre-commit errors, Source Nodes

### Community 65 - "Process"
Cohesion: 0.25
Nodes (7): 1. Pin the fixed point, 2. Identify the spec source, 3. Identify the standards sources, 4. Spawn both sub-agents in parallel, 5. Aggregate, Process, Why two axes

### Community 66 - "request-refactor-plan/SKILL.md"
Cohesion: 0.25
Nodes (7): Commits, Decision Document, Further Notes (optional), Out of Scope, Problem Statement, Solution, Testing Decisions

### Community 67 - "<Questionnaire title>"
Cohesion: 0.25
Nodes (7): Anything else?, Context, Document structure, How to answer, <Questionnaire title>, <Theme heading>, What load is the system expected to handle at launch?

### Community 68 - "writing-shape/SKILL.md"
Cohesion: 0.25
Nodes (7): Conversational feel, Format arguments to actually have, Grounding, Out of scope, Pulling from the pile, The loop, Writing rhythm

### Community 69 - "Ubiquitous Language"
Cohesion: 0.29
Nodes (6): Example dialogue, Output Format, Process, Re-running, Rules, Ubiquitous Language

### Community 70 - "Process"
Cohesion: 0.29
Nodes (6): 1. Scope the procedure, 2. Map each stage's journey, 3. Author the wizard, 4. Verify and hand off, Process, Wizard

### Community 71 - "SDK model authority for reflected offsets"
Cohesion: 0.29
Nodes (6): Consequences, Considered Options, Context, Decision, SDK model authority for reflected offsets, Supersedes

### Community 72 - "Domain Docs"
Cohesion: 0.29
Nodes (6): ADRs, Before Exploring, Consumer Rules, Domain Docs, Layout, Normative Context and Glossary

### Community 73 - "Agent skills"
Cohesion: 0.33
Nodes (5): Agent skills, Domain docs, graphify, Issue tracker, Triage labels

### Community 74 - "writing-beats/SKILL.md"
Cohesion: 0.33
Nodes (5): Ending the journey, Grounding, Pulling from the pile, What is a beat, Writing rhythm

### Community 75 - "graphify reference: query, path, explain"
Cohesion: 0.33
Nodes (5): For /graphify explain, For /graphify path, graphify reference: query, path, explain, Step 0 — Constrained query expansion (REQUIRED before traversal), Step 1 — Traversal

### Community 76 - "C++ SDK as the primary automatic output"
Cohesion: 0.33
Nodes (5): C++ SDK as the primary automatic output, Consequences, Context, Decision, Supersedes

### Community 77 - "Pattern-assisted current-invocation bootstrap discovery"
Cohesion: 0.16
Nodes (13): Duration, completed_counter_is_one_hundred_but_has_no_implicit_outcome(), incomplete_progress_never_rounds_to_one_hundred_percent(), PipelineStage, progress_report(), ProgressReport, Display, Drop (+5 more)

### Community 78 - "ADR 0012: Schema 6 persists complete UObject and reflection recipes"
Cohesion: 0.33
Nodes (5): ADR 0012: Schema 6 persists complete UObject and reflection recipes, Consequences, Context, Decision, Status

### Community 79 - "loop-me/SKILL.md"
Cohesion: 0.40
Nodes (4): Definition of done, The loop lens, The workspace, Vocabulary

### Community 80 - "Schema 5 requires pre-consumption bootstrap evidence"
Cohesion: 0.40
Nodes (4): Consequences, Context, Decision, Schema 5 requires pre-consumption bootstrap evidence

### Community 81 - "Issue Tracker"
Cohesion: 0.40
Nodes (4): Conventions, Frontmatter, Issue Tracker, Publishing and Fetching

### Community 82 - "hitl-loop.template.sh"
Cohesion: 0.83
Nodes (3): capture(), hitl-loop.template.sh script, step()

### Community 83 - "GLOSSARY.md Format"
Cohesion: 0.50
Nodes (3): GLOSSARY.md Format, Rules, Structure

### Community 84 - "writing-fragments/SKILL.md"
Cohesion: 0.50
Nodes (3): File format, What is a fragment, Writing rhythm

### Community 85 - "graphify reference: add a URL and watch a folder"
Cohesion: 0.50
Nodes (3): For /graphify add, For --watch, graphify reference: add a URL and watch a folder

### Community 86 - "graphify reference: commit hook and native CLAUDE.md integration"
Cohesion: 0.50
Nodes (3): For git commit hook, For native CLAUDE.md integration, graphify reference: commit hook and native CLAUDE.md integration

### Community 87 - "graphify reference: incremental update and cluster-only"
Cohesion: 0.50
Nodes (3): For --cluster-only, For --update (incremental re-extraction), graphify reference: incremental update and cluster-only

### Community 88 - "Interactive offset onboarding via `sig-review`"
Cohesion: 0.50
Nodes (3): Consequences, Considered Options, Interactive offset onboarding via `sig-review`

### Community 89 - "SDK dump via `sdk-dump` subcommand ported from TslDumper"
Cohesion: 0.50
Nodes (3): Consequences, Considered Options, SDK dump via `sdk-dump` subcommand ported from TslDumper

### Community 92 - "Q: What Unreal Engine version does the current Tsl/TslGame target use, and can UE 4.23 be confirmed?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What Unreal Engine version does the current Tsl/TslGame target use, and can UE 4.23 be confirmed?, Source Nodes

### Community 109 - "Q: Assess current Dumper against ADR 0007 and confirm the Unreal Engine version used by TslGame"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Assess current Dumper against ADR 0007 and confirm the Unreal Engine version used by TslGame, Source Nodes

### Community 110 - "Q: How should Dumper architecturally find GNames, GObjects, FNamePool-like layouts, and decryption while using TslDumper patterns without blind implementation?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should Dumper architecturally find GNames, GObjects, FNamePool-like layouts, and decryption while using TslDumper patterns without blind implementation?, Source Nodes

### Community 111 - "Q: Where should production AOB discovery meet Ghidra and Cheat Engine research while preserving exactly-once capture?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Where should production AOB discovery meet Ghidra and Cheat Engine research while preserving exactly-once capture?, Source Nodes

### Community 112 - "Q: Where should a runtime-loaded YAML PatternCatalog enter production capture?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Where should a runtime-loaded YAML PatternCatalog enter production capture?, Source Nodes

### Community 113 - "CONTEXT.md"
Cohesion: 0.08
Nodes (57): artifact_tree(), capture_bound(), capture_fixed_object_sample(), capture_fixture(), capture_live(), capture_then_publish_fixture(), capture_with_decrypt(), CapturedModuleDescription (+49 more)

### Community 114 - ".new"
Cohesion: 0.12
Nodes (25): AtomicU8, Default, Ue4Layout, MemoryReader, bounded_item_probe_requires_a_complete_item_member(), complete_gobjects_walk_accounts_for_every_slot_without_retrying(), CountingFailureMemory, current_build_fname_ciphers_keep_primary_and_secondary_index_pairing() (+17 more)

### Community 115 - "discover_fixture_ownership"
Cohesion: 0.17
Nodes (13): DecryptEvidence, GNamesEvidence, GObjectsEvidence, ReflectionLayoutEvidence, BootstrapDiscoveryRecord, BuildIdentity, Result, UObjectLayoutEvidence (+5 more)

### Community 116 - "discover_component_transform"
Cohesion: 0.15
Nodes (25): ActorArrayProbe, ActorComponentPair, align_up(), CandidateWindow, component_transform_reports_read_failed_without_selecting_partial_samples(), ComponentTransformProbe, ComponentVelocityProbe, discover_component_transform() (+17 more)

### Community 117 - "provenance"
Cohesion: 0.21
Nodes (19): actor_array_discovers_encrypted_data_with_raw_actor_elements(), actor_array_discovers_raw_data_with_encrypted_actor_elements(), actor_array_discovers_the_unique_bounded_tarray_of_captured_actor_instances(), actor_array_discovery_follows_member_relocation_without_an_oracle_input(), actor_array_keeps_bounded_tombstones_and_duplicates_visible_without_weakening_identity(), actor_array_keeps_duplicate_semantic_arrays_ambiguous_even_when_they_share_storage(), actor_array_omits_a_value_when_no_candidate_has_actor_semantics(), actor_array_reports_read_failed_instead_of_selecting_from_incomplete_memory() (+11 more)

### Community 118 - "engine.rs"
Cohesion: 0.15
Nodes (29): binary_registers(), current_split_register_pointer_programs_are_recovered_from_data_flow(), current_split_register_word_programs_are_recovered_from_data_flow(), decoded_pointer_programs(), decoded_word_programs(), decoder_programs_do_not_cross_word_and_pointer_register_widths(), immediate_u32(), immediate_u64() (+21 more)

### Community 119 - "CaptureId"
Cohesion: 0.17
Nodes (19): AggregateIdentity, CapturedRegistries, CaptureInput, CaptureResult, current_schema_round_trips_identity_evidence_and_zero_member_offset(), normalize_type(), BTreeMap, Into (+11 more)

### Community 120 - "Production bootstrap AOB research: `XeDecrypt` and `GNames`"
Cohesion: 0.10
Nodes (20): Accepted current-build code locator, Accessor-derived current-build fixture, Authority boundary, Closed decoder output, Closed decoder output, Current routine-pair fixture, Evidence ledger, First-party semantic classification (+12 more)

### Community 122 - "Canonical terms"
Cohesion: 0.33
Nodes (6): Anchored code site and bytes, Decompiler-preserving program, Internal-index decoder, Internal index is not a name-index recipe, Repeat Cheat Engine verification and UObject parsing consequence, Six live slot validations

### Community 123 - "`GNames`"
Cohesion: 0.29
Nodes (6): ADR 0013: Emit the SDK before runtime reattachment, Consequences, Context, Decision, Status, Supersedes

### Community 124 - "First-milestone live acceptance procedure"
Cohesion: 0.09
Nodes (80): FnMut, IntoIterator, CapturedModule, canonical_gnames_count_transforms(), canonical_gnames_xe_keys(), canonical_user_address(), catalog_family_evidence(), catalog_gnames_root_recipe_executes_ordered_keyed_dereferences() (+72 more)

### Community 125 - "First-milestone reflection and runtime acceptance boundary"
Cohesion: 0.33
Nodes (7): GNamesDefinition, GNamesRootStep, GNamesXeStep, Option, Vec, UObjectTransforms, GNamesValue

### Community 126 - "RuntimeDiscoveryRecord"
Cohesion: 0.19
Nodes (22): ActorArrayDiscovery, aggregate(), captured_class_addresses(), component_transform_discovery(), component_velocity_record(), ComponentTransformCandidate, ComponentTransformDiscovery, ComponentVelocityCandidate (+14 more)

### Community 127 - "Q: Okay thats for GNames, what about UWorld?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay thats for GNames, what about UWorld?, Source Nodes

### Community 128 - "Q: Continue the Dumper handoff with research and architectural analysis before confirming the full pipeline."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Continue the Dumper handoff with research and architectural analysis before confirming the full pipeline., Source Nodes

### Community 129 - "Q: Where should production AOB discovery meet live Ghidra and Cheat Engine evidence for current XeDecrypt and GNames?"
Cohesion: 0.50
Nodes (3): Answer, Outcome, Q: Where should production AOB discovery meet live Ghidra and Cheat Engine evidence for current XeDecrypt and GNames?

### Community 130 - "Q: Trace the full Dumper pipeline from live discovery and GObjects/reflection walking through SDK and generated offsets, then run it elevated to locate the blocker."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Trace the full Dumper pipeline from live discovery and GObjects/reflection walking through SDK and generated offsets, then run it elevated to locate the blocker., Source Nodes

### Community 131 - "PointerDecrypt"
Cohesion: 0.13
Nodes (17): canonical_gnames_pointer_keys(), CountTransform, decode_count(), decode_plain_gnames_heap_pointer(), decode_pointer_with_key(), gnames_pointer_transforms_collapse_default_and_keyed_runtime_aliases(), IdentityDecrypt, keyed_transform_key() (+9 more)

### Community 132 - "Q: How do XeDecrypt Pattern Catalog candidates flow into patched-bytecode execution and LiveCapture acceptance?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How do XeDecrypt Pattern Catalog candidates flow into patched-bytecode execution and LiveCapture acceptance?, Source Nodes

### Community 133 - "Q: As based on the C:/Users/erdha/AppData/Local/Temp/dumper-handoff-dufWiD.md; we haven't test the pipeline from running the dumper. Lets run it and elevate it run as admin"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: As based on the C:/Users/erdha/AppData/Local/Temp/dumper-handoff-dufWiD.md; we haven't test the pipeline from running the dumper. Lets run it and elevate it run as admin, Source Nodes

### Community 134 - "ADR 0014: Make exact-identity build-pinned SDK capture the default"
Cohesion: 0.22
Nodes (8): ADR 0014: Make exact-identity build-pinned SDK capture the default, Consequences, Context, Date, Decision, Rejected alternatives, Status, Supersedes

### Community 135 - "Bounded current-build discovery procedure"
Cohesion: 0.29
Nodes (7): Bounded current-build discovery procedure, Phase 0: lock the invocation, Phase 1: find the UObject name consumer from its use, Phase 2: discover Class and Outer independently, Phase 3: validate a joint UObject tuple without a complete walk, Phase 4: run adversarial negatives, Phase 5: decide the reflection ABI and its name path

### Community 136 - "GNamesXeKey"
Cohesion: 0.40
Nodes (4): Failure handling, First-milestone live acceptance procedure, Preconditions, Procedure

### Community 137 - "Q: Based on these evidence, why it is showing error? Why can't we have a simple implementation from ../reference/TslDumper; perhaps it does not need many offsets?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Based on these evidence, why it is showing error? Why can't we have a simple implementation from ../reference/TslDumper; perhaps it does not need many offsets?, Source Nodes

### Community 138 - "Q: Based on the handoff, should GObjects ambiguity be solved by the offset-generator TUI with CRUD and alias naming?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Based on the handoff, should GObjects ambiguity be solved by the offset-generator TUI with CRUD and alias naming?, Source Nodes

### Community 139 - "Q: What is the percentage of our progress to solve this? Also what are we are kinda fighting for?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is the percentage of our progress to solve this? Also what are we are kinda fighting for?, Source Nodes

### Community 140 - "Pattern-assisted current-invocation bootstrap discovery"
Cohesion: 0.40
Nodes (5): Consequences, Context, Decision, Pattern-assisted current-invocation bootstrap discovery, Supersession

### Community 141 - "Q: What is the simplest way to make default run use a build-pinned current-build SDK path while preserving the existing semantic-discovery pipeline behind an explicit flag, and where are the CLI, capture, and test seams?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is the simplest way to make default run use a build-pinned current-build SDK path while preserving the existing semantic-discovery pipeline behind an explicit flag, and where are the CLI, capture, and test seams?, Source Nodes

### Community 142 - "ModuleIdentity"
Cohesion: 0.40
Nodes (4): ModuleIdentity, Display, Formatter, Result

### Community 144 - "XorKeyDecrypt"
Cohesion: 0.16
Nodes (14): current_engine(), current_fuobject_item_reads_live_pointer_at_offset_zero(), current_reflection_layout_matches_live_ue427_records(), current_secondary_name_index_uses_updated_low_word_recipe(), current_uobject_fname_uses_high_word_for_name_index(), GObjectsDefinition, LocatorDefinition, PropertyOffsetEncoding (+6 more)

### Community 145 - "SelectionStatus"
Cohesion: 0.21
Nodes (16): ResolvedLocator, EngineDefinition, current_build_semantic_replay_rejects_the_diagnosed_scalar_and_accepts_the_root(), current_locator_sections(), frozen_fixture(), frozen_xe_shellcode(), GNamesReplayReport, intentionally_wrong_chunk_size_is_rejected_by_the_same_replay() (+8 more)

### Community 146 - "PlainGNamesHeapDecrypt"
Cohesion: 0.16
Nodes (26): component_transform_emits_two_typed_records_from_one_common_multi_object_layout(), component_transform_equal_semantic_regions_remain_ambiguous(), component_transform_follows_relocated_layout_without_oracle_input(), component_transform_follows_relocated_translation_member_grammar(), component_transform_omits_both_values_when_no_layout_agrees(), component_transform_requires_diverse_location_samples(), component_transform_requires_exact_owned_scene_component_samples(), component_transform_requires_one_common_layout_across_all_objects() (+18 more)

### Community 147 - "ExecutableSection"
Cohesion: 0.26
Nodes (9): AobPattern, DecodedCandidateCatalog, DecodedCandidateStatus, DecodedPatternCandidate, ExecutableSection, pattern_match_rvas(), PatternByte, String (+1 more)

### Community 148 - ".load"
Cohesion: 0.33
Nodes (7): atomic_write(), replace_file(), Path, schema_five_load_requires_a_pointer_decoder_recapture(), schema_four_load_requires_actionable_live_recapture(), schema_two_load_requires_actionable_live_recapture(), write_temp()

### Community 149 - "First-milestone reflection and runtime acceptance boundary"
Cohesion: 0.40
Nodes (5): First-milestone reflection and runtime acceptance boundary, Purpose, Reflection ABI acceptance, Remaining live acceptance work, World and native actor-container acceptance

## Knowledge Gaps
- **686 isolated node(s):** `block-dangerous-git.sh script`, `LiveMemory<'a>`, `Context hygiene`, `On-ramps`, `Codebase health` (+681 more)
  These have ≤1 connection - possible missing edges or undocumented components.
- **8 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Work-memory lessons

**Preferred sources** — corroborated by past sessions; start here.
- `capture_single_pass()` (5× useful, score=4.877925807)
- `Runtime semantic authority for bootstrap and generated offsets` (5× useful, score=4.850135201)
- `SdkSnapshot` (4× useful, score=3.916001408)
- `bootstrap_discovery.rs` (4× useful, score=3.877677508)
- `reflection_layout.rs` (2× useful, score=1.988584891) _(code changed — re-verify)_
- `LiveCapture` (2× useful, score=1.973866203)
- `offset_generator.rs` (2× useful, score=1.970326171)
- `TslDumper-mirrored SDK Dump and SDK Offset Generator` (2× useful, score=1.961151698)
- `PatternCatalog` (2× useful, score=1.948044828)
- `Pattern-assisted current-invocation bootstrap discovery` (2× useful, score=1.926147222)

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `MemoryReader` connect `.new` to `Bootstrap Discovery`, `PointerDecrypt`, `game_version.rs`, `C++ SDK Emission`, `SDK Dump Replay`, `sdk_runtime.rs`, `Command Line Interface`, `Bootstrap Evidence Models`, `CONTEXT.md`, `PE Image Dumping`, `Architecture Decisions`, `provenance`, `discover_component_transform`, `gworld.rs`, `GWorld Discovery`, `RuntimeDiscoveryRecord`, `First-milestone live acceptance procedure`, `Fail-Closed Results`?**
  _High betweenness centrality (0.061) - this node is a cross-community bridge._
- **Why does `PointerDecrypt` connect `PointerDecrypt` to `RuntimeDiscoveryRecord`, `Driver Memory Operations`, `C++ SDK Emission`, `sdk_runtime.rs`, `Command Line Interface`, `Bootstrap Evidence Models`, `CONTEXT.md`, `.new`, `discover_component_transform`, `Architecture Decisions`, `provenance`, `GWorld Discovery`, `gworld.rs`, `First-milestone live acceptance procedure`, `Fail-Closed Results`?**
  _High betweenness centrality (0.040) - this node is a cross-community bridge._
- **Why does `CapturedModule` connect `First-milestone live acceptance procedure` to `Actor Array Discovery`, `C++ SDK Emission`, `SDK Dump Replay`, `sdk_runtime.rs`, `ModuleIdentity`, `Command Line Interface`, `SelectionStatus`, `CONTEXT.md`, `ExecutableSection`, `PE Image Dumping`, `engine.rs`, `gworld.rs`, `Fail-Closed Results`?**
  _High betweenness centrality (0.022) - this node is a cross-community bridge._
- **What connects `block-dangerous-git.sh script`, `LiveMemory<'a>`, `Context hygiene` to the rest of the system?**
  _686 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Actor Array Discovery` be split into smaller, more focused modules?**
  _Cohesion score 0.06802244039270687 - nodes in this community are weakly interconnected._
- **Should `Bootstrap Discovery` be split into smaller, more focused modules?**
  _Cohesion score 0.05826330532212885 - nodes in this community are weakly interconnected._
- **Should `Process Memory Transport` be split into smaller, more focused modules?**
  _Cohesion score 0.07738632941884975 - nodes in this community are weakly interconnected._