# Graph Report - Dumper  (2026-07-23)

## Corpus Check
- 116 files · ~137,306 words
- Verdict: corpus is large enough that graph structure adds value.

## Summary
- 1909 nodes · 4450 edges · 102 communities (95 shown, 7 thin omitted)
- Extraction: 100% EXTRACTED · 0% INFERRED · 0% AMBIGUOUS · INFERRED: 6 edges (avg confidence: 0.8)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `3efb7331`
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
- Pipeline Progress
- Artifact Output
- GWorld Discovery
- GNames Replay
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
- Decision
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
- block-dangerous-git.sh
- extraction-spec.md
- agents/triage-labels.md
- pre-commit
- README.md

## God Nodes (most connected - your core abstractions)
1. `MemoryReader` - 70 edges
2. `PointerDecrypt` - 68 edges
3. `SdkSnapshot` - 48 edges
4. `TuiState` - 40 edges
5. `ObjectSnapshot` - 38 edges
6. `GNames` - 37 edges
7. `CapturedModule` - 35 edges
8. `Ue4Layout` - 34 edges
9. `RuntimeDiscoveryRecord` - 33 edges
10. `FakeMemory` - 26 edges

## Surprising Connections (you probably didn't know these)
- `capture_single_pass()` --references--> `WritableSection`  [EXTRACTED]
  src/sdk_runtime.rs → src/bootstrap.rs
- `frozen_fixture()` --references--> `CapturedModule`  [EXTRACTED]
  src/gnames_replay.rs → src/bootstrap.rs
- `replay_gnames()` --references--> `CapturedModule`  [EXTRACTED]
  src/gnames_replay.rs → src/bootstrap.rs
- `discover()` --references--> `CapturedModule`  [EXTRACTED]
  src/gworld.rs → src/bootstrap.rs
- `capture_and_emit_from_module()` --references--> `CapturedModule`  [EXTRACTED]
  src/sdk_dump_replay.rs → src/bootstrap.rs

## Import Cycles
- None detected.

## Communities (102 total, 7 thin omitted)

### Community 0 - "Actor Array Discovery"
Cohesion: 0.05
Nodes (111): FnMut, IntoIterator, CapturedModule, canonical_user_address(), complete_bootstrap_after_gnames(), CountTransform, decode_count(), decode_plain_gnames_heap_pointer() (+103 more)

### Community 1 - "Bootstrap Discovery"
Cohesion: 0.06
Nodes (47): HANDLE, Range, AttachedProcess, batch_ranges(), capture_ranges_deduplicates_equal_live_reads(), CapturedRanges, CapturedRead, configure_compute_workers() (+39 more)

### Community 2 - "Process Memory Transport"
Cohesion: 0.08
Nodes (66): actor_array_path_generates_separate_pointer_and_array_components(), add_bootstrap_constants(), add_runtime_constant(), aggregate(), catalog_and_rust_have_exact_name_value_bijection_and_fixed_labels(), classify_manifest(), duplicate_exact_declarations_are_ambiguous_even_when_numbers_match(), fixture() (+58 more)

### Community 3 - "Offset Generation"
Cohesion: 0.08
Nodes (49): Error, command_name(), command_scoped_read_memory_v2_uses_a_fresh_connection_and_returns_classified_result(), complete_page_walk_round_trip_covers_resident_4k_2m_and_1g_mappings(), concurrent_page_table_change_retry_count_and_failing_level_are_preserved(), decoded(), deterministic_demand_zero_page_captures_all_non_resident_evidence(), deterministic_resident_4k_page_walk_captures_all_paging_evidence() (+41 more)

### Community 4 - "Driver Memory Operations"
Cohesion: 0.08
Nodes (50): SdkModel, Sized, aggregate_order_places_local_dependencies_before_consumers(), cpp_enum_name(), cpp_identifiers(), cpp_type_name(), decode_address_selected_property_offset(), decode_optional_pointer_with() (+42 more)

### Community 5 - "C++ SDK Emission"
Cohesion: 0.06
Nodes (51): HashSet, IdentityDecrypt, PlainGNamesHeapDecrypt, WritableSection, PointerDecrypt, Default, Ue4Layout, decoded_world() (+43 more)

### Community 6 - "SDK Dump Replay"
Cohesion: 0.09
Nodes (47): AtomicBool, JoinHandle, capture_and_emit_from_module(), capture_and_emit_replay(), command_scoped_driver_sdk_dump_replay(), compact_driver_fixture(), current_build_fixture(), current_build_module() (+39 more)

