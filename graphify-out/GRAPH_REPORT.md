# Graph Report - Dumper  (2026-07-27)

## Corpus Check
- 202 files · ~290,602 words
- Verdict: corpus is large enough that graph structure adds value.

## Summary
- 3708 nodes · 9949 edges · 208 communities (198 shown, 10 thin omitted)
- Extraction: 100% EXTRACTED · 0% INFERRED · 0% AMBIGUOUS · INFERRED: 22 edges (avg confidence: 0.8)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `0bfff76a`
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
- String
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
- .new
- CaptureId
- Production bootstrap AOB research: `XeDecrypt` and `GNames`
- select_xe_decrypt_recipe
- Canonical terms
- `GNames`
- First-milestone live acceptance procedure
- SdkSelector
- engine.rs
- Q: Okay thats for GNames, what about UWorld?
- Q: Continue the Dumper handoff with research and architectural analysis before confirming the full pipeline.
- Q: Where should production AOB discovery meet live Ghidra and Cheat Engine evidence for current XeDecrypt and GNames?
- Q: Trace the full Dumper pipeline from live discovery and GObjects/reflection walking through SDK and generated offsets, then run it elevated to locate the blocker.
- managed_publication.rs
- Q: How do XeDecrypt Pattern Catalog candidates flow into patched-bytecode execution and LiveCapture acceptance?
- Q: As based on the C:/Users/erdha/AppData/Local/Temp/dumper-handoff-dufWiD.md; we haven't test the pipeline from running the dumper. Lets run it and elevate it run as admin
- ADR 0014: Make exact-identity build-pinned SDK capture the default
- capture_single_pass
- String
- Q: Based on these evidence, why it is showing error? Why can't we have a simple implementation from ../reference/TslDumper; perhaps it does not need many offsets?
- Q: Based on the handoff, should GObjects ambiguity be solved by the offset-generator TUI with CRUD and alias naming?
- Q: What is the percentage of our progress to solve this? Also what are we are kinda fighting for?
- EngineDefinition
- Q: What is the simplest way to make default run use a build-pinned current-build SDK path while preserving the existing semantic-discovery pipeline behind an explicit flag, and where are the CLI, capture, and test seams?
- discover_component_transform
- sha256.rs
- .new
- ADR 0015: Publish typed traversal recipes in Rust and JSON
- ADR 0016: Layer core offsets and runtime enrichment
- Internal-index decoder
- Q: Okay now the current state of our codebase is fully working and able to traverse and dump all the SDK we need. Now what I need is to not overcomplicate the current requirement. Currently I want it to have full pipeline to be generating an offset. So SDK is our reflection helper, but for XeDecrypt, UWorld, GameInstance, Actors, LocalPlayers, etc. It needed to attach the livegame then knowing which one is the correct and not null. After that mostly we able to traverse through SDK and publish an offset. Are there anything that I miss on this? Let me know. Lets do grill-with-docs
- Q: Yes I agree. Oh yea all the research is already on docs/research I hope you use it very carefully.
- Q: Yes. All the pipeline exist on "Full Offset Tree_[unknowncheats.me]_.html"
- ModuleIdentity
- Q: Why does live reflection layout discovery report UFunction.FunctionFlags ambiguity between 0xF0 and 0x124?
- provenance
- Q: Lets try to find these offsets. It able to find because of the UWorld is found. Remember that the pipeline is we attach it again based on the SDK and also TUI is for deciding where is the pipeline after attaching.
- BootstrapDiscoveryRecord
- Option
- discover_component_transform
- Pattern-assisted current-invocation bootstrap discovery
- Q: How does reflection property offset validation distinguish ElementSize stride from alignment and StructProperty referenced alignment?
- SDK runtime-layout architecture recommendation
- nominate_exact_ownership_member
- discover_selected_pointer_member
- `XeDecrypt`
- Q: Do all the recommendation
- First-milestone reflection and runtime acceptance boundary
- Q: What is the highest existing test seam for TUI-selected runtime discovery between SDK capture and same-PID reattachment, and which modules orchestrate it?
- GNamesDefinition
- Q: Okay now I want you to $diagnosing-bugs and also compare with our SDK dumper with community's from. The community's dumper result is on `E:\E-Xenon\PUBG\SDK 2607.1.1.91` and our dumper's result is on output-selected-runtime; The difference is a lot. Our dumper's has 145 files and the community's is 711 files. Please compare and which one is the difference and investigate it.
- ModuleIdentity
- .write_index
- GWorldSelectionFailure
- Keep runtime layout recipes typed and role-complete
- discover_selected_pointer_member
- output-selected-runtime-v2/DUMP/Engine_classes.h
- Q: Why did sdk_capture fail with UEnum.Names/name-index has no closing candidate?
- FText
- Q: Okay then what about like these? E_009780ff04 _b01a55f6c8; // 0x0040(0x0001), UParticleModuleOrbit : U_70bcf80b27. Can we not able to fix those?
- FRotator
- TArray
- FVector
- Q: Okay yes please add it to the spec. So do the $to-spec
- TMap
- Q: What is --canonical-sdk?
- Q: Make canonical SDK processing mandatory rather than optional.
- .raw
- Internal-index decoder
- Required tests
- Q: Where is the highest existing test seam for ReflectionLayout FunctionFlags candidate provenance from Pattern Catalog through complete layout selection, and what tests cover competing role candidates?
- PlainGNamesHeapDecrypt
- .accepted_records
- Fingerprint stable code and bound runtime decrypt routines
- TslGame build-pinned live acceptance — 2026-07-27
- IdentityDecrypt
- F_1c7ee27811
- Q: Do all the recommendation regarding to solve the dumper hole.
- Q: Okay what about the RUNTIME_ENRICHMENT how can I fill this?
- Q: What about the command to run and show the TUI
- Q: What is the command when I ran the ./output-selected-runtime ? It seems i unable to ran it again.
- Q: The offset selections in output-selected-runtime are our reference and do not match the new one. How can I generate like those again?
- Q: Document how to run Dumper from source and generate offsets from an existing dump.
- Q: Solve the UWorld->CurrentLevel pipeline into actors using the external executable in ../external as reference.
- Q: What bounded candidate ranges does the actor-container discovery use?
- FBombModeItemRuleDataTableRow
- SelectedOffsetLayout
- Q: How should offset-generator produce address.rs-like grouped sortable output and show each offset source in a scrollable TUI?
- Persist the Selected Offset Layout separately from provenance

## God Nodes (most connected - your core abstractions)
1. `SdkSnapshot` - 132 edges
2. `MemoryReader` - 112 edges
3. `PointerDecrypt` - 103 edges
4. `TuiState` - 99 edges
5. `CapturedModule` - 90 edges
6. `ObjectSnapshot` - 80 edges
7. `GNames` - 50 edges
8. `FakeMemory` - 49 edges
9. `RuntimeDiscoveryRecord` - 46 edges
10. `Canonical terms` - 45 edges