### Community 7 - "Terminal User Interface"
Cohesion: 0.11
Nodes (31): CrosstermBackend, Frame, KeyCode, Rect, AliasAction, BrowserRow, draw(), draw_browser() (+23 more)

### Community 8 - "Decryption Support"
Cohesion: 0.10
Nodes (33): complete_walk_accounts_for_every_reported_name_id(), current_build_definition_decodes_the_verified_root_metadata_and_entry_header(), CurrentBuildDecrypt, decompose_index(), empty_name_walk_entry(), GNames, GNamesDereferenceEvidence, GNamesInitializationEvidence (+25 more)

### Community 9 - "Pattern Bootstrap Scanning"
Cohesion: 0.05
Nodes (40): Branch, Co-location, Cognitive Load, Completion Criterion, Context Load, Context Pointer, Description, Duplication (+32 more)

### Community 11 - "Engine Runtime Discovery"
Cohesion: 0.11
Nodes (28): OsString, capture_and_emit(), Cli, Commands, initialize_tracing(), interactive_terminal(), lexical_normalize(), LiveArgs (+20 more)

### Community 12 - "GNames Registry Discovery"
Cohesion: 0.15
Nodes (32): ObjectSnapshot, HashMap, ActorArrayCandidate, ActorArrayDiscovery, aggregate(), array_layout_candidates(), captured_class_addresses(), discover_actor_array_candidate() (+24 more)

### Community 13 - "SDK Runtime Capture"
Cohesion: 0.06
Nodes (30): Before exploring, read these, Domain Docs, File structure, Flag ADR conflicts, Use the glossary's vocabulary, Conventions, Issue tracker: GitHub, Pull requests as a triage surface (+22 more)

### Community 14 - "Command Line Interface"
Cohesion: 0.17
Nodes (29): ActorComponentPair, align_up(), component_velocity_discovers_one_common_two_epoch_member_with_moving_and_stationary_samples(), component_velocity_equal_semantic_members_remain_ambiguous(), component_velocity_follows_member_relocation_without_oracle_input(), component_velocity_omits_when_no_vector_agrees_with_temporal_displacement(), component_velocity_rejects_a_stale_actor_component_identity(), component_velocity_rejects_insufficient_or_unbounded_elapsed_time() (+21 more)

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
Cohesion: 0.07
Nodes (29): 1. Bootstrap Semantic Discovery, 2. GObjects Reflection, 3. Runtime Semantic Discovery, Candidate accounting and ambiguity, Canonical terms, Capability and encrypted-code independence, Contributor checklist, Discovery stages and dependencies (+21 more)

### Community 19 - "Game Version Detection"
Cohesion: 0.07
Nodes (25): Learning Record Format, Numbering, Optional sections, Supersession, Template, What does _not_ qualify, When to write a learning record, MISSION.md Format (+17 more)

### Community 20 - "PE Image Dumping"
Cohesion: 0.06
Nodes (66): accepts_single_and_double_question_mark_wildcards_identically(), AobPattern, capture_executable_sections(), current_build_fixture_resolves_all_three_embedded_locators(), decode_pattern_candidates(), decode_rip_relative_target(), decoded_catalog_deduplicates_sites_by_complete_candidate(), decoded_catalog_keeps_distinct_key_immediates_ambiguous() (+58 more)

### Community 21 - "Architecture Decisions"
Cohesion: 0.13
Nodes (22): DecryptEvidence, GNamesEvidence, GObjectsEvidence, ReflectionLayoutEvidence, BootstrapDiscoveryRecord, false_boolean_and_zero_layout_members_are_preserved(), later_walk_success_cannot_retroactively_authorize_gnames_bootstrap(), pre_gnames_bootstrap_accepts_only_the_two_prior_stages() (+14 more)

### Community 23 - "Pipeline Progress"
Cohesion: 0.08
Nodes (24): For /graphify add and --watch, For /graphify query, For the commit hook and native CLAUDE.md integration, For --update and --cluster-only, /graphify, Honesty Rules, Interpreter guard for subcommands, Part A - Structural extraction for code files (+16 more)

### Community 24 - "Artifact Output"
Cohesion: 0.09
Nodes (21): 1. In-process, 2. Local-substitutable, 3. Remote but owned (Ports & Adapters), 4. True external (Mock), Deepening, Dependency categories, Seam discipline, Testing strategy: replace, don't layer (+13 more)

### Community 25 - "GWorld Discovery"
Cohesion: 0.24
Nodes (16): component_transform_discovery(), component_velocity_record(), ComponentTransformCandidate, ComponentTransformDiscovery, ComponentVelocityCandidate, ownership_class_name(), ownership_discovery(), unresolved_actor_array() (+8 more)

### Community 26 - "GNames Replay"
Cohesion: 0.16
Nodes (13): Duration, Instant, completed_counter_is_one_hundred_but_has_no_implicit_outcome(), incomplete_progress_never_rounds_to_one_hundred_percent(), PipelineStage, progress_report(), ProgressReport, Display (+5 more)

### Community 27 - "Formatting Helpers"
Cohesion: 0.09
Nodes (19): ADR Format, Numbering, Optional sections, Template, What qualifies, When to offer an ADR, CONTEXT.md Format, Rules (+11 more)

### Community 28 - "Issue Tracking"
Cohesion: 0.11
Nodes (13): BitMix32, PropertyOffsetEncoding, crate::engine::BitMix32, crate::engine::BitMix64, GObjectsValue, property(), ReflectionLayoutValue, From (+5 more)

### Community 29 - "Triage Label Vocabulary"
Cohesion: 0.16
Nodes (27): property(), property(), selector_for(), typed_property(), AggregateIdentity, Artifacts, BoundaryKind, CapturedRegistries (+19 more)

### Community 30 - "Fail-Closed Results"
Cohesion: 0.18
Nodes (21): RuntimeDiscoveryOutcome, automatic_bootstrap_provenance(), GeneratedProvenance, runtime_dependency(), BootstrapDiscoveryId, CandidateAccounting, DecryptValue, DiscoveryDependency (+13 more)