## Surprising Connections (you probably didn't know these)
- `xe_step()` --references--> `GNamesXeStep`  [EXTRACTED]
  src/pinned_sdk.rs → src/engine.rs
- `exact_identity_mismatch_performs_no_pinned_memory_reads()` --calls--> `NoReadMemory`  [INFERRED]
  src/pinned_sdk.rs → src/live_capture.rs
- `DetachedRuntimeDecision` --references--> `RuntimeDiscoveryRequest`  [EXTRACTED]
  src/main.rs → src/runtime_selection.rs
- `resolve_catalog()` --calls--> `resolve_fname_decoders()`  [INFERRED]
  src/selected_publication.rs → src/offset_generator.rs
- `validate_catalog()` --calls--> `validate_generated_decoder_function()`  [INFERRED]
  src/selected_publication.rs → src/offset_generator.rs

## Import Cycles
- None detected.

## Communities (208 total, 10 thin omitted)

### Community 0 - "Actor Array Discovery"
Cohesion: 0.07
Nodes (68): catalog_entry(), append_keyed_call(), catalog_rejects_duplicate_ids_unknown_kinds_and_decoder_mismatches(), catalog_rejects_static_or_executable_shapes_before_any_capture(), complete_catalog(), current_gnames_consumers_close_the_reviewed_accessor_root_recipe(), decode_all_canonicalizes_equivalent_rip_targets_across_sites(), decode_bounded_gnames_root_recipes() (+60 more)

### Community 1 - "Bootstrap Discovery"
Cohesion: 0.05
Nodes (54): HANDLE, ValidatedWindowTarget, AttachedProcess, batch_ranges(), capture_ranges_deduplicates_equal_live_reads(), CapturedRanges, CapturedRead, configure_compute_workers() (+46 more)

### Community 2 - "Process Memory Transport"
Cohesion: 0.11
Nodes (34): dependency(), automatic_bootstrap_provenance(), GeneratedDecoderProvenance, GeneratedProvenance, ReflectionRoleFailure, Display, Error, Formatter (+26 more)

### Community 3 - "Offset Generation"
Cohesion: 0.08
Nodes (49): command_name(), command_scoped_read_memory_v2_uses_a_fresh_connection_and_returns_classified_result(), complete_page_walk_round_trip_covers_resident_4k_2m_and_1g_mappings(), concurrent_page_table_change_retry_count_and_failing_level_are_preserved(), decoded(), deterministic_demand_zero_page_captures_all_non_resident_evidence(), deterministic_resident_4k_page_walk_captures_all_paging_evidence(), deterministic_untouched_page_becomes_readable_after_target_touch() (+41 more)

### Community 4 - "Driver Memory Operations"
Cohesion: 0.07
Nodes (66): OnceLock, SdkModel, Sized, aggregate_order_places_local_dependencies_before_consumers(), capture_includes_generated_types_and_derives_class_prefixes_from_inheritance(), cpp_enum_name(), cpp_identifiers(), decode_address_selected_property_offset() (+58 more)

### Community 5 - "C++ SDK Emission"
Cohesion: 0.16
Nodes (26): property(), selector_for(), Artifacts, BoundaryKind, CapturedRegistries, CaptureInput, CaptureResult, DecryptValue (+18 more)

### Community 6 - "SDK Dump Replay"
Cohesion: 0.09
Nodes (46): AtomicBool, JoinHandle, capture_and_emit_from_module(), capture_and_emit_replay(), command_scoped_driver_sdk_dump_replay(), compact_driver_fixture(), current_build_fixture(), current_build_module() (+38 more)

### Community 7 - "Terminal User Interface"
Cohesion: 0.05
Nodes (69): CrosstermBackend, Frame, KeyCode, MouseEvent, Rect, AliasAction, automatic_discoveries_are_visible_but_not_editable_selections(), browser_aggregate_matches() (+61 more)

### Community 8 - "Decryption Support"
Cohesion: 0.12
Nodes (15): CaptureRequest, CaptureSafetyPolicy, current_capture_safety_policy_has_reviewed_registry_boundaries(), deferred_omissions_do_not_block_but_a_required_omission_does(), first_milestone_requires_only_included_runtime_results(), OutputProfile, ProfileRequirements, requested_deferred_capabilities_are_visible_typed_omissions() (+7 more)

### Community 9 - "Pattern Bootstrap Scanning"
Cohesion: 0.05
Nodes (40): Branch, Co-location, Cognitive Load, Completion Criterion, Context Load, Context Pointer, Description, Duplication (+32 more)

### Community 10 - "sdk_runtime.rs"
Cohesion: 0.08
Nodes (63): aggregate(), aggregate_alias_rejects_each_independent_identity_and_inheritance_anchor(), aggregate_cpp_alias(), aggregates(), canonical_collision_is_rejected_deterministically(), canonical_collisions_are_rejected_in_every_generated_symbol_namespace(), canonical_cpp_keeps_raw_comments_and_uses_one_symbol_for_inheritance(), CanonicalAliasOutcome (+55 more)

### Community 11 - "Engine Runtime Discovery"
Cohesion: 0.05
Nodes (70): A, OsString, attach_capture_target(), capture_and_emit(), capture_and_emit_with_decision(), capture_failure_bundle_preserves_the_original_error_and_phase_authority(), CaptureAndEmitResult, CaptureArgs (+62 more)

### Community 12 - "GNames Registry Discovery"
Cohesion: 0.11
Nodes (17): Evidence record, GNames, GObjects, GWorld, Pattern Catalog family checklist, ReflectionLayout, Semantic closure by family, UObjectLayout (+9 more)

### Community 13 - "SDK Runtime Capture"
Cohesion: 0.06
Nodes (30): Before exploring, read these, Domain Docs, File structure, Flag ADR conflicts, Use the glossary's vocabulary, Conventions, Issue tracker: GitHub, Pull requests as a triage surface (+22 more)

### Community 14 - "Command Line Interface"
Cohesion: 0.08
Nodes (43): AtomicU8, closes_to_gobjects_slot(), has_acyclic_outer_chain(), has_metaclass_closure(), GObjectsItemLayout, Default, Ue4Layout, MemoryReader (+35 more)

### Community 15 - "Bootstrap Evidence Models"
Cohesion: 0.11
Nodes (27): AtomicU64, c_void, KeyedXeDecryptFn, capture_bounded_xe_shellcode(), capture_keyed_shellcode(), decoded_xe_routine_extent(), decodes_the_complete_current_keyed_routine_through_its_return(), DefaultXeDecryptAbi (+19 more)