### Community 31 - "HTML Report Format"
Cohesion: 0.10
Nodes (18): Call-graph collapse, Candidate card, Cross-section (good for layered shallowness), Diagram patterns, Hand-built boxes-and-arrows (when Mermaid's layout fights you), Header, HTML Report Format, Mass diagram (good for "interface as wide as implementation") (+10 more)

### Community 32 - "Decision"
Cohesion: 0.10
Nodes (19): 10. DecryptCIndex discovery model, 11. Provenance and repair, 1. Scope and output boundary, 2. Self-derived build profiles, 3. Signature and AOB policy, 4. Atomic live probing, 5. Persistent configuration and resolved state, 6. Offset Workbench TUI (+11 more)

### Community 33 - "FakeMemory"
Cohesion: 0.24
Nodes (15): FakeMemory, component_transform_emits_two_typed_records_from_one_common_multi_object_layout(), component_transform_equal_semantic_regions_remain_ambiguous(), component_transform_follows_relocated_layout_without_oracle_input(), component_transform_follows_relocated_translation_member_grammar(), component_transform_omits_both_values_when_no_layout_agrees(), component_transform_reports_read_failed_without_selecting_partial_samples(), component_transform_requires_diverse_location_samples() (+7 more)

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

### Community 39 - "Decision"
Cohesion: 0.12
Nodes (16): 1. Production authority is closed, 2. Bootstrap is independent semantic discovery, 3. Reflection authority means exact declaration identity, 4. Native offsets use bounded post-walk semantics, 5. Discovery is fail-closed and omission is explicit, 6. Every emitted value has machine-readable provenance, 7. Known values are test/debug oracles only, 8. Tests prove semantic authority (+8 more)

### Community 41 - "pe_dumper.rs"
Cohesion: 0.24
Nodes (11): parse_sections(), PeDumper, PeDumper<'a, M>, read_u16(), read_u32(), M, Path, Result (+3 more)

### Community 42 - "SdkSnapshot"
Cohesion: 0.19
Nodes (11): actor_array_path_keeps_the_pointer_boundary_typed(), closed_models_reject_unknown_fields(), current_schema_round_trips_identity_evidence_and_zero_member_offset(), fixture(), malformed_duplicate_identities_and_unsupported_schema_are_rejected(), missing_and_ambiguous_outcomes_enforce_exactly_one_semantics(), Default, Item (+3 more)

### Community 43 - "Single-pass, profile-driven SDK dump"
Cohesion: 0.13
Nodes (14): 1. Normal runtime is one linear pipeline, 2. Profiles are exact and manually maintained, 3. Memory transport is explicit, 4. PE Dump and machine-readable output are optional, 5. Traversal errors are reported without restarting the walk, 6. Discovery tooling is outside normal SDK generation, Acceptance criteria, Consequences (+6 more)

### Community 44 - "CaptureId"
Cohesion: 0.19
Nodes (14): ActorArrayProbe, CandidateWindow, ComponentTransformProbe, pointer_offsets(), retained_class_addresses(), retained_class_identity_resolution_visits_each_object_once(), BTreeSet, F (+6 more)

### Community 45 - "Diagnosing Bugs"
Cohesion: 0.14
Nodes (13): Completion criterion — a tight loop that goes red, Diagnosing Bugs, Minimise, Non-deterministic bugs, Phase 1 — Build a feedback loop, Phase 2 — Reproduce + minimise, Phase 3 — Hypothesise, Phase 4 — Instrument (+5 more)

### Community 46 - "Option"
Cohesion: 0.33
Nodes (7): atomic_write(), replace_file(), Path, schema_five_load_requires_a_pointer_decoder_recapture(), schema_four_load_requires_actionable_live_recapture(), schema_two_load_requires_actionable_live_recapture(), write_temp()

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
Cohesion: 0.29
Nodes (12): discover_fixture_ownership(), ownership_chain_accepts_unrelated_acyclic_game_instance_outer(), ownership_chain_accepts_unrelated_acyclic_local_player_outer(), ownership_chain_discovers_mixed_pointer_recipes_without_reverse_outer_ownership(), ownership_chain_discovery_follows_every_relocated_member_and_array_component(), ownership_chain_emits_three_typed_records_from_one_unique_complete_candidate(), ownership_chain_enumerates_relocated_tarray_component_layout(), ownership_chain_equal_valued_alternative_fields_remain_ambiguous() (+4 more)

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
Cohesion: 0.24
Nodes (16): actor_array_discovers_encrypted_data_with_raw_actor_elements(), actor_array_discovers_raw_data_with_encrypted_actor_elements(), actor_array_discovers_the_unique_bounded_tarray_of_captured_actor_instances(), actor_array_discovery_follows_member_relocation_without_an_oracle_input(), actor_array_keeps_duplicate_semantic_arrays_ambiguous_even_when_they_share_storage(), actor_array_omits_a_value_when_no_candidate_has_actor_semantics(), actor_array_reports_read_failed_instead_of_selecting_from_incomplete_memory(), actor_container_path_uses_reflection_and_returns_the_selected_actor_cohort() (+8 more)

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
Cohesion: 0.33
Nodes (5): Consequences, Context, Decision, Pattern-assisted current-invocation bootstrap discovery, Supersession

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

## Knowledge Gaps
- **507 isolated node(s):** `block-dangerous-git.sh script`, `LiveMemory<'a>`, `DecryptValue`, `GNamesValue`, `Context hygiene` (+502 more)
  These have ≤1 connection - possible missing edges or undocumented components.
- **7 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `MemoryReader` connect `Actor Array Discovery` to `Bootstrap Discovery`, `FakeMemory`, `game_version.rs`, `C++ SDK Emission`, `SDK Dump Replay`, `Decryption Support`, `GNames Registry Discovery`, `Command Line Interface`, `Bootstrap Evidence Models`, `PE Image Dumping`, `provenance`?**
  _High betweenness centrality (0.059) - this node is a cross-community bridge._
- **Why does `PointerDecrypt` connect `C++ SDK Emission` to `Actor Array Discovery`, `Driver Memory Operations`, `Decryption Support`, `GNames Registry Discovery`, `Command Line Interface`, `Bootstrap Evidence Models`, `provenance`?**
  _High betweenness centrality (0.045) - this node is a cross-community bridge._
- **What connects `block-dangerous-git.sh script`, `LiveMemory<'a>`, `DecryptValue` to the rest of the system?**
  _507 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Actor Array Discovery` be split into smaller, more focused modules?**
  _Cohesion score 0.05336832895888014 - nodes in this community are weakly interconnected._
- **Should `Bootstrap Discovery` be split into smaller, more focused modules?**
  _Cohesion score 0.056669339748730285 - nodes in this community are weakly interconnected._
- **Should `Process Memory Transport` be split into smaller, more focused modules?**
  _Cohesion score 0.08330248056275454 - nodes in this community are weakly interconnected._
- **Should `Offset Generation` be split into smaller, more focused modules?**
  _Cohesion score 0.08252853380158033 - nodes in this community are weakly interconnected._