### Community 16 - "Capture Aggregation"
Cohesion: 0.06
Nodes (29): Bad agent brief, Behavioral, not procedural, Complete acceptance criteria, Durability over precision, Examples, Explicit scope boundaries, Good agent brief (bug), Good agent brief (enhancement) (+21 more)

### Community 17 - "Runtime Provenance"
Cohesion: 0.07
Nodes (27): 1. State the question, 2. Pick the language, 3. Isolate the logic in a portable module, 4. Build the smallest TUI that exposes the state, 5. Make it runnable in one command, 6. Hand it over, 7. Capture the answer and the prototype, Anti-patterns (+19 more)

### Community 18 - "Runtime Offset Encoding"
Cohesion: 0.15
Nodes (29): binary_registers(), current_split_register_pointer_programs_are_recovered_from_data_flow(), current_split_register_word_programs_are_recovered_from_data_flow(), decoded_pointer_programs(), decoded_word_programs(), decoder_programs_do_not_cross_word_and_pointer_register_widths(), immediate_u32(), immediate_u64() (+21 more)

### Community 19 - "Game Version Detection"
Cohesion: 0.07
Nodes (25): Learning Record Format, Numbering, Optional sections, Supersession, Template, What does _not_ qualify, When to write a learning record, MISSION.md Format (+17 more)

### Community 20 - "PE Image Dumping"
Cohesion: 0.18
Nodes (26): current_schema_replay(), current_schema_replay_accepts_zero_only_fname_number_cohort(), current_schema_replay_collapses_runtime_equivalent_gobjects_key_recipes(), current_schema_replay_crosses_sdk_json_then_runtime_reattach_gate(), current_schema_replay_ignores_untyped_reflection_member_prefixes(), current_schema_replay_rejects_distinct_xedecrypt_routine_identities(), current_schema_replay_rejects_readable_non_registry_uobject_roles(), current_schema_replay_rejects_two_complete_gobjects_semantic_tuples() (+18 more)

### Community 22 - "gworld.rs"
Cohesion: 0.11
Nodes (39): ActorArrayCandidate, ActorArrayDiscovery, align_up(), array_layout_candidates(), captured_instance_addresses(), decode_pointer(), discover_actor_array_candidate(), discover_actor_array_from_world() (+31 more)

### Community 23 - "Pipeline Progress"
Cohesion: 0.08
Nodes (24): For /graphify add and --watch, For /graphify query, For the commit hook and native CLAUDE.md integration, For --update and --cluster-only, /graphify, Honesty Rules, Interpreter guard for subcommands, Part A - Structural extraction for code files (+16 more)

### Community 24 - "Artifact Output"
Cohesion: 0.09
Nodes (21): 1. In-process, 2. Local-substitutable, 3. Remote but owned (Ports & Adapters), 4. True external (Mock), Deepening, Dependency categories, Seam discipline, Testing strategy: replace, don't layer (+13 more)

### Community 25 - "GWorld Discovery"
Cohesion: 0.13
Nodes (36): ActorComponentPair, component_transform_discovery(), component_transform_reports_read_failed_without_selecting_partial_samples(), component_velocity_discovers_one_common_two_epoch_member_with_moving_and_stationary_samples(), component_velocity_equal_semantic_members_remain_ambiguous(), component_velocity_follows_member_relocation_without_oracle_input(), component_velocity_omits_when_no_vector_agrees_with_temporal_displacement(), component_velocity_rejects_a_stale_actor_component_identity() (+28 more)

### Community 26 - "gworld.rs"
Cohesion: 0.11
Nodes (18): atomic_write(), BuildIdentity, CaptureId, DiscoveryOutcome<T>, pre_gnames_bootstrap_accepts_only_the_two_prior_stages(), preconsumption_bootstrap_rejects_reordered_stages(), replace_file(), Default (+10 more)

### Community 27 - "Formatting Helpers"
Cohesion: 0.09
Nodes (19): ADR Format, Numbering, Optional sections, Template, What qualifies, When to offer an ADR, CONTEXT.md Format, Rules (+11 more)

### Community 28 - "Issue Tracking"
Cohesion: 0.12
Nodes (36): Deserialize, AuthorityEvidence, CoreCatalog, debug_candidate_sort_key(), DebugCandidateReport, DebugPointerStepReport, DependencyReport, DetectorReport (+28 more)

### Community 29 - "Triage Label Vocabulary"
Cohesion: 0.16
Nodes (16): decoded_reflection_facts(), DecodedPropertyOffsetProgram, DecodedReflectionFacts, function_flags_consumer_facts(), FunctionFlagsConsumerFact, live_zero_element_sizes_do_not_erase_ue4_13_property_base_roles(), print_current_build_property_member_instructions(), print_live_setup_offset_samples() (+8 more)

### Community 30 - "Fail-Closed Results"
Cohesion: 0.16
Nodes (27): Ok, S, build_runtime_enrichment(), edge(), gnames_recipe(), gobjects_recipe(), load_provenance(), pointer() (+19 more)

### Community 31 - "HTML Report Format"
Cohesion: 0.10
Nodes (18): Call-graph collapse, Candidate card, Cross-section (good for layered shallowness), Diagram patterns, Hand-built boxes-and-arrows (when Mermaid's layout fights you), Header, HTML Report Format, Mass diagram (good for "interface as wide as implementation") (+10 more)

### Community 32 - "Decision"
Cohesion: 0.10
Nodes (19): 10. DecryptCIndex discovery model, 11. Provenance and repair, 1. Scope and output boundary, 2. Self-derived build profiles, 3. Signature and AOB policy, 4. Atomic live probing, 5. Persistent configuration and resolved state, 6. Offset Workbench TUI (+11 more)

### Community 33 - "FakeMemory"
Cohesion: 0.14
Nodes (25): closed_models_reject_unknown_fields(), current_schema_load_rederives_normalized_targets_from_captured_cpp_types(), fixture(), malformed_duplicate_identities_and_unsupported_schema_are_rejected(), missing_and_ambiguous_outcomes_enforce_exactly_one_semantics(), pinned_authority_rejects_binding_drift_and_forbidden_semantic_records(), pinned_fixture(), ReviewedBuildPinnedAuthority (+17 more)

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
Cohesion: 0.09
Nodes (37): acyclic(), executable_native_pointer_strengthens_one_competing_flags_candidate(), executable_native_strengthening_follows_the_live_member_when_relocated(), FieldTraversalEvidence, former_generic_function_flag_nominations(), former_generic_mask_and_live_cohort_path_admits_both_regression_candidates(), function_address(), function_flags_site_module() (+29 more)

### Community 39 - "Decision"
Cohesion: 0.24
Nodes (34): accepted_first_fname_word_drives_uenum_entry_orientation(), current_build_module(), current_build_replay_ignores_live_compatible_linker_mask_member_for_function_flags(), current_build_replay_rejects_two_closing_alignment_roles(), current_build_replay_selects_one_complete_reflection_layout(), equivalent_native_dispatch_sites_canonicalize_to_one_function_flags_candidate(), fname_companion_that_resolves_as_a_name_does_not_create_enum_index_ambiguity(), function_flags_selection_ignores_catalog_site_and_object_order() (+26 more)

### Community 40 - "Dumper domain context and offset-authority policy"
Cohesion: 0.14
Nodes (34): PropertyOffsetEncoding, ObjectInfo, ObjectSnapshot, HashMap, String, class_is(), cohort(), function_flag_candidates() (+26 more)

### Community 41 - "pe_dumper.rs"
Cohesion: 0.24
Nodes (11): parse_sections(), PeDumper, PeDumper<'a, M>, read_u16(), read_u32(), M, Path, Result (+3 more)

### Community 42 - "SdkSnapshot"
Cohesion: 0.10
Nodes (20): 1. UObject `NamePrivate` / FName field decoding, 2026-07-24 reflection-layout promotion update, 2026-07-25 SetupOffset / V3 promotion update, 2026-07-27 FunctionFlags locator correction, 2. FName component semantics, 3. GNames/FNameEntry decoding, 4. Class pointer decoding, 5. Outer pointer decoding (+12 more)

### Community 43 - "Single-pass, profile-driven SDK dump"
Cohesion: 0.33
Nodes (5): Consequences, Context, Decision, Rejected alternatives, Require a canonical-name overlay companion SDK

### Community 44 - "CaptureId"
Cohesion: 0.14
Nodes (21): RuntimeDiscoveryOutcome, OptionalCapability, Into, String, Vec, unsupported_optional_record(), component_velocity_record(), discover_component_velocity_from_transform() (+13 more)

### Community 45 - "Diagnosing Bugs"
Cohesion: 0.14
Nodes (13): Completion criterion — a tight loop that goes red, Diagnosing Bugs, Minimise, Non-deterministic bugs, Phase 1 — Build a feedback loop, Phase 2 — Reproduce + minimise, Phase 3 — Hypothesise, Phase 4 — Instrument (+5 more)

### Community 46 - "Option"
Cohesion: 0.13
Nodes (33): ResolvedBootstrap, capture(), capture_single_pass(), complete_gnames_stage(), complete_gobjects_stage(), complete_reflection_layout_stage(), CompletedGNamesStage, CompletedGObjectsStage (+25 more)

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
Cohesion: 0.16
Nodes (13): Duration, completed_counter_is_one_hundred_but_has_no_implicit_outcome(), incomplete_progress_never_rounds_to_one_hundred_percent(), PipelineStage, progress_report(), ProgressReport, Display, Drop (+5 more)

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

### Community 59 - "String"
Cohesion: 0.15
Nodes (13): LiveCapture, LiveCapture<'a, M>, LiveCaptureResult, LiveRuntimeCapture, Display, Error, Formatter, M (+5 more)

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
Cohesion: 0.06
Nodes (87): Serialize, step(), HexU64, closed_dependencies(), collect_dependencies(), compile_with_dependencies(), request_compiler_rejects_dependency_cycles(), request_expands_dependencies_deterministically() (+79 more)

### Community 78 - "ADR 0012: Schema 6 persists complete UObject and reflection recipes"
Cohesion: 0.40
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
Cohesion: 0.06
Nodes (77): ReviewedCodeIdentity, artifact_tree(), capture_bound(), capture_fixed_object_sample(), capture_fixture(), capture_live(), capture_then_publish_fixture(), capture_with_decrypt() (+69 more)

### Community 114 - ".new"
Cohesion: 0.05
Nodes (68): HashSet, accepts_single_and_double_question_mark_wildcards_identically(), AobPattern, capture_executable_sections(), captured_module_from_image(), current_build_fixture_resolves_all_three_embedded_locators(), decode_pattern_candidates(), decode_rip_relative_target() (+60 more)

### Community 115 - "discover_fixture_ownership"
Cohesion: 0.09
Nodes (32): test_discovered_bootstrap(), test_discovered_decrypt(), test_discovered_gnames(), test_discovered_gobjects(), current_engine(), current_fuobject_item_reads_live_pointer_at_offset_zero(), current_reflection_layout_matches_live_ue427_records(), current_secondary_name_index_uses_updated_low_word_recipe() (+24 more)

### Community 116 - "discover_component_transform"
Cohesion: 0.16
Nodes (24): discover_fixture_ownership(), discover_world_ownership(), discover_world_ownership_from_world(), ownership_chain_accepts_unrelated_acyclic_game_instance_outer(), ownership_chain_accepts_unrelated_acyclic_local_player_outer(), ownership_chain_discovers_complete_path_from_sdk_proved_unreferenced_gaps(), ownership_chain_discovers_mixed_pointer_recipes_without_reverse_outer_ownership(), ownership_chain_discovery_follows_every_relocated_member_and_array_component() (+16 more)

### Community 117 - "provenance"
Cohesion: 0.04
Nodes (45): Actor Array, Actor Container, Build-Pinned SDK Capture, Canonical Name Catalog, Canonical Name Overlay, Canonical terms, Capture Safety Policy, Core Offset Catalog (+37 more)

### Community 118 - ".new"
Cohesion: 0.26
Nodes (12): decode_setup_offset_program(), executable_window(), is_register(), OffsetProgramVm, register_family(), register_identity(), Instruction, Mnemonic (+4 more)

### Community 119 - "CaptureId"
Cohesion: 0.10
Nodes (21): 2026-07-25 build-pinned GNames locator correction, Accepted current-build code locator, Accessor-derived current-build fixture, Authority boundary, Closed decoder output, Closed decoder output, Current routine-pair fixture, Evidence ledger (+13 more)

### Community 120 - "Production bootstrap AOB research: `XeDecrypt` and `GNames`"
Cohesion: 0.08
Nodes (95): CapturedModule, canonical_gnames_count_transforms(), canonical_gnames_pointer_keys(), canonical_gnames_xe_keys(), canonical_user_address(), catalog_family_evidence(), catalog_gnames_root_recipe_executes_ordered_keyed_dereferences(), catalog_instruction_windows() (+87 more)

### Community 121 - "select_xe_decrypt_recipe"
Cohesion: 0.40
Nodes (4): Failure handling, First-milestone live acceptance procedure, Preconditions, Procedure

### Community 122 - "Canonical terms"
Cohesion: 0.18
Nodes (10): ADR 0017: Select runtime discovery targets before reattachment, Alias and recipe authority, Consequences, Context, Decision, Detached selection boundary, Goal-oriented targets, Per-target outcomes and publication (+2 more)

### Community 123 - "`GNames`"
Cohesion: 0.08
Nodes (24): 2026-07-24 implementation update: SDK-first runtime reattachment, 2026-07-25 build-pinned GObjects companion correction, 2026-07-25 build-pinned live acceptance, Acceptance gaps and limitations, Actor-container branch, Actor schema and validator do not fit the live shape, Anchored code site and bytes, Authority boundary (+16 more)

### Community 124 - "First-milestone live acceptance procedure"
Cohesion: 0.17
Nodes (27): aggregate_rejection_summary(), bootstrap_detector_report(), complete_fixture_publishes_fixed_schema_five_catalog_and_compilable_rust(), core_failure_still_writes_the_discovery_report_and_no_authoritative_pair(), discovery_report(), discovery_report_with_candidates(), enrichment_is_atomic_and_explicitly_null_without_blocking_core(), every_core_family_and_typed_failure_outcome_writes_only_a_report() (+19 more)

### Community 125 - "SdkSelector"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why does live reflection layout discovery report UEnum.Names/name-index ambiguity between offsets 0 and 4?, Source Nodes

### Community 126 - "engine.rs"
Cohesion: 0.21
Nodes (17): ActorArrayProbe, CandidateWindow, ComponentTransformProbe, contiguous_qword_windows(), nominate_exact_ownership_member(), nominate_ownership_member(), ownership_members_are_nominated_by_exact_typed_sdk_declarations(), OwnershipMemberNomination (+9 more)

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

### Community 131 - "managed_publication.rs"
Cohesion: 0.23
Nodes (16): forced_sdk_and_runtime_promotion_replace_managed_artifacts_only(), incomplete_stage_and_mid_promotion_failure_preserve_prior_managed_set(), promote(), promote_impl(), promote_runtime_complete(), promote_runtime_incomplete(), promote_sdk(), root() (+8 more)

### Community 132 - "Q: How do XeDecrypt Pattern Catalog candidates flow into patched-bytecode execution and LiveCapture acceptance?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How do XeDecrypt Pattern Catalog candidates flow into patched-bytecode execution and LiveCapture acceptance?, Source Nodes

### Community 133 - "Q: As based on the C:/Users/erdha/AppData/Local/Temp/dumper-handoff-dufWiD.md; we haven't test the pipeline from running the dumper. Lets run it and elevate it run as admin"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: As based on the C:/Users/erdha/AppData/Local/Temp/dumper-handoff-dufWiD.md; we haven't test the pipeline from running the dumper. Lets run it and elevate it run as admin, Source Nodes

### Community 134 - "ADR 0014: Make exact-identity build-pinned SDK capture the default"
Cohesion: 0.22
Nodes (8): ADR 0014: Make exact-identity build-pinned SDK capture the default, Consequences, Context, Date, Decision, Rejected alternatives, Status, Supersedes

### Community 135 - "capture_single_pass"
Cohesion: 0.07
Nodes (83): actor_array_path_generates_separate_pointer_and_array_components(), add_bootstrap_outputs(), add_decoder_function(), add_runtime_constant(), aggregate(), catalog_and_rust_have_exact_name_value_bijection_and_fixed_labels(), classify_manifest(), decoder_provenance_comment() (+75 more)

### Community 136 - "String"
Cohesion: 0.10
Nodes (19): Bootstrap and globals, Camera, health, and roster, Classification, Conclusion, Discovery bounds, Dumper offset-catalog integration evidence, Elevated production acceptance, Evidence boundary and build identity (+11 more)

### Community 137 - "Q: Based on these evidence, why it is showing error? Why can't we have a simple implementation from ../reference/TslDumper; perhaps it does not need many offsets?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Based on these evidence, why it is showing error? Why can't we have a simple implementation from ../reference/TslDumper; perhaps it does not need many offsets?, Source Nodes

### Community 138 - "Q: Based on the handoff, should GObjects ambiguity be solved by the offset-generator TUI with CRUD and alias naming?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Based on the handoff, should GObjects ambiguity be solved by the offset-generator TUI with CRUD and alias naming?, Source Nodes

### Community 139 - "Q: What is the percentage of our progress to solve this? Also what are we are kinda fighting for?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is the percentage of our progress to solve this? Also what are we are kinda fighting for?, Source Nodes

### Community 140 - "EngineDefinition"
Cohesion: 0.17
Nodes (14): default_declaration_relationships(), relationship_failure_states_round_trip_without_selecting_an_endpoint(), Display, Formatter, Into, Self, schema_ten_round_trips_exact_declaration_relationships(), SdkDeclarationIdentity (+6 more)

### Community 141 - "Q: What is the simplest way to make default run use a build-pinned current-build SDK path while preserving the existing semantic-discovery pipeline behind an explicit flag, and where are the CLI, capture, and test seams?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is the simplest way to make default run use a build-pinned current-build SDK path while preserving the existing semantic-discovery pipeline behind an explicit flag, and where are the CLI, capture, and test seams?, Source Nodes

### Community 142 - "discover_component_transform"
Cohesion: 0.12
Nodes (16): 1. Production authority is closed, 2. Bootstrap is independent semantic discovery, 3. Reflection authority means exact declaration identity, 4. Native offsets use bounded post-walk semantics, 5. Discovery is fail-closed and omission is explicit, 6. Every emitted value has machine-readable provenance, 7. Known values are test/debug oracles only, 8. Tests prove semantic authority (+8 more)

### Community 144 - ".new"
Cohesion: 0.17
Nodes (13): capture_normalizes_encrypted_object_wrapper_to_its_exact_sdk_target(), current_schema_round_trips_identity_evidence_and_zero_member_offset(), false_boolean_and_zero_layout_members_are_preserved(), later_walk_success_cannot_retroactively_authorize_gnames_bootstrap(), property(), provenance(), ResolvedProperty, BTreeSet (+5 more)

### Community 145 - "ADR 0015: Publish typed traversal recipes in Rust and JSON"
Cohesion: 0.33
Nodes (5): ADR 0015: Publish typed traversal recipes in Rust and JSON, Consequences, Context, Decision, Status

### Community 146 - "ADR 0016: Layer core offsets and runtime enrichment"
Cohesion: 0.33
Nodes (5): ADR 0016: Layer core offsets and runtime enrichment, Consequences, Context, Decision, Status

### Community 147 - "Internal-index decoder"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: On the stable branch we have correctly define that. Can you check it out?, Source Nodes

### Community 148 - "Q: Okay now the current state of our codebase is fully working and able to traverse and dump all the SDK we need. Now what I need is to not overcomplicate the current requirement. Currently I want it to have full pipeline to be generating an offset. So SDK is our reflection helper, but for XeDecrypt, UWorld, GameInstance, Actors, LocalPlayers, etc. It needed to attach the livegame then knowing which one is the correct and not null. After that mostly we able to traverse through SDK and publish an offset. Are there anything that I miss on this? Let me know. Lets do grill-with-docs"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay now the current state of our codebase is fully working and able to traverse and dump all the SDK we need. Now what I need is to not overcomplicate the current requirement. Currently I want it to have full pipeline to be generating an offset. So SDK is our reflection helper, but for XeDecrypt, UWorld, GameInstance, Actors, LocalPlayers, etc. It needed to attach the livegame then knowing which one is the correct and not null. After that mostly we able to traverse through SDK and publish an offset. Are there anything that I miss on this? Let me know. Lets do grill-with-docs, Source Nodes

### Community 149 - "Q: Yes I agree. Oh yea all the research is already on docs/research I hope you use it very carefully."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Yes I agree. Oh yea all the research is already on docs/research I hope you use it very carefully., Source Nodes

### Community 150 - "Q: Yes. All the pipeline exist on "Full Offset Tree_[unknowncheats.me]_.html""
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Yes. All the pipeline exist on "Full Offset Tree_[unknowncheats.me]_.html", Source Nodes

### Community 151 - "ModuleIdentity"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay lets try run again to elevate and debug it, Source Nodes

### Community 152 - "Q: Why does live reflection layout discovery report UFunction.FunctionFlags ambiguity between 0xF0 and 0x124?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why does live reflection layout discovery report UFunction.FunctionFlags ambiguity between 0xF0 and 0x124?, Source Nodes

### Community 153 - "provenance"
Cohesion: 0.15
Nodes (26): actor_array_discovers_encrypted_data_with_raw_actor_elements(), actor_array_discovers_raw_data_with_encrypted_actor_elements(), actor_array_discovers_the_unique_bounded_tarray_of_captured_actor_instances(), actor_array_discovery_follows_member_relocation_without_an_oracle_input(), actor_array_keeps_bounded_tombstones_and_duplicates_visible_without_weakening_identity(), actor_array_keeps_duplicate_semantic_arrays_ambiguous_even_when_they_share_storage(), actor_array_omits_a_value_when_no_candidate_has_actor_semantics(), actor_array_reports_read_failed_instead_of_selecting_from_incomplete_memory() (+18 more)

### Community 154 - "Q: Lets try to find these offsets. It able to find because of the UWorld is found. Remember that the pipeline is we attach it again based on the SDK and also TUI is for deciding where is the pipeline after attaching."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Lets try to find these offsets. It able to find because of the UWorld is found. Remember that the pipeline is we attach it again based on the SDK and also TUI is for deciding where is the pipeline after attaching., Source Nodes

### Community 155 - "BootstrapDiscoveryRecord"
Cohesion: 0.40
Nodes (5): Consequences, Context, Decision, Pattern-assisted current-invocation bootstrap discovery, Supersession

### Community 156 - "Option"
Cohesion: 0.12
Nodes (15): 1. Normal runtime is one linear pipeline, 2. Profiles are exact and manually maintained, 3. Memory transport is explicit, 4. PE Dump and machine-readable output are optional, 5. Traversal errors are reported without restarting the walk, 6. Discovery tooling is outside normal SDK generation, Acceptance criteria, Accepted operational baseline (+7 more)

### Community 157 - "discover_component_transform"
Cohesion: 0.29
Nodes (13): component_transform_emits_two_typed_records_from_one_common_multi_object_layout(), component_transform_equal_semantic_regions_remain_ambiguous(), component_transform_follows_relocated_layout_without_oracle_input(), component_transform_follows_relocated_translation_member_grammar(), component_transform_omits_both_values_when_no_layout_agrees(), component_transform_requires_diverse_location_samples(), component_transform_requires_exact_owned_scene_component_samples(), component_transform_requires_one_common_layout_across_all_objects() (+5 more)

### Community 158 - "Pattern-assisted current-invocation bootstrap discovery"
Cohesion: 0.42
Nodes (9): acknowledged_pawn_spec(), discover_selected_pointer_member(), exact_declaration_dependency(), selected_pointer_fixture(), selected_pointer_member_accepts_xe_and_rejects_null_only_state(), selected_pointer_member_follows_relocated_exact_declaration(), selected_pointer_member_keeps_duplicate_exact_declarations_ambiguous_and_serializable(), selected_pointer_member_keeps_two_valid_decodings_ambiguous() (+1 more)

### Community 159 - "Q: How does reflection property offset validation distinguish ElementSize stride from alignment and StructProperty referenced alignment?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How does reflection property offset validation distinguish ElementSize stride from alignment and StructProperty referenced alignment?, Source Nodes

### Community 160 - "SDK runtime-layout architecture recommendation"
Cohesion: 0.18
Nodes (10): Current implementation gaps, Decisive findings, Field-by-field disposition, GObjects has three decoding boundaries, Implementation sequence for the later `$implement` pass, Recommended module boundary, Reflection roles were inverted or flattened, Review conclusion (+2 more)

### Community 161 - "nominate_exact_ownership_member"
Cohesion: 0.17
Nodes (11): crate::engine::BitMix64, crate::engine::PointerDecoding, GObjectsItemLayoutValue, GObjectsSlotIdentityValue, GObjectsValue, PointerDecodingValue, From, PointerDecoding (+3 more)

### Community 162 - "discover_selected_pointer_member"
Cohesion: 0.42
Nodes (9): ActorsBranch, LocalPlayersPath, OwnershipBranch, PublishedArrayGeometry, PublishedPathEdge, PublishedPathRole, PublishedTransitionKind, RuntimeEnrichment (+1 more)

### Community 163 - "`XeDecrypt`"
Cohesion: 0.17
Nodes (12): 1. Bootstrap Semantic Discovery, 2. GObjects Reflection, 3. Runtime Semantic Discovery, Contributor checklist, Current-invocation semantic invariant, Dumper domain context and offset-authority policy, Fail-closed outcomes, Known values and research tools (+4 more)

### Community 164 - "Q: Do all the recommendation"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Do all the recommendation, Source Nodes

### Community 165 - "First-milestone reflection and runtime acceptance boundary"
Cohesion: 0.17
Nodes (12): Cheat Engine live semantic closure, Comparison index closes through retained GNames, Exact current-build programs, Ghidra consumer and data-flow evidence, Locked invocation identity, Non-zero number behavior, `OBJECT_ID_2` must remain separate, Production acceptance boundary (+4 more)

### Community 166 - "Q: What is the highest existing test seam for TUI-selected runtime discovery between SDK capture and same-PID reattachment, and which modules orchestrate it?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is the highest existing test seam for TUI-selected runtime discovery between SDK capture and same-PID reattachment, and which modules orchestrate it?, Source Nodes

### Community 167 - "GNamesDefinition"
Cohesion: 0.19
Nodes (14): append_gnames_keyed_call(), bind_runtime_dependencies(), blocked_target_outcomes(), build_target_outcome(), build_target_outcomes(), gnames_accessor(), gnames_consumer(), gworld_failure_record() (+6 more)

### Community 169 - "Q: Okay now I want you to $diagnosing-bugs and also compare with our SDK dumper with community's from. The community's dumper result is on `E:\E-Xenon\PUBG\SDK 2607.1.1.91` and our dumper's result is on output-selected-runtime; The difference is a lot. Our dumper's has 145 files and the community's is 711 files. Please compare and which one is the difference and investigate it."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay now I want you to $diagnosing-bugs and also compare with our SDK dumper with community's from. The community's dumper result is on `E:\E-Xenon\PUBG\SDK 2607.1.1.91` and our dumper's result is on output-selected-runtime; The difference is a lot. Our dumper's has 145 files and the community's is 711 files. Please compare and which one is the difference and investigate it., Source Nodes

### Community 170 - "ModuleIdentity"
Cohesion: 0.18
Nodes (11): Archived v2607 target identity is not an engine version, Compiled version records, Conclusion, Consequences for Dumper, Direct engine-version evidence in the archived v2607 image, Embedded metadata strings, Historical TslDumper evidence, Limitations and next proof step (+3 more)

### Community 171 - ".write_index"
Cohesion: 0.22
Nodes (8): Dump only the PE image, Dump the build-pinned SDK, Dump the fixed Core Offset Catalog, Dump the SDK and selected offsets, Dumper, Generate selected offsets from an existing capture, Quick start, Troubleshooting

### Community 172 - "GWorldSelectionFailure"
Cohesion: 0.14
Nodes (12): CurrentSchemaReplay, NoReadMemory, read_vec3(), ReplayObject, AtomicUsize, BTreeMap, BTreeSet, Instant (+4 more)

### Community 173 - "Keep runtime layout recipes typed and role-complete"
Cohesion: 0.33
Nodes (5): Consequences, Context, Decision, Keep runtime layout recipes typed and role-complete, Rejected alternatives

### Community 174 - "discover_selected_pointer_member"
Cohesion: 0.29
Nodes (6): Consequences, Context, Decision, Publish an authority-discriminated pinned SDK index, Rejected alternatives, Supersedes

### Community 175 - "output-selected-runtime-v2/DUMP/Engine_classes.h"
Cohesion: 0.29
Nodes (6): ADR 0013: Emit the SDK before runtime reattachment, Consequences, Context, Decision, Status, Supersedes

### Community 176 - "Q: Why did sdk_capture fail with UEnum.Names/name-index has no closing candidate?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why did sdk_capture fail with UEnum.Names/name-index has no closing candidate?, Source Nodes

### Community 177 - "FText"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay what about the struct that is named alike of this `u_217821sj`? Is that our problem or the GObjects itself being named that?, Source Nodes

### Community 178 - "Q: Okay then what about like these? E_009780ff04 _b01a55f6c8; // 0x0040(0x0001), UParticleModuleOrbit : U_70bcf80b27. Can we not able to fix those?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay then what about like these? E_009780ff04 _b01a55f6c8; // 0x0040(0x0001), UParticleModuleOrbit : U_70bcf80b27. Can we not able to fix those?, Source Nodes

### Community 179 - "FRotator"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should selected offsets be grouped, sourced, include FName decoders, and browsed in the TUI?, Source Nodes

### Community 180 - "TArray"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Improve the TUI UX: make group changing smooth and complete, make the SDK declaration tree identify inheritance, polymorphism, and super relationships, and support manual sorting., Source Nodes

### Community 181 - "FVector"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is the highest existing behavioral seam to test the agreed TUI group picker, manual Selected Offset Layout ordering, and exact SDK Declaration Relationships?, Source Nodes

### Community 182 - "Q: Okay yes please add it to the spec. So do the $to-spec"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay yes please add it to the spec. So do the $to-spec, Source Nodes

### Community 183 - "TMap"
Cohesion: 0.21
Nodes (7): DecryptEvidence, GNamesEvidence, GObjectsEvidence, ReflectionLayoutEvidence, SemanticUObjectTuple, BootstrapDiscoveryRecord, UObjectLayoutEvidence

### Community 184 - "Q: What is --canonical-sdk?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is --canonical-sdk?, Source Nodes

### Community 185 - "Q: Make canonical SDK processing mandatory rather than optional."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Make canonical SDK processing mandatory rather than optional., Source Nodes

### Community 186 - ".raw"
Cohesion: 0.29
Nodes (7): Bounded current-build discovery procedure, Phase 0: lock the invocation, Phase 1: find the UObject name consumer from its use, Phase 2: discover Class and Outer independently, Phase 3: validate a joint UObject tuple without a complete walk, Phase 4: run adversarial negatives, Phase 5: decide the reflection ABI and its name path

### Community 187 - "Internal-index decoder"
Cohesion: 0.33
Nodes (6): Consumer contract reconciliation, Independent full-pipeline blockers, Keep the production seam at one deep `LiveCapture` module, Pipeline architecture and readiness, Runtime path evidence needs a deeper detached interface, The Pattern Catalog is still an intended interface, not a runtime input

### Community 188 - "Required tests"
Cohesion: 0.40
Nodes (5): Candidate accounting and ambiguity, Capability and encrypted-code independence, Relocation, Required tests, Two-attachment handoff and provenance

### Community 189 - "Q: Where is the highest existing test seam for ReflectionLayout FunctionFlags candidate provenance from Pattern Catalog through complete layout selection, and what tests cover competing role candidates?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Where is the highest existing test seam for ReflectionLayout FunctionFlags candidate provenance from Pattern Catalog through complete layout selection, and what tests cover competing role candidates?, Source Nodes

### Community 191 - ".accepted_records"
Cohesion: 0.40
Nodes (5): First-milestone reflection and runtime acceptance boundary, Purpose, Reflection ABI acceptance, Remaining live acceptance work, World and native actor-container acceptance

### Community 192 - "Fingerprint stable code and bound runtime decrypt routines"
Cohesion: 0.29
Nodes (6): Consequences, Context, Decision, Fingerprint stable code and bound runtime decrypt routines, Rejected alternatives, Supersedes

### Community 193 - "TslGame build-pinned live acceptance — 2026-07-27"
Cohesion: 0.29
Nodes (6): Locator and runtime-decrypt evidence, Reflection safety evidence, Scope, Stable build identity, Successful elevated acceptance, TslGame build-pinned live acceptance — 2026-07-27

### Community 194 - "IdentityDecrypt"
Cohesion: 0.40
Nodes (5): Accepted consumer and AOB, Rejected locators and limitations, Semantic closure and rejected linker evidence, Target and build identity, TslGame FunctionFlags locator refresh — 2026-07-27

### Community 1314 - "F_1c7ee27811"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should Dumper recover current actor and ownership paths without catalog constants selecting values?, Source Nodes

### Community 1718 - "Q: Do all the recommendation regarding to solve the dumper hole."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Do all the recommendation regarding to solve the dumper hole., Source Nodes

### Community 1719 - "Q: Okay what about the RUNTIME_ENRICHMENT how can I fill this?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay what about the RUNTIME_ENRICHMENT how can I fill this?, Source Nodes

### Community 1720 - "Q: What about the command to run and show the TUI"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What about the command to run and show the TUI, Source Nodes

### Community 1721 - "Q: What is the command when I ran the ./output-selected-runtime ? It seems i unable to ran it again."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is the command when I ran the ./output-selected-runtime ? It seems i unable to ran it again., Source Nodes

### Community 1722 - "Q: The offset selections in output-selected-runtime are our reference and do not match the new one. How can I generate like those again?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: The offset selections in output-selected-runtime are our reference and do not match the new one. How can I generate like those again?, Source Nodes

### Community 1723 - "Q: Document how to run Dumper from source and generate offsets from an existing dump."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Document how to run Dumper from source and generate offsets from an existing dump., Source Nodes

### Community 1724 - "Q: Solve the UWorld->CurrentLevel pipeline into actors using the external executable in ../external as reference."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Solve the UWorld->CurrentLevel pipeline into actors using the external executable in ../external as reference., Source Nodes

### Community 1725 - "Q: What bounded candidate ranges does the actor-container discovery use?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What bounded candidate ranges does the actor-container discovery use?, Source Nodes

### Community 3659 - "FBombModeItemRuleDataTableRow"
Cohesion: 0.10
Nodes (34): complete_walk_accounts_for_every_reported_name_id(), complete_walk_extends_to_a_1024_byte_name_without_truncation(), current_build_definition_decodes_the_verified_root_metadata_and_entry_header(), CurrentBuildDecrypt, decompose_index(), empty_name_walk_entry(), GNames, GNamesDereferenceEvidence (+26 more)

### Community 6082 - "SelectedOffsetLayout"
Cohesion: 0.14
Nodes (19): applying_a_preview_order_requires_the_same_group_membership(), assignment_is_atomic_and_confirming_the_current_group_is_a_no_op(), explicit_groups_order_available_items_and_preserve_unavailable_slots(), failed_item_rename_leaves_the_layout_unchanged(), BTreeSet, Default, F, Result (+11 more)

### Community 6858 - "Q: How should offset-generator produce address.rs-like grouped sortable output and show each offset source in a scrollable TUI?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should offset-generator produce address.rs-like grouped sortable output and show each offset source in a scrollable TUI?, Source Nodes

### Community 6914 - "Persist the Selected Offset Layout separately from provenance"
Cohesion: 0.50
Nodes (3): Consequences, Considered options, Persist the Selected Offset Layout separately from provenance

## Knowledge Gaps
- **887 isolated node(s):** `block-dangerous-git.sh script`, `CapturePublication<'a>`, `LiveMemory<'a>`, `CapturedModuleDescription<'a>`, `Context hygiene` (+882 more)
  These have ≤1 connection - possible missing edges or undocumented components.
- **10 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Work-memory lessons

**Preferred sources** — corroborated by past sessions; start here.
- `TuiState` (10× useful, score=9.750911558)
- `SdkSnapshot` (10× useful, score=9.647673579)
- `reflection_layout.rs` (8× useful, score=7.707389666) _(code changed — re-verify)_
- `runtime_offsets.rs` (7× useful, score=6.753403275)
- `SelectionManifest` (6× useful, score=5.876434749)
- `ObjectSnapshot` (6× useful, score=5.808665917)
- `Runtime semantic authority for bootstrap and generated offsets` (6× useful, score=5.544139473)
- `offset_generator.rs` (5× useful, score=4.754668636)
- `capture_single_pass()` (5× useful, score=4.618094743)
- `LiveCapture` (4× useful, score=3.789699459)

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SdkSnapshot` connect `.new` to `Process Memory Transport`, `Driver Memory Operations`, `C++ SDK Emission`, `capture_single_pass`, `Decryption Support`, `Terminal User Interface`, `sdk_runtime.rs`, `Engine Runtime Discovery`, `EngineDefinition`, `PE Image Dumping`, `gworld.rs`, `provenance`, `GWorld Discovery`, `gworld.rs`, `Issue Tracking`, `Pattern-assisted current-invocation bootstrap discovery`, `Fail-Closed Results`, `FakeMemory`, `GNamesDefinition`, `CaptureId`, `TMap`, `String`, `Pattern-assisted current-invocation bootstrap discovery`, `CONTEXT.md`, `discover_component_transform`, `First-milestone live acceptance procedure`, `engine.rs`?**
  _High betweenness centrality (0.054) - this node is a cross-community bridge._
- **Why does `MemoryReader` connect `Command Line Interface` to `Bootstrap Discovery`, `SDK Dump Replay`, `Bootstrap Evidence Models`, `PE Image Dumping`, `gworld.rs`, `provenance`, `GWorld Discovery`, `Triage Label Vocabulary`, `Pattern-assisted current-invocation bootstrap discovery`, `game_version.rs`, `Option`, `Decision`, `Dumper domain context and offset-authority policy`, `GWorldSelectionFailure`, `CaptureId`, `Option`, `FBombModeItemRuleDataTableRow`, `CONTEXT.md`, `.new`, `discover_component_transform`, `Production bootstrap AOB research: `XeDecrypt` and `GNames``, `engine.rs`?**
  _High betweenness centrality (0.048) - this node is a cross-community bridge._
- **Why does `PointerDecrypt` connect `Production bootstrap AOB research: `XeDecrypt` and `GNames`` to `Driver Memory Operations`, `Command Line Interface`, `Bootstrap Evidence Models`, `Architecture Decisions`, `gworld.rs`, `provenance`, `GWorld Discovery`, `Pattern-assisted current-invocation bootstrap discovery`, `Option`, `CaptureId`, `Option`, `String`, `PlainGNamesHeapDecrypt`, `FBombModeItemRuleDataTableRow`, `CONTEXT.md`, `.new`, `discover_fixture_ownership`, `discover_component_transform`, `engine.rs`?**
  _High betweenness centrality (0.041) - this node is a cross-community bridge._
- **What connects `block-dangerous-git.sh script`, `CapturePublication<'a>`, `LiveMemory<'a>` to the rest of the system?**
  _887 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Actor Array Discovery` be split into smaller, more focused modules?**
  _Cohesion score 0.0671892497200448 - nodes in this community are weakly interconnected._
- **Should `Bootstrap Discovery` be split into smaller, more focused modules?**
  _Cohesion score 0.05280875236692615 - nodes in this community are weakly interconnected._
- **Should `Process Memory Transport` be split into smaller, more focused modules?**
  _Cohesion score 0.11470985155195682 - nodes in this community are weakly interconnected._