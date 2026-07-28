# Graph Report - Dumper  (2026-07-28)

## Corpus Check
- 263 files · ~365,097 words
- Verdict: corpus is large enough that graph structure adds value.

## Summary
- 4508 nodes · 11921 edges · 286 communities (273 shown, 13 thin omitted)
- Extraction: 100% EXTRACTED · 0% INFERRED · 0% AMBIGUOUS · INFERRED: 28 edges (avg confidence: 0.8)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `5359dddc`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- TuiState
- selected_publication.rs
- pattern_catalog.rs
- bootstrap_discovery.rs
- main.rs
- sdk_dump.rs
- pinned_sdk.rs
- offset_generator.rs
- canonical_names.rs
- live_capture.rs
- MemoryReader
- driver.rs
- sdk_dump_replay.rs
- GNames
- ObjectSnapshot
- Canonical terms
- bootstrap.rs
- Invocation
- SelectedOffsetLayout
- CaptureRequest
- current_build_module
- sdk_runtime.rs
- SdkProvenance
- decrypt.rs
- AggregateIdentity
- reflection_layout.rs
- Result
- Issue tracker: GitHub
- sdk_snapshot.rs
- DiscoveryDebugCandidate
- DecodedPropertyOffsetProgram
- Triage
- Process
- Result
- teach/SKILL.md
- gworld.rs
- Option
- runtime_offsets.rs
- provenance
- WordDecoder32
- What You Must Do When Invoked
- TslGame current-build index decoder and World-path research
- Codebase Design
- engine.rs
- ValidationEvidence
- .into_records
- PipelineStage
- memory.rs
- runtime_publication.rs
- During the session
- TslGame UObject, FName, and reflection-name decoder research
- SdkSnapshot
- Self
- BootstrapDiscoveryRecord
- Production bootstrap AOB research: `XeDecrypt` and `GNames`
- HTML Report Format
- Decision
- Dumper offset-catalog integration evidence
- managed_publication.rs
- RuntimeDiscoveryRecord
- Refresh Pattern Catalog
- template.sh
- Decision
- game_version.rs
- HexU32
- Decision
- EngineDefinition
- MemoryTuning
- MemoryReadResult
- pe_dumper.rs
- velocity_fixture
- resolve_catalog
- Single-pass, profile-driven SDK dump
- Decision
- Production bootstrap AOB research: `GWorld` / live `UWorld`
- RuntimeOffsetId
- Result
- Diagnosing Bugs
- ObjectWalkEntry
- Steps
- Test-Driven Development
- Process
- Steps
- wayfinder/SKILL.md
- CONTEXT.md
- Dumper domain context and offset-authority policy
- TslGame current-build name-index generator evidence
- DiscoveredGObjects
- transform_fixture
- For each issue the user raises
- ADR 0017: Select runtime discovery targets before reattachment
- SDK runtime-layout architecture recommendation
- TslGame Unreal Engine version evidence
- Ask Matt
- Workflow
- Migrate to Shoehorn
- Obsidian Vault
- ProcessMemory
- .with_protocol
- GWorldSelectionFailure
- Steps
- Scaffold Exercises
- to-spec/SKILL.md
- graphify reference: extra exports and benchmark
- ADR 0014: Make exact-identity build-pinned SDK capture the default
- Dumper
- Option
- Vec
- Process
- request-refactor-plan/SKILL.md
- <Questionnaire title>
- writing-shape/SKILL.md
- Ubiquitous Language
- Process
- SDK model authority for reflected offsets
- ADR 0013: Emit the SDK before runtime reattachment
- Fingerprint stable code and bound runtime decrypt routines
- Publish an authority-discriminated pinned SDK index
- Domain Docs
- TslGame build-pinned live acceptance — 2026-07-27
- Bounded current-build discovery procedure
- Agent skills
- writing-beats/SKILL.md
- graphify reference: query, path, explain
- C++ SDK as the primary automatic output
- ADR 0015: Publish typed traversal recipes in Rust and JSON
- ADR 0016: Layer core offsets and runtime enrichment
- Keep runtime layout recipes typed and role-complete
- Require a canonical-name overlay companion SDK
- batch_ranges
- loop-me/SKILL.md
- Pattern-assisted current-invocation bootstrap discovery
- Schema 5 requires pre-consumption bootstrap evidence
- ADR 0012: Schema 6 persists complete UObject and reflection recipes
- Issue Tracker
- .new
- First-milestone live acceptance procedure
- First-milestone reflection and runtime acceptance boundary
- Static implementation and consumer gaps
- TslGame FunctionFlags locator refresh — 2026-07-27
- Q: Fix all current git pre-commit errors
- Q: What Unreal Engine version does the current Tsl/TslGame target use, and can UE 4.23 be confirmed?
- Q: Assess current Dumper against ADR 0007 and confirm the Unreal Engine version used by TslGame
- Q: How should Dumper architecturally find GNames, GObjects, FNamePool-like layouts, and decryption while using TslDumper patterns without blind implementation?
- Q: Where should production AOB discovery meet Ghidra and Cheat Engine research while preserving exactly-once capture?
- Q: Where should a runtime-loaded YAML PatternCatalog enter production capture?
- Q: Okay thats for GNames, what about UWorld?
- Q: Continue the Dumper handoff with research and architectural analysis before confirming the full pipeline.
- Q: How do XeDecrypt Pattern Catalog candidates flow into patched-bytecode execution and LiveCapture acceptance?
- Q: As based on the C:/Users/erdha/AppData/Local/Temp/dumper-handoff-dufWiD.md; we haven't test the pipeline from running the dumper. Lets run it and elevate it run as admin
- Q: Based on the handoff, should GObjects ambiguity be solved by the offset-generator TUI with CRUD and alias naming?
- Q: Trace the full Dumper pipeline from live discovery and GObjects/reflection walking through SDK and generated offsets, then run it elevated to locate the blocker.
- Q: Based on these evidence, why it is showing error? Why can't we have a simple implementation from ../reference/TslDumper; perhaps it does not need many offsets?
- Q: What is the percentage of our progress to solve this? Also what are we are kinda fighting for?
- Q: What is the simplest way to make default run use a build-pinned current-build SDK path while preserving the existing semantic-discovery pipeline behind an explicit flag, and where are the CLI, capture, and test seams?
- Q: Okay now the current state of our codebase is fully working and able to traverse and dump all the SDK we need. Now what I need is to not overcomplicate the current requirement. Currently I want it to have full pipeline to be generating an offset. So SDK is our reflection helper, but for XeDecrypt, UWorld, GameInstance, Actors, LocalPlayers, etc. It needed to attach the livegame then knowing which one is the correct and not null. After that mostly we able to traverse through SDK and publish an offset. Are there anything that I miss on this? Let me know. Lets do grill-with-docs
- Q: Yes I agree. Oh yea all the research is already on docs/research I hope you use it very carefully.
- Q: Yes. All the pipeline exist on "Full Offset Tree_[unknowncheats.me]_.html"
- Q: On the stable branch we have correctly define that. Can you check it out?
- Q: Okay lets try run again to elevate and debug it
- Q: How does reflection property offset validation distinguish ElementSize stride from alignment and StructProperty referenced alignment?
- Q: Why does live reflection layout discovery report UEnum.Names/name-index ambiguity between offsets 0 and 4?
- Q: Why does live reflection layout discovery report UFunction.FunctionFlags ambiguity between 0xF0 and 0x124?
- Q: Lets try to find these offsets. It able to find because of the UWorld is found. Remember that the pipeline is we attach it again based on the SDK and also TUI is for deciding where is the pipeline after attaching.
- Q: Do all the recommendation
- Q: What is the highest existing test seam for TUI-selected runtime discovery between SDK capture and same-PID reattachment, and which modules orchestrate it?
- Q: Okay now I want you to $diagnosing-bugs and also compare with our SDK dumper with community's from. The community's dumper result is on `E:\E-Xenon\PUBG\SDK 2607.1.1.91` and our dumper's result is on output-selected-runtime; The difference is a lot. Our dumper's has 145 files and the community's is 711 files. Please compare and which one is the difference and investigate it.
- Q: Do all the recommendation regarding to solve the dumper hole.
- Q: Okay what about the RUNTIME_ENRICHMENT how can I fill this?
- Q: What about the command to run and show the TUI
- Q: What is the command when I ran the ./output-selected-runtime ? It seems i unable to ran it again.
- Q: The offset selections in output-selected-runtime are our reference and do not match the new one. How can I generate like those again?
- Q: Document how to run Dumper from source and generate offsets from an existing dump.
- Q: Solve the UWorld->CurrentLevel pipeline into actors using the external executable in ../external as reference.
- Q: What bounded candidate ranges does the actor-container discovery use?
- Q: How should Dumper recover current actor and ownership paths without catalog constants selecting values?
- Q: How should offset-generator produce address.rs-like grouped sortable output and show each offset source in a scrollable TUI?
- Q: How should selected offsets be grouped, sourced, include FName decoders, and browsed in the TUI?
- Q: Improve the TUI UX: make group changing smooth and complete, make the SDK declaration tree identify inheritance, polymorphism, and super relationships, and support manual sorting.
- Q: What is the highest existing behavioral seam to test the agreed TUI group picker, manual Selected Offset Layout ordering, and exact SDK Declaration Relationships?
- Q: Why did sdk_capture fail with UEnum.Names/name-index has no closing candidate?
- Q: Okay what about the struct that is named alike of this `u_217821sj`? Is that our problem or the GObjects itself being named that?
- Q: Okay then what about like these? E_009780ff04 _b01a55f6c8; // 0x0040(0x0001), UParticleModuleOrbit : U_70bcf80b27. Can we not able to fix those?
- Q: Okay yes please add it to the spec. So do the $to-spec
- Q: What is --canonical-sdk?
- Q: Make canonical SDK processing mandatory rather than optional.
- Q: Where is the highest existing test seam for ReflectionLayout FunctionFlags candidate provenance from Pattern Catalog through complete layout selection, and what tests cover competing role candidates?
- Q: How does the driver memory transport perform legacy/v2 reads and surface exact failures in live semantic capture?
- Q: Okay now continue to test the dumper via driver. As the TslGame is ready
- Q: Okay now lets run the Dumper by using pwsh7 and use driver communication to start the pipeline from SDK dumping to TUI to offset generation.
- Q: Okay now lets run the Dumper by using pwsh7 and use driver communication to start the pipeline from SDK dumping to TUI to offset generation.
- Q: Why did live SDK capture fail with UEnum.Names/name-index after GNames and GObjects completed?
- Q: Why did live SDK capture still report no UEnum.Names/name-index candidate after correcting entry +0 versus +4?
- Q: How can Process Memory Transport resolve the image base when Toolhelp module enumeration is access denied but ReadProcessMemory works?
- Q: Why did UEnum Names +0x58 with entry word +0x4 falsely pass live reflection selection?
- Q: Why did current exact_path selections using _hash property names fail even though the generated C++ SDK showed those fields?
- Q: Why did GWorld runtime discovery fail when --skip-data-sections was enabled even though the catalog decoded 16 direct-store targets?
- Q: How should LocalPawn runtime discovery select AcknowledgedPawn when schema-13 exposes only an obfuscated raw property name?
- sha256.rs
- hitl-loop.template.sh
- GLOSSARY.md Format
- writing-fragments/SKILL.md
- graphify reference: add a URL and watch a folder
- graphify reference: commit hook and native CLAUDE.md integration
- graphify reference: incremental update and cluster-only
- Interactive offset onboarding via `sig-review`
- SDK dump via `sdk-dump` subcommand ported from TslDumper
- Persist the Selected Offset Layout separately from provenance
- Q: Where should production AOB discovery meet live Ghidra and Cheat Engine evidence for current XeDecrypt and GNames?
- XorKeyDecrypt
- .validate
- graphify reference: GitHub clone and cross-repo merge
- graphify reference: transcribe video and audio
- PlainGNamesHeapDecrypt
- block-dangerous-git.sh
- extraction-spec.md
- agents/triage-labels.md
- pre-commit
- .githooks/README.md
- Result
- Vec
- Five different decoding roles
- ReviewedBuildPinnedAuthority
- Required tests
- Pipeline architecture and readiness
- First-milestone reflection and runtime acceptance boundary
- Q: How should ULevel ActorsForGC be discovered and published without misrepresenting reflected Engine_classes.h?
- select_function_flags_with_native_evidence
- discover_component_transform
- DriverReplayMemory
- discover_selected_pointer_member
- Semantic closure by family
- Vec
- Pattern Catalog family checklist
- 6. Hardcoded discovery envelopes and ABI assumptions
- Q: How should SDK declaration search avoid rebuilding the TUI tree for every keystroke?
- Q: Should the declaration kind filter support multiple kinds simultaneously or exactly one kind?
- Q: Summarize every accepted TUI performance and navigation recommendation before implementation, with examples.
- Q: How should SDK package names such as /Game/Engine/** be parsed into a hierarchical TUI tree without corrupting identity?
- 2. Default Build-Pinned SDK Capture: mixed constants and AOB locators
- 3. Production semantic route: Pattern Catalog AOBs
- 4. Runtime and non-AOB semantic discovery
- 7. Legacy, test, fixture, and research-only values
- resolve_catalog
- BrowserNode
- Q: Okay now I want to do $research especially regarding the SDK. We know some of them are like this (TslGame::*fdc37f7e0a::*c39f86b6f7) that alphanumerical struct is very essential or needed in our case of SDK Dumping. How can we ge tthose data with the real name of it, instead of the gibberish alphanumerical?
- ADR 0012: Schema 6 persists complete UObject and reflection recipes
- coordinate_eager_runtime_and_detached_selection
- CaptureId
- Q: How should the Offset Generator TUI make the SDK Declaration Tree responsive while adding optional kind filters, package paths, bounded search, and exact enum reference navigation without changing SDK authority?
- Q: Does the neo4j able to support a different domain or project?
- Q: How to do seaprate database or separate project on neo4j?
- Q: Okay now how can we ensure that our dumper doesn't have anything to be hardcoded for access,traverse,and enumerate TslGame when it is updating the game?
- select_function_flags_with_native_evidence
- .handle_key_at
- Q: Create a devcontainer directory that consists of docker-compose.yaml with Neo4j.
- .layout_rows
- Option
- Q: Also the when doing save and also generate please make it popup for the progress bar and also it is very hard to quit when opening TUI.
- Q: What is the highest test seam for eager one-attachment runtime capture, detached TUI selection, and combined selected publication?
- Pattern-assisted current-invocation bootstrap discovery
- normalized_args
- TemporalReplayMemory
- ADR 0015: Publish typed traversal recipes in Rust and JSON
- .new
- ADR 0016: Layer core offsets and runtime enrichment
- First-milestone live acceptance procedure
- PlainGNamesHeapDecrypt
- render_core_pointer
- Publish external-consumer coverage and the primary Actor List native layout
- Q: Okay now I want to do $research again, if the UWorld based on our research is alike of an array that sometime is null and live. Then how we can get the UWorld value? Then as well I want you to find all the offsets from ../external/src/game/address.rs to the $research as well. Find it from SDK.
- Q: I need to know where does the SDK come from and also where the offset come from
- Q: After finding UWorld from an AOB and verifying it as Engine.World, how do we get the Actors array when it is absent from the SDK?
- Q: As you say that the Actors unable to show as <Actor> instead of padding, because no FProperty describes it. How can we mitigate this?
- Q: What if the Actor address change? This Dumper function is to find all the offset as the executable changes, module base, etc.

## God Nodes (most connected - your core abstractions)
1. `SdkSnapshot` - 170 edges
2. `MemoryReader` - 122 edges
3. `TuiState` - 115 edges
4. `PointerDecrypt` - 105 edges
5. `CapturedModule` - 91 edges
6. `ObjectSnapshot` - 83 edges
7. `SdkDeclarationBrowser` - 74 edges
8. `FakeMemory` - 52 edges
9. `AggregateIdentity` - 52 edges
10. `Canonical terms` - 52 edges

## Surprising Connections (you probably didn't know these)
- `exact_identity_mismatch_performs_no_pinned_memory_reads()` --calls--> `NoReadMemory`  [INFERRED]
  src/pinned_sdk.rs → src/live_capture.rs
- `DetachedRuntimeDecision` --references--> `RuntimeDiscoveryRequest`  [EXTRACTED]
  src/main.rs → src/runtime_selection.rs
- `resolve_catalog()` --calls--> `resolve_fname_decoders()`  [INFERRED]
  src/selected_publication.rs → src/offset_generator.rs
- `validate_catalog()` --calls--> `validate_generated_decoder_function()`  [INFERRED]
  src/selected_publication.rs → src/offset_generator.rs
- `validate_external_consumer_catalog()` --calls--> `validate_external_consumer_coverage()`  [INFERRED]
  src/selected_publication.rs → src/offset_generator.rs

## Import Cycles
- None detected.

## Communities (286 total, 13 thin omitted)

### Community 0 - "TuiState"
Cohesion: 0.07
Nodes (107): CapturedModule, canonical_gnames_count_transforms(), canonical_gnames_pointer_keys(), canonical_gnames_xe_keys(), canonical_user_address(), catalog_family_evidence(), catalog_gnames_root_recipe_executes_ordered_keyed_dereferences(), catalog_instruction_windows() (+99 more)

### Community 1 - "selected_publication.rs"
Cohesion: 0.16
Nodes (20): runtime_dependency(), RuntimeOffsetId, alias_source_comment(), published_discovery_paths(), published_recipe_matches_target(), PublishedPathAlternative, PublishedPathRecipe, PublishedTargetRecipe (+12 more)

### Community 2 - "pattern_catalog.rs"
Cohesion: 0.07
Nodes (70): catalog_entry(), append_keyed_call(), catalog_rejects_duplicate_ids_unknown_kinds_and_decoder_mismatches(), catalog_rejects_static_or_executable_shapes_before_any_capture(), complete_catalog(), current_gnames_consumers_close_the_reviewed_accessor_root_recipe(), decode_all_canonicalizes_equivalent_rip_targets_across_sites(), decode_bounded_gnames_root_recipes() (+62 more)

### Community 3 - "bootstrap_discovery.rs"
Cohesion: 0.47
Nodes (12): binary_registers(), immediate_u32(), immediate_u64(), preceding_xor_key(), register_constant_before(), register_immediate(), register_immediate_u64(), Instruction (+4 more)

### Community 4 - "main.rs"
Cohesion: 0.09
Nodes (10): DetachedRuntimeDecision, initialize_tracing(), pinned_mode_rejects_semantic_and_post_sdk_options(), require_dumpable_snapshot(), RunRoute, select_run_route(), semantic_window_target_requires_the_tslgame_module_name(), validate_semantic_target_module() (+2 more)

### Community 5 - "sdk_dump.rs"
Cohesion: 0.07
Nodes (70): OnceLock, SdkModel, Sized, ResolvedCanonicalNames, ObjectInfo, aggregate_order_places_local_dependencies_before_consumers(), capture_includes_generated_types_and_derives_class_prefixes_from_inheritance(), cpp_enum_name() (+62 more)

### Community 6 - "pinned_sdk.rs"
Cohesion: 0.06
Nodes (77): ReviewedCodeIdentity, artifact_tree(), BoundCurrentBuild, capture_bound(), capture_fixed_object_sample(), capture_fixture(), capture_live(), capture_then_publish_fixture() (+69 more)

### Community 7 - "offset_generator.rs"
Cohesion: 0.06
Nodes (100): actor_array_path_generates_separate_pointer_and_array_components(), add_bootstrap_outputs(), add_decoder_function(), add_runtime_constant(), automatic_bootstrap_provenance(), catalog_and_rust_have_exact_name_value_bijection_and_fixed_labels(), classify_manifest(), decoder_provenance_comment() (+92 more)

### Community 8 - "canonical_names.rs"
Cohesion: 0.08
Nodes (59): aggregate(), aggregate_alias_rejects_each_independent_identity_and_inheritance_anchor(), aggregate_cpp_alias(), aggregates(), canonical_collision_is_rejected_deterministically(), canonical_collisions_are_rejected_in_every_generated_symbol_namespace(), canonical_cpp_keeps_raw_comments_and_uses_one_symbol_for_inheritance(), CanonicalAliasOutcome (+51 more)

### Community 9 - "live_capture.rs"
Cohesion: 0.15
Nodes (30): current_schema_replay(), current_schema_replay_accepts_bounded_xedecrypt_routine_reads(), current_schema_replay_accepts_zero_only_fname_number_cohort(), current_schema_replay_collapses_runtime_equivalent_gobjects_key_recipes(), current_schema_replay_crosses_sdk_json_then_same_attachment_runtime_gate(), current_schema_replay_ignores_untyped_reflection_member_prefixes(), current_schema_replay_rejects_distinct_xedecrypt_routine_identities(), current_schema_replay_rejects_readable_non_registry_uobject_roles() (+22 more)

### Community 10 - "MemoryReader"
Cohesion: 0.08
Nodes (47): AtomicU8, closes_to_gobjects_slot(), has_acyclic_outer_chain(), has_metaclass_closure(), IdentityDecrypt, PointerDecrypt, GObjectsItemLayout, Default (+39 more)

### Community 11 - "driver.rs"
Cohesion: 0.08
Nodes (54): command_name(), command_scoped_read_memory_v2_uses_a_fresh_connection_and_returns_classified_result(), complete_page_walk_round_trip_covers_resident_4k_2m_and_1g_mappings(), concurrent_page_table_change_retry_count_and_failing_level_are_preserved(), decoded(), deterministic_demand_zero_page_captures_all_non_resident_evidence(), deterministic_resident_4k_page_walk_captures_all_paging_evidence(), deterministic_untouched_page_becomes_readable_after_target_touch() (+46 more)

### Community 12 - "sdk_dump_replay.rs"
Cohesion: 0.17
Nodes (16): acyclic(), class_is(), decode_setup_offset_program(), DecodedPropertyOffsetProgram, executable_window(), is_aggregate(), is_property(), live_zero_element_sizes_do_not_erase_ue4_13_property_base_roles() (+8 more)

### Community 13 - "GNames"
Cohesion: 0.08
Nodes (36): CaptureSafetyPolicy, Result, complete_walk_accounts_for_every_reported_name_id(), complete_walk_extends_to_a_1024_byte_name_without_truncation(), current_build_definition_decodes_the_verified_root_metadata_and_entry_header(), CurrentBuildDecrypt, decompose_index(), empty_name_walk_entry() (+28 more)

### Community 14 - "ObjectSnapshot"
Cohesion: 0.15
Nodes (36): align_up(), array_layout_candidates(), CandidateWindow, captured_instance_addresses(), contiguous_qword_windows(), decode_pointer(), discover_actor_array_candidate(), discover_actor_gc_array_epoch_from_world() (+28 more)

### Community 15 - "Canonical terms"
Cohesion: 0.04
Nodes (52): Actor Array, Actor Container, Actor GC List, Build-Pinned SDK Capture, Canonical Name Catalog, Canonical Name Overlay, Canonical terms, Capture Safety Policy (+44 more)

### Community 16 - "bootstrap.rs"
Cohesion: 0.20
Nodes (12): capture_normalizes_encrypted_object_wrapper_to_its_exact_sdk_target(), current_capture_retains_exact_direct_array_and_set_enum_references(), derive_enum_references(), false_boolean_and_zero_layout_members_are_preserved(), later_walk_success_cannot_retroactively_authorize_gnames_bootstrap(), pre_gnames_bootstrap_accepts_only_the_two_prior_stages(), preconsumption_bootstrap_rejects_reordered_stages(), property() (+4 more)

### Community 17 - "Invocation"
Cohesion: 0.05
Nodes (40): Branch, Co-location, Cognitive Load, Completion Criterion, Context Load, Context Pointer, Description, Duplication (+32 more)

### Community 18 - "SelectedOffsetLayout"
Cohesion: 0.14
Nodes (21): applying_a_preview_order_requires_the_same_group_membership(), assignment_is_atomic_and_confirming_the_current_group_is_a_no_op(), explicit_groups_order_available_items_and_preserve_unavailable_slots(), failed_item_rename_leaves_the_layout_unchanged(), is_locked_item(), locked_core_items_cannot_be_deleted_or_renamed_but_can_move_and_reorder(), BTreeSet, Default (+13 more)

### Community 19 - "CaptureRequest"
Cohesion: 0.10
Nodes (19): CaptureRequest, current_capture_safety_policy_has_reviewed_registry_boundaries(), deferred_omissions_do_not_block_but_a_required_omission_does(), eager_runtime_attempts_every_closed_target_once(), first_milestone_requires_only_included_runtime_results(), OptionalCapability, OutputProfile, ProfileRequirements (+11 more)

### Community 20 - "current_build_module"
Cohesion: 0.15
Nodes (17): capture_and_emit(), capture_and_emit_with_decision(), capture_failure_bundle_preserves_the_original_error_and_phase_authority(), CaptureAndEmitResult, CapturePhase, CapturePublication, CapturePublication<'a>, CaptureTarget (+9 more)

### Community 21 - "sdk_runtime.rs"
Cohesion: 0.14
Nodes (20): DiscoveryStatus, build_live_runtime_capture_catalog(), discovery_diagnostic(), external_mapping_items(), ExternalConsumerCoverageOutcome, ExternalConsumerCoverageReport, ExternalConsumerCoverageResult, LiveRuntimeCaptureCatalog (+12 more)

### Community 22 - "SdkProvenance"
Cohesion: 0.09
Nodes (46): AtomicBool, JoinHandle, capture_and_emit_from_module(), capture_and_emit_replay(), command_scoped_driver_sdk_dump_replay(), compact_driver_fixture(), current_build_fixture(), current_build_module() (+38 more)

### Community 23 - "decrypt.rs"
Cohesion: 0.11
Nodes (27): AtomicU64, c_void, KeyedXeDecryptFn, capture_bounded_xe_shellcode(), capture_keyed_shellcode(), decoded_xe_routine_extent(), decodes_the_complete_current_keyed_routine_through_its_return(), DefaultXeDecryptAbi (+19 more)

### Community 24 - "AggregateIdentity"
Cohesion: 0.09
Nodes (35): Box, RawValue, aggregate(), property(), selector_for(), Artifacts, CapturedRegistries, CaptureInput (+27 more)

### Community 25 - "reflection_layout.rs"
Cohesion: 0.12
Nodes (37): cohort(), executable_native_pointer_strengthens_one_competing_flags_candidate(), executable_native_strengthening_follows_the_live_member_when_relocated(), former_generic_function_flag_nominations(), former_generic_mask_and_live_cohort_path_admits_both_regression_candidates(), function_address(), function_flag_candidates(), has_primary_type_role() (+29 more)

### Community 26 - "Result"
Cohesion: 0.06
Nodes (30): Authorization and blockers, Baseline failures, Build identity, Build-pinned promotion, Canonical names and selectors, Duplicate-surface audit, Non-AOB semantic closure, Pattern-family evidence (+22 more)

### Community 27 - "Issue tracker: GitHub"
Cohesion: 0.06
Nodes (30): Before exploring, read these, Domain Docs, File structure, Flag ADR conflicts, Use the glossary's vocabulary, Conventions, Issue tracker: GitHub, Pull requests as a triage surface (+22 more)

### Community 28 - "sdk_snapshot.rs"
Cohesion: 0.09
Nodes (42): actor_array_path_keeps_the_pointer_boundary_typed(), atomic_write(), closed_models_reject_unknown_fields(), current_schema_load_rederives_normalized_targets_from_captured_cpp_types(), current_schema_round_trips_identity_evidence_and_zero_member_offset(), enriched_eager_accounting_requires_every_supported_target_exactly_once(), fixture(), immediately_preceding_schema_retains_typed_enum_navigation() (+34 more)

### Community 29 - "DiscoveryDebugCandidate"
Cohesion: 0.18
Nodes (13): decoded_reflection_facts(), DecodedReflectionFacts, function_flags_selection_is_relocation_invariant(), FunctionFlagsConsumerFact, legacy_v1_candidate_closes(), legacy_v1_layout(), relocate_retained_functions(), select_from_catalog_with_runtime_module() (+5 more)

### Community 30 - "DecodedPropertyOffsetProgram"
Cohesion: 0.15
Nodes (43): actor_gc_fixture(), actor_gc_list_publishes_a_complete_typed_runtime_sdk_companion(), actor_list_omission_withholds_native_aliases_but_keeps_sdk_alias(), actor_list_publication_preserves_each_pointer_recipe_independently(), actor_list_publishes_separate_property_runtime_aliases_and_typed_recipe(), compile_cpp_header(), compile_rust_catalog(), complete_external_consumer_coverage_publishes_accepted_items_and_typed_omissions() (+35 more)

### Community 31 - "Triage"
Cohesion: 0.06
Nodes (29): Bad agent brief, Behavioral, not procedural, Complete acceptance criteria, Durability over precision, Examples, Explicit scope boundaries, Good agent brief (bug), Good agent brief (enhancement) (+21 more)

### Community 32 - "Process"
Cohesion: 0.07
Nodes (27): 1. State the question, 2. Pick the language, 3. Isolate the logic in a portable module, 4. Build the smallest TUI that exposes the state, 5. Make it runnable in one command, 6. Hand it over, 7. Capture the answer and the prototype, Anti-patterns (+19 more)

### Community 33 - "Result"
Cohesion: 0.07
Nodes (28): Capture runtime eagerly before detached selection and publish one combined selected catalog, Combined physical artifact with preserved authority sections, Complete GNames and GObjects recipes, Context, Decision, Eager runtime outcomes and detached publication selection, Failure boundaries, Illustrative generated Rust (+20 more)

### Community 34 - "teach/SKILL.md"
Cohesion: 0.07
Nodes (25): Learning Record Format, Numbering, Optional sections, Supersession, Template, What does _not_ qualify, When to write a learning record, MISSION.md Format (+17 more)

### Community 35 - "gworld.rs"
Cohesion: 0.15
Nodes (21): HashSet, WritableSection, catalog_route_reads_only_authorized_store_when_bulk_data_capture_is_skipped(), catalog_route_uses_only_authorized_direct_store_targets_without_writable_fallback(), catalog_storage_qword(), decoded_worlds(), discover(), discover_from_catalog() (+13 more)

### Community 36 - "Option"
Cohesion: 0.14
Nodes (5): MouseEvent, BrowserTreeRow, ensure_index_visible(), incremental_field_filters_and_unsaved_quit_prompt_work(), TuiState

### Community 37 - "runtime_offsets.rs"
Cohesion: 0.23
Nodes (17): actor_array_discovers_encrypted_data_with_raw_actor_elements(), actor_array_discovers_raw_data_with_encrypted_actor_elements(), actor_array_discovers_the_unique_bounded_tarray_of_captured_actor_instances(), actor_array_discovery_follows_independently_relocated_geometry_and_addresses(), actor_array_discovery_follows_member_relocation_without_an_oracle_input(), actor_array_keeps_bounded_tombstones_and_duplicates_visible_without_weakening_identity(), actor_array_keeps_duplicate_semantic_arrays_ambiguous_even_when_they_share_storage(), actor_array_omits_a_value_when_no_candidate_has_actor_semantics() (+9 more)

### Community 38 - "provenance"
Cohesion: 0.08
Nodes (42): DecryptEvidence, GNamesEvidence, GObjectsEvidence, ReflectionLayoutEvidence, DiscoveredBootstrap, DiscoveredGNames, SemanticUObjectTuple, ResolvedBootstrap (+34 more)

### Community 39 - "WordDecoder32"
Cohesion: 0.13
Nodes (12): crate::engine::BitMix64, crate::engine::PointerDecoding, GObjectsItemLayoutValue, GObjectsValue, PointerDecodingValue, From, PointerDecoding, SdkAuthorityModel (+4 more)

### Community 40 - "What You Must Do When Invoked"
Cohesion: 0.08
Nodes (24): For /graphify add and --watch, For /graphify query, For the commit hook and native CLAUDE.md integration, For --update and --cluster-only, /graphify, Honesty Rules, Interpreter guard for subcommands, Part A - Structural extraction for code files (+16 more)

### Community 41 - "TslGame current-build index decoder and World-path research"
Cohesion: 0.07
Nodes (30): 2026-07-24 implementation update: SDK-first runtime reattachment, 2026-07-25 build-pinned GObjects companion correction, 2026-07-25 build-pinned live acceptance, Acceptance gaps and limitations, Actor-container branch, Actor schema and validator do not fit the live shape, Anchored code site and bytes, Authority boundary (+22 more)

### Community 42 - "Codebase Design"
Cohesion: 0.09
Nodes (21): 1. In-process, 2. Local-substitutable, 3. Remote but owned (Ports & Adapters), 4. True external (Mock), Deepening, Dependency categories, Seam discipline, Testing strategy: replace, don't layer (+13 more)

### Community 43 - "engine.rs"
Cohesion: 0.32
Nodes (14): build_snapshot(), count_starred_selectors(), file_record(), git_status(), main(), parse_args(), parse_pattern_catalog(), parse_rust_surface() (+6 more)

### Community 44 - "ValidationEvidence"
Cohesion: 0.28
Nodes (16): interactive_terminal(), lexical_normalize(), main(), Result, run_build_pinned(), run_full(), run_offset_generator(), run_pattern_catalog() (+8 more)

### Community 45 - ".into_records"
Cohesion: 0.24
Nodes (14): ActorComponentPair, component_velocity_discovers_one_common_two_epoch_member_with_moving_and_stationary_samples(), component_velocity_equal_semantic_members_remain_ambiguous(), component_velocity_follows_member_relocation_without_oracle_input(), component_velocity_omits_when_no_vector_agrees_with_temporal_displacement(), component_velocity_rejects_a_stale_actor_component_identity(), component_velocity_rejects_insufficient_or_unbounded_elapsed_time(), component_velocity_rejects_root_component_identity_change_between_epochs() (+6 more)

### Community 46 - "PipelineStage"
Cohesion: 0.16
Nodes (13): completed_counter_is_one_hundred_but_has_no_implicit_outcome(), incomplete_progress_never_rounds_to_one_hundred_percent(), PipelineStage, progress_report(), ProgressReport, Display, Drop, Duration (+5 more)

### Community 47 - "memory.rs"
Cohesion: 0.12
Nodes (20): batch_ranges(), driver_batch_safe(), enumerate_process_ids(), module_base_falls_back_to_the_main_image_peb_when_toolhelp_is_denied(), module_base_keeps_a_successful_toolhelp_result_without_peb_fallback(), module_base_reports_both_toolhelp_and_peb_failures(), ProcessCandidate, rank_process_candidates() (+12 more)

### Community 48 - "runtime_publication.rs"
Cohesion: 0.13
Nodes (15): 1. Why are the five symbols missing?, 2. What authority supplies each missing symbol?, 3. Can `UWORLD` be recovered by traversing all objects at runtime?, 4. Which required path members actually exist in the captured SDK?, 5. What does the Actors example establish?, 6. Why are `GAME_INSTANCE`, `LOCAL_PLAYERS`, and `PLAYER_CONTROLLER` absent as flat constants while their values are in recipes?, 7. What should a later implementation session verify or change?, Answers (+7 more)

### Community 49 - "During the session"
Cohesion: 0.09
Nodes (19): ADR Format, Numbering, Optional sections, Template, What qualifies, When to offer an ADR, CONTEXT.md Format, Rules (+11 more)

### Community 50 - "TslGame UObject, FName, and reflection-name decoder research"
Cohesion: 0.07
Nodes (29): 1. UObject `NamePrivate` / FName field decoding, 2026-07-24 reflection-layout promotion update, 2026-07-25 SetupOffset / V3 promotion update, 2026-07-27 FunctionFlags locator correction, 2026-07-27 UEnum entry-orientation correction, 2. FName component semantics, 3. GNames/FNameEntry decoding, 4. Class pointer decoding (+21 more)

### Community 51 - "SdkSnapshot"
Cohesion: 0.21
Nodes (38): coherent_empty_enums_do_not_erase_the_evidenced_names_role(), current_build_module(), current_build_replay_ignores_live_compatible_linker_mask_member_for_function_flags(), current_build_replay_rejects_two_closing_alignment_roles(), current_build_replay_selects_one_complete_reflection_layout(), equivalent_native_dispatch_sites_canonicalize_to_one_function_flags_candidate(), function_flags_selection_ignores_catalog_site_and_object_order(), isolated_property_and_function_metadata_outliers_do_not_erase_roles() (+30 more)

### Community 52 - "Self"
Cohesion: 0.15
Nodes (15): build_relationship_index(), default_declaration_relationships(), relationship_failure_states_round_trip_without_selecting_an_endpoint(), BTreeSet, Into, Item, Iterator, Self (+7 more)

### Community 53 - "BootstrapDiscoveryRecord"
Cohesion: 0.10
Nodes (41): CrosstermBackend, Event, KeyEvent, ProjectedBrowserRow, alias_rename_dialog_is_visible_and_enter_commits(), declaration_kind_popup_applies_atomically_and_escape_discards_the_draft(), destination_picker_is_filterable_cancellable_and_commits_one_atomic_move(), drive_save_progress() (+33 more)

### Community 54 - "Production bootstrap AOB research: `XeDecrypt` and `GNames`"
Cohesion: 0.10
Nodes (21): 2026-07-25 build-pinned GNames locator correction, Accepted current-build code locator, Accessor-derived current-build fixture, Authority boundary, Closed decoder output, Closed decoder output, Current routine-pair fixture, Evidence ledger (+13 more)

### Community 55 - "HTML Report Format"
Cohesion: 0.10
Nodes (18): Call-graph collapse, Candidate card, Cross-section (good for layered shallowness), Diagram patterns, Hand-built boxes-and-arrows (when Mermaid's layout fights you), Header, HTML Report Format, Mass diagram (good for "interface as wide as implementation") (+10 more)

### Community 56 - "Decision"
Cohesion: 0.10
Nodes (19): 10. DecryptCIndex discovery model, 11. Provenance and repair, 1. Scope and output boundary, 2. Self-derived build profiles, 3. Signature and AOB policy, 4. Atomic live probing, 5. Persistent configuration and resolved state, 6. Offset Workbench TUI (+11 more)

### Community 57 - "Dumper offset-catalog integration evidence"
Cohesion: 0.10
Nodes (19): Bootstrap and globals, Camera, health, and roster, Classification, Conclusion, Discovery bounds, Dumper offset-catalog integration evidence, Elevated production acceptance, Evidence boundary and build identity (+11 more)

### Community 58 - "managed_publication.rs"
Cohesion: 0.23
Nodes (16): forced_sdk_and_runtime_promotion_replace_managed_artifacts_only(), incomplete_stage_and_mid_promotion_failure_preserve_prior_managed_set(), promote(), promote_impl(), promote_runtime_complete(), promote_runtime_incomplete(), promote_sdk(), root() (+8 more)

### Community 59 - "RuntimeDiscoveryRecord"
Cohesion: 0.11
Nodes (31): ObjectSnapshot, HashMap, component_transform_discovery(), component_velocity_record(), component_velocity_reports_read_failed_for_an_incomplete_epoch(), ComponentTransformCandidate, ComponentTransformProbe, ComponentVelocityCandidate (+23 more)

### Community 60 - "Refresh Pattern Catalog"
Cohesion: 0.11
Nodes (17): Evidence record, GNames, GObjects, GWorld, Pattern Catalog family checklist, ReflectionLayout, Semantic closure by family, UObjectLayout (+9 more)

### Community 61 - "template.sh"
Cohesion: 0.22
Nodes (16): ask(), ask_secret(), banner(), _clear(), finish(), note(), open_url(), pause() (+8 more)

### Community 62 - "Decision"
Cohesion: 0.11
Nodes (18): 10. TslDumper is a read-only behavioral oracle, 1. Progress and terminal outcomes are separate, 2. Normal process memory is the default Dumper transport, 3. Live reads and local checking have a hard boundary, 4. GNames validation is a complete walk, 5. Every finalist receives a complete GObjects Walk, 6. Capture epochs prevent mixed live state, 7. Parallelism is bounded and deterministic (+10 more)

### Community 63 - "game_version.rs"
Cohesion: 0.23
Nodes (16): detect_from_memory(), detects_current_live_tslgame_version_through_driver(), extend_version_scan(), find_rdata_section(), find_version_markers(), is_version_char(), parse_version_at(), read_u16() (+8 more)

### Community 64 - "HexU32"
Cohesion: 0.25
Nodes (11): AliasAction, automatic_discoveries_are_visible_but_not_editable_selections(), BrowserNode, BrowserRow, GroupPickerState, InputMode, KindFilterState, LayoutGrabState (+3 more)

### Community 65 - "Decision"
Cohesion: 0.11
Nodes (17): 10. Cleanup and repository boundary, 1. Product and command surface, 2. Reference-style bootstrap scanning, 3. Memory and traversal, 4. TslDumper-compatible SDK output, 5. SDK index boundary, 6. Offset Generator scope, 7. Selection manifest and generated Rust (+9 more)

### Community 66 - "EngineDefinition"
Cohesion: 0.08
Nodes (36): test_discovered_bootstrap(), test_discovered_decrypt(), test_discovered_gnames(), test_discovered_gobjects(), current_engine(), current_fuobject_item_reads_live_pointer_at_offset_zero(), current_reflection_layout_matches_live_ue427_records(), current_secondary_name_index_uses_updated_low_word_recipe() (+28 more)

### Community 67 - "MemoryTuning"
Cohesion: 0.21
Nodes (10): AttachedProcess, driver_attachment_uses_the_protocol_advertised_by_the_server(), find_module_base(), MemoryTransport, MemoryTuning, query_working_set_size(), Default, Display (+2 more)

### Community 68 - "MemoryReadResult"
Cohesion: 0.19
Nodes (8): capture_ranges_deduplicates_equal_live_reads(), configure_compute_workers(), MemoryReadOutcome, MemoryReadResult, From, Into, Self, String

### Community 69 - "pe_dumper.rs"
Cohesion: 0.24
Nodes (11): parse_sections(), PeDumper, PeDumper<'a, M>, read_u16(), read_u32(), M, Path, Result (+3 more)

### Community 70 - "velocity_fixture"
Cohesion: 0.25
Nodes (12): function_flags_consumer_facts(), is_register(), OffsetProgramVm, register_family(), register_identity(), Instruction, Mnemonic, Option (+4 more)

### Community 71 - "resolve_catalog"
Cohesion: 0.11
Nodes (18): 1. Runtime FName/UObject/FField reflection: exact shipped identity, 2. Same-build source, UHT products, rename maps, and PDBs: possible exact original spelling, 3. Cooked assets, packages, metadata, and redirects: sometimes an exact mapping, 4. Historical/version-correlated SDKs: candidate recovery, not automatic proof, 5. Heuristic/canonical overlays: readable SDK without corrupting identity, Hard facts and inferences, Immediate conclusion for the concrete path, Phase A — retain the raw evidence first (+10 more)

### Community 72 - "Single-pass, profile-driven SDK dump"
Cohesion: 0.12
Nodes (15): 1. Normal runtime is one linear pipeline, 2. Profiles are exact and manually maintained, 3. Memory transport is explicit, 4. PE Dump and machine-readable output are optional, 5. Traversal errors are reported without restarting the walk, 6. Discovery tooling is outside normal SDK generation, Acceptance criteria, Accepted operational baseline (+7 more)

### Community 73 - "Decision"
Cohesion: 0.12
Nodes (16): 1. Production authority is closed, 2. Bootstrap is independent semantic discovery, 3. Reflection authority means exact declaration identity, 4. Native offsets use bounded post-walk semantics, 5. Discovery is fail-closed and omission is explicit, 6. Every emitted value has machine-readable provenance, 7. Known values are test/debug oracles only, 8. Tests prove semantic authority (+8 more)

### Community 74 - "Production bootstrap AOB research: `GWorld` / live `UWorld`"
Cohesion: 0.12
Nodes (16): Build identity, Class closure, Cross-check against supplied working constants, Current-build accounting, Evidence ledger, Existing direct-store pattern, Ghidra readers, GObjects membership and internal index (+8 more)

### Community 75 - "RuntimeOffsetId"
Cohesion: 0.27
Nodes (10): CanonicalDisplayProjection, read_tui_event(), Duration, Option, PathBuf, Self, run(), run_runtime_selection() (+2 more)

### Community 76 - "Result"
Cohesion: 0.31
Nodes (3): CapturedRanges, CapturedRead, BTreeMap

### Community 77 - "Diagnosing Bugs"
Cohesion: 0.14
Nodes (13): Completion criterion — a tight loop that goes red, Diagnosing Bugs, Minimise, Non-deterministic bugs, Phase 1 — Build a feedback loop, Phase 2 — Reproduce + minimise, Phase 3 — Hypothesise, Phase 4 — Instrument (+5 more)

### Community 78 - "ObjectWalkEntry"
Cohesion: 0.26
Nodes (14): attach_capture_target(), CaptureArgs, Cli, Commands, LiveArgs, OffsetGeneratorArgs, PatternCatalogArgs, PatternCatalogCommand (+6 more)

### Community 79 - "Steps"
Cohesion: 0.15
Nodes (12): 1. Detect package manager, 2. Install dependencies, 3. Initialize Husky, 4. Create `.husky/pre-commit`, 5. Create `.lintstagedrc`, 6. Create `.prettierrc` (if missing), 7. Verify, 8. Commit (+4 more)

### Community 80 - "Test-Driven Development"
Cohesion: 0.15
Nodes (10): Designing for Mockability, When to Mock, Anti-patterns, Rules of the loop, Seams — where tests go, Test-Driven Development, What a good test is, Bad Tests (+2 more)

### Community 81 - "Process"
Cohesion: 0.15
Nodes (12): 1. Gather context, 2. Explore the codebase (optional), 3. Draft vertical slices, 4. Quiz the user, 5. Publish the tickets to the configured tracker, Acceptance criteria, Blocked by, <NN> — <Ticket title> (+4 more)

### Community 82 - "Steps"
Cohesion: 0.17
Nodes (11): 1. Detect the environment, 2. Install dependency-cruiser, 3. Write the config, 4. Wire it into the checks, 5. Scaffold the example package, 6. Prove the rules bite, 7. Document the convention, Notes (+3 more)

### Community 83 - "wayfinder/SKILL.md"
Cohesion: 0.17
Nodes (11): Chart the map, Fog of war, Invocation, Out of scope, Plan, don't do, Refer by name, The Map, The map body (+3 more)

### Community 84 - "CONTEXT.md"
Cohesion: 0.19
Nodes (3): Consequences, Considered options, Persist the Selected Offset Layout separately from provenance

### Community 85 - "Dumper domain context and offset-authority policy"
Cohesion: 0.17
Nodes (12): 1. Bootstrap Semantic Discovery, 2. GObjects Reflection, 3. Runtime Semantic Discovery, Contributor checklist, Current-invocation semantic invariant, Dumper domain context and offset-authority policy, Fail-closed outcomes, Known values and research tools (+4 more)

### Community 86 - "TslGame current-build name-index generator evidence"
Cohesion: 0.17
Nodes (12): Cheat Engine live semantic closure, Comparison index closes through retained GNames, Exact current-build programs, Ghidra consumer and data-flow evidence, Locked invocation identity, Non-zero number behavior, `OBJECT_ID_2` must remain separate, Production acceptance boundary (+4 more)

### Community 87 - "DiscoveredGObjects"
Cohesion: 0.11
Nodes (17): 1. Loading is wasteful but bounded, 2. Projection dominates the perceived hang, 3. Rendering is already viewport-sliced, 4. Search multiplies the same work, A. Build a detached navigation index once, B. Expose a lazy/range browser projection, C. Separate search results from tree expansion, Complexity and memory tradeoffs (+9 more)

### Community 88 - "transform_fixture"
Cohesion: 0.21
Nodes (7): FakeTargetValidation, FakeUnrealTargetAdapter, LiveUnrealTargetAdapter, select_validated_unreal_target(), semantic_target_adapter_fails_closed_for_every_window_module_and_pe_boundary(), UnrealTargetAdapter, Target

### Community 89 - "For each issue the user raises"
Cohesion: 0.18
Nodes (10): 1. Listen and lightly clarify, 2. Explore the codebase in the background, 3. Assess scope: single issue or breakdown?, 4. File the GitHub issue(s), 5. Continue the session, For a breakdown (multiple issues), For a single issue, For each issue the user raises (+2 more)

### Community 90 - "ADR 0017: Select runtime discovery targets before reattachment"
Cohesion: 0.08
Nodes (22): ADR 0017: Select runtime discovery targets before reattachment, Alias and recipe authority, Consequences, Context, Decision, Detached selection boundary, Goal-oriented targets, Per-target outcomes and publication (+14 more)

### Community 91 - "SDK runtime-layout architecture recommendation"
Cohesion: 0.18
Nodes (10): Current implementation gaps, Decisive findings, Field-by-field disposition, GObjects has three decoding boundaries, Implementation sequence for the later `$implement` pass, Recommended module boundary, Reflection roles were inverted or flattened, Review conclusion (+2 more)

### Community 92 - "TslGame Unreal Engine version evidence"
Cohesion: 0.18
Nodes (11): Archived v2607 target identity is not an engine version, Compiled version records, Conclusion, Consequences for Dumper, Direct engine-version evidence in the archived v2607 image, Embedded metadata strings, Historical TslDumper evidence, Limitations and next proof step (+3 more)

### Community 93 - "Ask Matt"
Cohesion: 0.20
Nodes (9): Ask Matt, Codebase health, Context hygiene, Crossing sessions, On-ramps, Precondition, Standalone, The main flow: idea → ship (+1 more)

### Community 94 - "Workflow"
Cohesion: 0.20
Nodes (9): 1. Gather Requirements, 2. Generate Designs (Parallel Sub-Agents), 3. Present Designs, 4. Compare Designs, 5. Synthesize, Anti-Patterns, Design an Interface, Evaluation Criteria (+1 more)

### Community 95 - "Migrate to Shoehorn"
Cohesion: 0.20
Nodes (9): `as Type` → `fromPartial()`, `as unknown as Type` → `fromAny()`, Install, Large objects with few needed properties, Migrate to Shoehorn, Migration patterns, When to use each, Why shoehorn? (+1 more)

### Community 96 - "Obsidian Vault"
Cohesion: 0.20
Nodes (9): Create a new note, Find index notes, Find related notes, Linking, Naming conventions, Obsidian Vault, Search for notes, Vault location (+1 more)

### Community 97 - "ProcessMemory"
Cohesion: 0.13
Nodes (44): component_transform_emits_two_typed_records_from_one_common_multi_object_layout(), component_transform_equal_semantic_regions_remain_ambiguous(), component_transform_follows_relocated_layout_without_oracle_input(), component_transform_follows_relocated_translation_member_grammar(), component_transform_omits_both_values_when_no_layout_agrees(), component_transform_reports_read_failed_without_selecting_partial_samples(), component_transform_requires_diverse_location_samples(), component_transform_requires_exact_owned_scene_component_samples() (+36 more)

### Community 98 - ".with_protocol"
Cohesion: 0.20
Nodes (9): DriverReadProtocol, CountingMemory, legacy_live_memory_batches_as_individual_direct_reads(), live_memory_uses_the_negotiated_legacy_direct_read_protocol(), LiveMemory, LiveMemory<'a>, AtomicUsize, Vec (+1 more)

### Community 99 - "GWorldSelectionFailure"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How can enum declarations be browsed from enum-typed SDK properties in the TUI?, Source Nodes

### Community 100 - "Steps"
Cohesion: 0.22
Nodes (8): 1. Ask scope, 2. Copy the hook script, 3. Add hook to settings, 4. Ask about customization, 5. Verify, Setup Git Guardrails, Steps, What Gets Blocked

### Community 101 - "Scaffold Exercises"
Cohesion: 0.22
Nodes (8): Directory naming, Example: stubbing from a plan, Exercise variants, Lint rules summary, Moving/renaming exercises, Required files, Scaffold Exercises, Workflow

### Community 102 - "to-spec/SKILL.md"
Cohesion: 0.22
Nodes (8): Further Notes, Implementation Decisions, Out of Scope, Problem Statement, Process, Solution, Testing Decisions, User Stories

### Community 103 - "graphify reference: extra exports and benchmark"
Cohesion: 0.22
Nodes (8): graphify reference: extra exports and benchmark, Step 6b - Wiki (only if --wiki flag), Step 7 - Neo4j export (only if --neo4j or --neo4j-push flag), Step 7a - FalkorDB export (only if --falkordb or --falkordb-push flag), Step 7b - SVG export (only if --svg flag), Step 7c - GraphML export (only if --graphml flag), Step 7d - MCP server (only if --mcp flag), Step 8 - Token reduction benchmark (only if total_words > 5000)

### Community 104 - "ADR 0014: Make exact-identity build-pinned SDK capture the default"
Cohesion: 0.22
Nodes (8): ADR 0014: Make exact-identity build-pinned SDK capture the default, Consequences, Context, Date, Decision, Rejected alternatives, Status, Supersedes

### Community 105 - "Dumper"
Cohesion: 0.22
Nodes (8): Dump only the PE image, Dump the build-pinned SDK, Dump the fixed Core Offset Catalog, Dump the SDK and selected offsets, Dumper, Generate selected offsets from an existing capture, Quick start, Troubleshooting

### Community 106 - "Option"
Cohesion: 0.29
Nodes (6): HANDLE, ProcessMemory, Drop, Send, Sync, ThreadPool

### Community 107 - "Vec"
Cohesion: 0.40
Nodes (5): Accepted consumer and AOB, Rejected locators and limitations, Semantic closure and rejected linker evidence, Target and build identity, TslGame FunctionFlags locator refresh — 2026-07-27

### Community 108 - "Process"
Cohesion: 0.25
Nodes (7): 1. Pin the fixed point, 2. Identify the spec source, 3. Identify the standards sources, 4. Spawn both sub-agents in parallel, 5. Aggregate, Process, Why two axes

### Community 109 - "request-refactor-plan/SKILL.md"
Cohesion: 0.25
Nodes (7): Commits, Decision Document, Further Notes (optional), Out of Scope, Problem Statement, Solution, Testing Decisions

### Community 110 - "<Questionnaire title>"
Cohesion: 0.25
Nodes (7): Anything else?, Context, Document structure, How to answer, <Questionnaire title>, <Theme heading>, What load is the system expected to handle at launch?

### Community 111 - "writing-shape/SKILL.md"
Cohesion: 0.25
Nodes (7): Conversational feel, Format arguments to actually have, Grounding, Out of scope, Pulling from the pile, The loop, Writing rhythm

### Community 112 - "Ubiquitous Language"
Cohesion: 0.29
Nodes (6): Example dialogue, Output Format, Process, Re-running, Rules, Ubiquitous Language

### Community 113 - "Process"
Cohesion: 0.29
Nodes (6): 1. Scope the procedure, 2. Map each stage's journey, 3. Author the wizard, 4. Verify and hand off, Process, Wizard

### Community 114 - "SDK model authority for reflected offsets"
Cohesion: 0.29
Nodes (6): Consequences, Considered Options, Context, Decision, SDK model authority for reflected offsets, Supersedes

### Community 115 - "ADR 0013: Emit the SDK before runtime reattachment"
Cohesion: 0.50
Nodes (3): Answer, Outcome, Q: How should live XeDecrypt catalog discovery avoid false RIP operands and cross-page routine reads?

### Community 116 - "Fingerprint stable code and bound runtime decrypt routines"
Cohesion: 0.29
Nodes (6): Consequences, Context, Decision, Fingerprint stable code and bound runtime decrypt routines, Rejected alternatives, Supersedes

### Community 117 - "Publish an authority-discriminated pinned SDK index"
Cohesion: 0.14
Nodes (11): Consequences, Context, Decision, Rejected alternatives, Require a canonical-name overlay companion SDK, Consequences, Context, Decision (+3 more)

### Community 118 - "Domain Docs"
Cohesion: 0.29
Nodes (6): ADRs, Before Exploring, Consumer Rules, Domain Docs, Layout, Normative Context and Glossary

### Community 119 - "TslGame build-pinned live acceptance — 2026-07-27"
Cohesion: 0.29
Nodes (6): Locator and runtime-decrypt evidence, Reflection safety evidence, Scope, Stable build identity, Successful elevated acceptance, TslGame build-pinned live acceptance — 2026-07-27

### Community 120 - "Bounded current-build discovery procedure"
Cohesion: 0.38
Nodes (11): acknowledged_pawn_spec(), acknowledged_pawn_uses_unique_encrypted_pawn_fingerprint_when_name_is_raw(), discover_selected_pointer_member(), duplicate_encrypted_pawn_fingerprints_remain_ambiguous(), selected_pointer_fixture(), selected_pointer_member_accepts_xe_and_rejects_null_only_state(), selected_pointer_member_follows_relocated_exact_declaration(), selected_pointer_member_keeps_duplicate_exact_declarations_ambiguous_and_serializable() (+3 more)

### Community 121 - "Agent skills"
Cohesion: 0.33
Nodes (5): Agent skills, Domain docs, graphify, Issue tracker, Triage labels

### Community 122 - "writing-beats/SKILL.md"
Cohesion: 0.33
Nodes (5): Ending the journey, Grounding, Pulling from the pile, What is a beat, Writing rhythm

### Community 123 - "graphify reference: query, path, explain"
Cohesion: 0.33
Nodes (5): For /graphify explain, For /graphify path, graphify reference: query, path, explain, Step 0 — Constrained query expansion (REQUIRED before traversal), Step 1 — Traversal

### Community 124 - "C++ SDK as the primary automatic output"
Cohesion: 0.33
Nodes (5): C++ SDK as the primary automatic output, Consequences, Context, Decision, Supersedes

### Community 125 - "ADR 0015: Publish typed traversal recipes in Rust and JSON"
Cohesion: 0.33
Nodes (6): ADR 0013: Emit the SDK before runtime reattachment, Consequences, Context, Decision, Status, Supersedes

### Community 126 - "ADR 0016: Layer core offsets and runtime enrichment"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why is the Offset Generator TUI slow on output-selected-process-20260727-225645-skip-data, and should a flag filter it to structs or enums?, Source Nodes

### Community 127 - "Keep runtime layout recipes typed and role-complete"
Cohesion: 0.33
Nodes (5): Consequences, Context, Decision, Keep runtime layout recipes typed and role-complete, Rejected alternatives

### Community 128 - "Require a canonical-name overlay companion SDK"
Cohesion: 0.19
Nodes (35): HexU64, RuntimePathRole, SdkSnapshot, accepted_member_offset(), accepted_runtime_record(), add_actor_list_aliases(), add_canonical_alias(), add_canonical_alias_from_property_alias() (+27 more)

### Community 129 - "batch_ranges"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: It seem based on the output-selected-process-20260727-225645-skip-data/offsets.rs we miss alot alike of XeDecrypt, GNames, Chunk_Size, UWorld. If Uworld is able to find on runtime as it is need to traverse all the array then we need to do it. But for the other else, we need to find from the SDK. Example would be Actors. The pipeline is already exist on "Full Offset Tree_[unknowncheats.me]_.html" and also ../external/src/game/mod.rs; I want it you to find through SDK., Source Nodes

### Community 130 - "loop-me/SKILL.md"
Cohesion: 0.40
Nodes (4): Definition of done, The loop lens, The workspace, Vocabulary

### Community 131 - "Pattern-assisted current-invocation bootstrap discovery"
Cohesion: 0.18
Nodes (17): actor_gc_list_is_a_distinct_target_with_actor_list_as_its_prerequisite(), closed_dependencies(), collect_dependencies(), compile_with_dependencies(), component_transform_is_dependency_closed_and_owns_two_runtime_discoveries(), request_compiler_rejects_dependency_cycles(), request_expands_dependencies_deterministically(), BTreeMap (+9 more)

### Community 132 - "Schema 5 requires pre-consumption bootstrap evidence"
Cohesion: 0.40
Nodes (4): Consequences, Context, Decision, Schema 5 requires pre-consumption bootstrap evidence

### Community 133 - "ADR 0012: Schema 6 persists complete UObject and reflection recipes"
Cohesion: 0.14
Nodes (14): Debug, LiveCapture, LiveCapture<'a, M>, LiveCaptureResult, LiveRuntimeCapture, Display, Error, Formatter (+6 more)

### Community 134 - "Issue Tracker"
Cohesion: 0.40
Nodes (4): Conventions, Frontmatter, Issue Tracker, Publishing and Fetching

### Community 135 - ".new"
Cohesion: 0.27
Nodes (16): Frame, Rect, centered_rect(), draw(), draw_alias_dialog(), draw_browser(), draw_details(), draw_group_picker() (+8 more)

### Community 136 - "First-milestone live acceptance procedure"
Cohesion: 0.25
Nodes (4): failed_cross_namespace_rename_preserves_the_manifest(), pinned_tui_uses_canonical_primary_labels_raw_searchable_identity_and_explicit_capabilities(), Result, state_supports_add_retarget_rename_remove_and_inline_breadcrumbs()

### Community 137 - "First-milestone reflection and runtime acceptance boundary"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What I am missing is where is the actor container after Engine.UWorld -> CurrentLevel, Source Nodes

### Community 138 - "Static implementation and consumer gaps"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Can you find where is the Ulevel -> NativeActorContainer? What I see on Engine_classes.h:5416 is a char pad_160[0x48]; // 0x0160(0x0048) That does not represent anything. I want it to be clear on the SDK., Source Nodes

### Community 139 - "TslGame FunctionFlags locator refresh — 2026-07-27"
Cohesion: 0.08
Nodes (26): Access invariants, Build-Agnostic TslGame Access, Traversal, and Enumeration, Capability dependencies and failure behavior, Capability pipeline, CI and architectural enforcement, Current baseline and residual hardcoding, Executive answer, External primary sources (+18 more)

### Community 140 - "Q: Fix all current git pre-commit errors"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Fix all current git pre-commit errors, Source Nodes

### Community 141 - "Q: What Unreal Engine version does the current Tsl/TslGame target use, and can UE 4.23 be confirmed?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What Unreal Engine version does the current Tsl/TslGame target use, and can UE 4.23 be confirmed?, Source Nodes

### Community 142 - "Q: Assess current Dumper against ADR 0007 and confirm the Unreal Engine version used by TslGame"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Assess current Dumper against ADR 0007 and confirm the Unreal Engine version used by TslGame, Source Nodes

### Community 143 - "Q: How should Dumper architecturally find GNames, GObjects, FNamePool-like layouts, and decryption while using TslDumper patterns without blind implementation?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should Dumper architecturally find GNames, GObjects, FNamePool-like layouts, and decryption while using TslDumper patterns without blind implementation?, Source Nodes

### Community 144 - "Q: Where should production AOB discovery meet Ghidra and Cheat Engine research while preserving exactly-once capture?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Where should production AOB discovery meet Ghidra and Cheat Engine research while preserving exactly-once capture?, Source Nodes

### Community 145 - "Q: Where should a runtime-loaded YAML PatternCatalog enter production capture?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Where should a runtime-loaded YAML PatternCatalog enter production capture?, Source Nodes

### Community 146 - "Q: Okay thats for GNames, what about UWorld?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay thats for GNames, what about UWorld?, Source Nodes

### Community 147 - "Q: Continue the Dumper handoff with research and architectural analysis before confirming the full pipeline."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Continue the Dumper handoff with research and architectural analysis before confirming the full pipeline., Source Nodes

### Community 148 - "Q: How do XeDecrypt Pattern Catalog candidates flow into patched-bytecode execution and LiveCapture acceptance?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How do XeDecrypt Pattern Catalog candidates flow into patched-bytecode execution and LiveCapture acceptance?, Source Nodes

### Community 149 - "Q: As based on the C:/Users/erdha/AppData/Local/Temp/dumper-handoff-dufWiD.md; we haven't test the pipeline from running the dumper. Lets run it and elevate it run as admin"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: As based on the C:/Users/erdha/AppData/Local/Temp/dumper-handoff-dufWiD.md; we haven't test the pipeline from running the dumper. Lets run it and elevate it run as admin, Source Nodes

### Community 150 - "Q: Based on the handoff, should GObjects ambiguity be solved by the offset-generator TUI with CRUD and alias naming?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Based on the handoff, should GObjects ambiguity be solved by the offset-generator TUI with CRUD and alias naming?, Source Nodes

### Community 151 - "Q: Trace the full Dumper pipeline from live discovery and GObjects/reflection walking through SDK and generated offsets, then run it elevated to locate the blocker."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Trace the full Dumper pipeline from live discovery and GObjects/reflection walking through SDK and generated offsets, then run it elevated to locate the blocker., Source Nodes

### Community 152 - "Q: Based on these evidence, why it is showing error? Why can't we have a simple implementation from ../reference/TslDumper; perhaps it does not need many offsets?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Based on these evidence, why it is showing error? Why can't we have a simple implementation from ../reference/TslDumper; perhaps it does not need many offsets?, Source Nodes

### Community 153 - "Q: What is the percentage of our progress to solve this? Also what are we are kinda fighting for?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is the percentage of our progress to solve this? Also what are we are kinda fighting for?, Source Nodes

### Community 154 - "Q: What is the simplest way to make default run use a build-pinned current-build SDK path while preserving the existing semantic-discovery pipeline behind an explicit flag, and where are the CLI, capture, and test seams?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is the simplest way to make default run use a build-pinned current-build SDK path while preserving the existing semantic-discovery pipeline behind an explicit flag, and where are the CLI, capture, and test seams?, Source Nodes

### Community 155 - "Q: Okay now the current state of our codebase is fully working and able to traverse and dump all the SDK we need. Now what I need is to not overcomplicate the current requirement. Currently I want it to have full pipeline to be generating an offset. So SDK is our reflection helper, but for XeDecrypt, UWorld, GameInstance, Actors, LocalPlayers, etc. It needed to attach the livegame then knowing which one is the correct and not null. After that mostly we able to traverse through SDK and publish an offset. Are there anything that I miss on this? Let me know. Lets do grill-with-docs"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay now the current state of our codebase is fully working and able to traverse and dump all the SDK we need. Now what I need is to not overcomplicate the current requirement. Currently I want it to have full pipeline to be generating an offset. So SDK is our reflection helper, but for XeDecrypt, UWorld, GameInstance, Actors, LocalPlayers, etc. It needed to attach the livegame then knowing which one is the correct and not null. After that mostly we able to traverse through SDK and publish an offset. Are there anything that I miss on this? Let me know. Lets do grill-with-docs, Source Nodes

### Community 156 - "Q: Yes I agree. Oh yea all the research is already on docs/research I hope you use it very carefully."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Yes I agree. Oh yea all the research is already on docs/research I hope you use it very carefully., Source Nodes

### Community 157 - "Q: Yes. All the pipeline exist on "Full Offset Tree_[unknowncheats.me]_.html""
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Yes. All the pipeline exist on "Full Offset Tree_[unknowncheats.me]_.html", Source Nodes

### Community 158 - "Q: On the stable branch we have correctly define that. Can you check it out?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: On the stable branch we have correctly define that. Can you check it out?, Source Nodes

### Community 159 - "Q: Okay lets try run again to elevate and debug it"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay lets try run again to elevate and debug it, Source Nodes

### Community 160 - "Q: How does reflection property offset validation distinguish ElementSize stride from alignment and StructProperty referenced alignment?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How does reflection property offset validation distinguish ElementSize stride from alignment and StructProperty referenced alignment?, Source Nodes

### Community 161 - "Q: Why does live reflection layout discovery report UEnum.Names/name-index ambiguity between offsets 0 and 4?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why does live reflection layout discovery report UEnum.Names/name-index ambiguity between offsets 0 and 4?, Source Nodes

### Community 162 - "Q: Why does live reflection layout discovery report UFunction.FunctionFlags ambiguity between 0xF0 and 0x124?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why does live reflection layout discovery report UFunction.FunctionFlags ambiguity between 0xF0 and 0x124?, Source Nodes

### Community 163 - "Q: Lets try to find these offsets. It able to find because of the UWorld is found. Remember that the pipeline is we attach it again based on the SDK and also TUI is for deciding where is the pipeline after attaching."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Lets try to find these offsets. It able to find because of the UWorld is found. Remember that the pipeline is we attach it again based on the SDK and also TUI is for deciding where is the pipeline after attaching., Source Nodes

### Community 164 - "Q: Do all the recommendation"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Do all the recommendation, Source Nodes

### Community 165 - "Q: What is the highest existing test seam for TUI-selected runtime discovery between SDK capture and same-PID reattachment, and which modules orchestrate it?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is the highest existing test seam for TUI-selected runtime discovery between SDK capture and same-PID reattachment, and which modules orchestrate it?, Source Nodes

### Community 166 - "Q: Okay now I want you to $diagnosing-bugs and also compare with our SDK dumper with community's from. The community's dumper result is on `E:\E-Xenon\PUBG\SDK 2607.1.1.91` and our dumper's result is on output-selected-runtime; The difference is a lot. Our dumper's has 145 files and the community's is 711 files. Please compare and which one is the difference and investigate it."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay now I want you to $diagnosing-bugs and also compare with our SDK dumper with community's from. The community's dumper result is on `E:\E-Xenon\PUBG\SDK 2607.1.1.91` and our dumper's result is on output-selected-runtime; The difference is a lot. Our dumper's has 145 files and the community's is 711 files. Please compare and which one is the difference and investigate it., Source Nodes

### Community 167 - "Q: Do all the recommendation regarding to solve the dumper hole."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Do all the recommendation regarding to solve the dumper hole., Source Nodes

### Community 168 - "Q: Okay what about the RUNTIME_ENRICHMENT how can I fill this?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay what about the RUNTIME_ENRICHMENT how can I fill this?, Source Nodes

### Community 169 - "Q: What about the command to run and show the TUI"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What about the command to run and show the TUI, Source Nodes

### Community 170 - "Q: What is the command when I ran the ./output-selected-runtime ? It seems i unable to ran it again."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is the command when I ran the ./output-selected-runtime ? It seems i unable to ran it again., Source Nodes

### Community 171 - "Q: The offset selections in output-selected-runtime are our reference and do not match the new one. How can I generate like those again?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: The offset selections in output-selected-runtime are our reference and do not match the new one. How can I generate like those again?, Source Nodes

### Community 172 - "Q: Document how to run Dumper from source and generate offsets from an existing dump."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Document how to run Dumper from source and generate offsets from an existing dump., Source Nodes

### Community 173 - "Q: Solve the UWorld->CurrentLevel pipeline into actors using the external executable in ../external as reference."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Solve the UWorld->CurrentLevel pipeline into actors using the external executable in ../external as reference., Source Nodes

### Community 174 - "Q: What bounded candidate ranges does the actor-container discovery use?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What bounded candidate ranges does the actor-container discovery use?, Source Nodes

### Community 175 - "Q: How should Dumper recover current actor and ownership paths without catalog constants selecting values?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should Dumper recover current actor and ownership paths without catalog constants selecting values?, Source Nodes

### Community 176 - "Q: How should offset-generator produce address.rs-like grouped sortable output and show each offset source in a scrollable TUI?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should offset-generator produce address.rs-like grouped sortable output and show each offset source in a scrollable TUI?, Source Nodes

### Community 177 - "Q: How should selected offsets be grouped, sourced, include FName decoders, and browsed in the TUI?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should selected offsets be grouped, sourced, include FName decoders, and browsed in the TUI?, Source Nodes

### Community 178 - "Q: Improve the TUI UX: make group changing smooth and complete, make the SDK declaration tree identify inheritance, polymorphism, and super relationships, and support manual sorting."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Improve the TUI UX: make group changing smooth and complete, make the SDK declaration tree identify inheritance, polymorphism, and super relationships, and support manual sorting., Source Nodes

### Community 179 - "Q: What is the highest existing behavioral seam to test the agreed TUI group picker, manual Selected Offset Layout ordering, and exact SDK Declaration Relationships?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is the highest existing behavioral seam to test the agreed TUI group picker, manual Selected Offset Layout ordering, and exact SDK Declaration Relationships?, Source Nodes

### Community 180 - "Q: Why did sdk_capture fail with UEnum.Names/name-index has no closing candidate?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why did sdk_capture fail with UEnum.Names/name-index has no closing candidate?, Source Nodes

### Community 181 - "Q: Okay what about the struct that is named alike of this `u_217821sj`? Is that our problem or the GObjects itself being named that?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay what about the struct that is named alike of this `u_217821sj`? Is that our problem or the GObjects itself being named that?, Source Nodes

### Community 182 - "Q: Okay then what about like these? E_009780ff04 _b01a55f6c8; // 0x0040(0x0001), UParticleModuleOrbit : U_70bcf80b27. Can we not able to fix those?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay then what about like these? E_009780ff04 _b01a55f6c8; // 0x0040(0x0001), UParticleModuleOrbit : U_70bcf80b27. Can we not able to fix those?, Source Nodes

### Community 183 - "Q: Okay yes please add it to the spec. So do the $to-spec"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay yes please add it to the spec. So do the $to-spec, Source Nodes

### Community 184 - "Q: What is --canonical-sdk?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is --canonical-sdk?, Source Nodes

### Community 185 - "Q: Make canonical SDK processing mandatory rather than optional."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Make canonical SDK processing mandatory rather than optional., Source Nodes

### Community 186 - "Q: Where is the highest existing test seam for ReflectionLayout FunctionFlags candidate provenance from Pattern Catalog through complete layout selection, and what tests cover competing role candidates?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Where is the highest existing test seam for ReflectionLayout FunctionFlags candidate provenance from Pattern Catalog through complete layout selection, and what tests cover competing role candidates?, Source Nodes

### Community 187 - "Q: How does the driver memory transport perform legacy/v2 reads and surface exact failures in live semantic capture?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How does the driver memory transport perform legacy/v2 reads and surface exact failures in live semantic capture?, Source Nodes

### Community 188 - "Q: Okay now continue to test the dumper via driver. As the TslGame is ready"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay now continue to test the dumper via driver. As the TslGame is ready, Source Nodes

### Community 189 - "Q: Okay now lets run the Dumper by using pwsh7 and use driver communication to start the pipeline from SDK dumping to TUI to offset generation."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay now lets run the Dumper by using pwsh7 and use driver communication to start the pipeline from SDK dumping to TUI to offset generation., Source Nodes

### Community 190 - "Q: Okay now lets run the Dumper by using pwsh7 and use driver communication to start the pipeline from SDK dumping to TUI to offset generation."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay now lets run the Dumper by using pwsh7 and use driver communication to start the pipeline from SDK dumping to TUI to offset generation., Source Nodes

### Community 191 - "Q: Why did live SDK capture fail with UEnum.Names/name-index after GNames and GObjects completed?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why did live SDK capture fail with UEnum.Names/name-index after GNames and GObjects completed?, Source Nodes

### Community 192 - "Q: Why did live SDK capture still report no UEnum.Names/name-index candidate after correcting entry +0 versus +4?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why did live SDK capture still report no UEnum.Names/name-index candidate after correcting entry +0 versus +4?, Source Nodes

### Community 193 - "Q: How can Process Memory Transport resolve the image base when Toolhelp module enumeration is access denied but ReadProcessMemory works?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How can Process Memory Transport resolve the image base when Toolhelp module enumeration is access denied but ReadProcessMemory works?, Source Nodes

### Community 194 - "Q: Why did UEnum Names +0x58 with entry word +0x4 falsely pass live reflection selection?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why did UEnum Names +0x58 with entry word +0x4 falsely pass live reflection selection?, Source Nodes

### Community 195 - "Q: Why did current exact_path selections using _hash property names fail even though the generated C++ SDK showed those fields?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why did current exact_path selections using _hash property names fail even though the generated C++ SDK showed those fields?, Source Nodes

### Community 196 - "Q: Why did GWorld runtime discovery fail when --skip-data-sections was enabled even though the catalog decoded 16 direct-store targets?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why did GWorld runtime discovery fail when --skip-data-sections was enabled even though the catalog decoded 16 direct-store targets?, Source Nodes

### Community 197 - "Q: How should LocalPawn runtime discovery select AcknowledgedPawn when schema-13 exposes only an obfuscated raw property name?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should LocalPawn runtime discovery select AcknowledgedPawn when schema-13 exposes only an obfuscated raw property name?, Source Nodes

### Community 199 - "hitl-loop.template.sh"
Cohesion: 0.83
Nodes (3): capture(), hitl-loop.template.sh script, step()

### Community 200 - "GLOSSARY.md Format"
Cohesion: 0.50
Nodes (3): GLOSSARY.md Format, Rules, Structure

### Community 201 - "writing-fragments/SKILL.md"
Cohesion: 0.50
Nodes (3): File format, What is a fragment, Writing rhythm

### Community 202 - "graphify reference: add a URL and watch a folder"
Cohesion: 0.50
Nodes (3): For /graphify add, For --watch, graphify reference: add a URL and watch a folder

### Community 203 - "graphify reference: commit hook and native CLAUDE.md integration"
Cohesion: 0.50
Nodes (3): For git commit hook, For native CLAUDE.md integration, graphify reference: commit hook and native CLAUDE.md integration

### Community 204 - "graphify reference: incremental update and cluster-only"
Cohesion: 0.50
Nodes (3): For --cluster-only, For --update (incremental re-extraction), graphify reference: incremental update and cluster-only

### Community 205 - "Interactive offset onboarding via `sig-review`"
Cohesion: 0.50
Nodes (3): Consequences, Considered Options, Interactive offset onboarding via `sig-review`

### Community 206 - "SDK dump via `sdk-dump` subcommand ported from TslDumper"
Cohesion: 0.50
Nodes (3): Consequences, Considered Options, SDK dump via `sdk-dump` subcommand ported from TslDumper

### Community 207 - "Persist the Selected Offset Layout separately from provenance"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why is ULevel NativeActorContainer not reflected, can it be mitigated, and how does ActorsForGC at 0x358 affect the actor-array path?, Source Nodes

### Community 208 - "Q: Where should production AOB discovery meet live Ghidra and Cheat Engine evidence for current XeDecrypt and GNames?"
Cohesion: 0.50
Nodes (3): Answer, Outcome, Q: Where should production AOB discovery meet live Ghidra and Cheat Engine evidence for current XeDecrypt and GNames?

### Community 210 - ".validate"
Cohesion: 0.17
Nodes (25): capture_executable_sections(), capture_executable_sections_with_policy(), captured_module_from_image(), data_section_test_image(), data_skip_policy_omits_named_and_unnamed_data_without_relaxing_default_capture(), decode_pattern_candidates(), decode_rip_relative_target(), decoded_catalog_deduplicates_sites_by_complete_candidate() (+17 more)

### Community 213 - "PlainGNamesHeapDecrypt"
Cohesion: 0.07
Nodes (67): Ordering, AggregateLocation, broad_function_search_is_exact_cardinality_and_viewport_bounded(), browser_sort_reorders_only_declaration_siblings_and_preserves_selection(), BrowserActivation, BrowserIdentity, BrowserRow, BrowserRowKind (+59 more)

### Community 230 - "Result"
Cohesion: 0.35
Nodes (10): recipe_name(), render_rust(), require_recipe(), SelectedArtifactKind, SelectedOffsetCatalog, validate_catalog(), validate_combined_core(), validate_external_canonical_authority() (+2 more)

### Community 231 - "Vec"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How does the responsive SDK declaration browser connect CLI kind scope, one-pass SDK loading, viewport projection, enum navigation, and tests?, Source Nodes

### Community 232 - "Five different decoding roles"
Cohesion: 0.05
Nodes (41): 10. Implication for a future TslGame version-refresh skill, 1. Current CLI authority routing, 2.1 Pinned definition and identity, 2.2 Fixed extraction and layout program, 2.3 Classification, 2. Default Build-Pinned SDK Capture: mixed constants and AOB locators, 3.1 Current catalog inventory, 3.2 Selection semantics (+33 more)

### Community 233 - "ReviewedBuildPinnedAuthority"
Cohesion: 0.13
Nodes (15): dependency(), BuildIdentity, CaptureId, DiscoveryDependency, require_bootstrap_shape(), Default, Formatter, Result (+7 more)

### Community 234 - "Required tests"
Cohesion: 0.40
Nodes (5): Candidate accounting and ambiguity, Capability and encrypted-code independence, Relocation, Required tests, Single-attachment eager capture and detached publication

### Community 235 - "Pipeline architecture and readiness"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why could alias rename not be accepted interactively in the TUI?, Source Nodes

### Community 236 - "First-milestone reflection and runtime acceptance boundary"
Cohesion: 0.20
Nodes (16): ExecutableSection, ResolvedLocator, current_build_semantic_replay_rejects_the_diagnosed_scalar_and_accepts_the_root(), current_locator_sections(), frozen_fixture(), frozen_xe_shellcode(), GNamesReplayReport, intentionally_wrong_chunk_size_is_rejected_by_the_same_replay() (+8 more)

### Community 237 - "Q: How should ULevel ActorsForGC be discovered and published without misrepresenting reflected Engine_classes.h?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should ULevel ActorsForGC be discovered and published without misrepresenting reflected Engine_classes.h?, Source Nodes

### Community 238 - "select_function_flags_with_native_evidence"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: It seems we are still unable to do scroll horizontal or vertial by using keyboard. I think we can use alike of vim motion. What do you think?, Source Nodes

### Community 239 - "discover_component_transform"
Cohesion: 0.05
Nodes (121): Deserialize, Ok, S, Serialize, ReflectionRoleFailure, Display, Error, Formatter (+113 more)

### Community 240 - "DriverReplayMemory"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What about changing the save-and-generate to use s lowercase for save then X uppercase for save-and-generate, Source Nodes

### Community 241 - "discover_selected_pointer_member"
Cohesion: 0.20
Nodes (10): Decisions to pressure-test before implementation, Detach versus retain, Executive answer, Publication recommendation, Recommended TUI and attachment state machine, Runtime attachment, World selection, and catalog publication, What the current output proves, What Windows requires (+2 more)

### Community 242 - "Semantic closure by family"
Cohesion: 0.13
Nodes (14): Captured-artifact outcome, Complete 206-entry matrix, Implementation follow-up, Important semantic refinements, Intentionally excluded (1), Limitations, Method, Missing from both: 86 proved absences (+6 more)

### Community 243 - "Vec"
Cohesion: 0.26
Nodes (9): accepts_single_and_double_question_mark_wildcards_identically(), AobPattern, current_build_fixture_resolves_all_three_embedded_locators(), materialize(), pattern_match_rvas(), PatternByte, Self, Vec (+1 more)

### Community 244 - "Pattern Catalog family checklist"
Cohesion: 0.23
Nodes (17): actor_container_path_discovers_a_relocated_unreferenced_field_inside_an_sdk_gap(), actor_container_path_uses_reflection_and_returns_the_selected_actor_cohort(), actor_gc_array_discovers_a_relocated_inline_native_tail_after_properties_size(), aggregate(), captured_class_addresses(), captured_class_addresses_include_exact_subclasses_and_exclude_unrelated_classes(), captured_class_addresses_include_generated_asset_package_subclasses(), captured_class_full_name() (+9 more)

### Community 245 - "6. Hardcoded discovery envelopes and ABI assumptions"
Cohesion: 0.19
Nodes (15): GWorldDiscovery, actor_cohort_relation(), ActorArrayCandidate, ActorArrayDiscovery, discover_actor_gc_array_from_world(), OwnershipChainCandidate, prepend_actor_path_debug_steps(), reconcile_actor_gc_epochs() (+7 more)

### Community 246 - "Q: How should SDK declaration search avoid rebuilding the TUI tree for every keystroke?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should SDK declaration search avoid rebuilding the TUI tree for every keystroke?, Source Nodes

### Community 247 - "Q: Should the declaration kind filter support multiple kinds simultaneously or exactly one kind?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Should the declaration kind filter support multiple kinds simultaneously or exactly one kind?, Source Nodes

### Community 248 - "Q: Summarize every accepted TUI performance and navigation recommendation before implementation, with examples."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Summarize every accepted TUI performance and navigation recommendation before implementation, with examples., Source Nodes

### Community 249 - "Q: How should SDK package names such as /Game/Engine/** be parsed into a hierarchical TUI tree without corrupting identity?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should SDK package names such as /Game/Engine/** be parsed into a hierarchical TUI tree without corrupting identity?, Source Nodes

### Community 250 - "2. Default Build-Pinned SDK Capture: mixed constants and AOB locators"
Cohesion: 0.22
Nodes (5): GWorldSelectionFailure, Display, Error, Formatter, String

### Community 251 - "3. Production semantic route: Pattern Catalog AOBs"
Cohesion: 0.29
Nodes (6): Consequences, Context, Decision, Publish Component Transform and a live-runtime capture catalog, Rejected alternatives, Verification

### Community 252 - "4. Runtime and non-AOB semantic discovery"
Cohesion: 0.18
Nodes (13): FieldTraversalEvidence, function_flags_site_module(), native_dispatch_register_clobbers_do_not_nominate_a_role(), native_dispatch_site(), NextCandidateEvidence, parse_hex(), PropertyBaseReplay, PropertyBaseReplayObject (+5 more)

### Community 253 - "7. Legacy, test, fixture, and research-only values"
Cohesion: 0.40
Nodes (5): First-milestone reflection and runtime acceptance boundary, Purpose, Reflection ABI acceptance, Remaining live acceptance work, World and native actor-container acceptance

### Community 254 - "resolve_catalog"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Do verify with the cheat eengine mcp, Source Nodes

### Community 256 - "Q: Okay now I want to do $research especially regarding the SDK. We know some of them are like this (TslGame::*fdc37f7e0a::*c39f86b6f7) that alphanumerical struct is very essential or needed in our case of SDK Dumping. How can we ge tthose data with the real name of it, instead of the gibberish alphanumerical?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay now I want to do $research especially regarding the SDK. We know some of them are like this (TslGame::*fdc37f7e0a::*c39f86b6f7) that alphanumerical struct is very essential or needed in our case of SDK Dumping. How can we ge tthose data with the real name of it, instead of the gibberish alphanumerical?, Source Nodes

### Community 257 - "ADR 0012: Schema 6 persists complete UObject and reflection recipes"
Cohesion: 0.33
Nodes (5): ADR 0012: Schema 6 persists complete UObject and reflection recipes, Consequences, Context, Decision, Status

### Community 258 - "coordinate_eager_runtime_and_detached_selection"
Cohesion: 0.29
Nodes (7): A, E, coordinate_eager_runtime_and_detached_selection(), eager_coordinator_fake_proves_single_attachment_counts_order_and_detached_selection(), D, FnOnce, M

### Community 259 - "CaptureId"
Cohesion: 0.33
Nodes (5): Consequences, Context, Decision, Index SDK declaration browsing and retain exact enum links, Rejected alternatives

### Community 260 - "Q: How should the Offset Generator TUI make the SDK Declaration Tree responsive while adding optional kind filters, package paths, bounded search, and exact enum reference navigation without changing SDK authority?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should the Offset Generator TUI make the SDK Declaration Tree responsive while adding optional kind filters, package paths, bounded search, and exact enum reference navigation without changing SDK authority?, Source Nodes

### Community 261 - "Q: Does the neo4j able to support a different domain or project?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Does the neo4j able to support a different domain or project?, Source Nodes

### Community 262 - "Q: How to do seaprate database or separate project on neo4j?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How to do seaprate database or separate project on neo4j?, Source Nodes

### Community 263 - "Q: Okay now how can we ensure that our dumper doesn't have anything to be hardcoded for access,traverse,and enumerate TslGame when it is updating the game?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay now how can we ensure that our dumper doesn't have anything to be hardcoded for access,traverse,and enumerate TslGame when it is updating the game?, Source Nodes

### Community 264 - "select_function_flags_with_native_evidence"
Cohesion: 0.47
Nodes (4): DecodedCandidateCatalog, DecodedCandidateStatus, DecodedPatternCandidate, String

### Community 265 - ".handle_key_at"
Cohesion: 0.29
Nodes (3): KeyCode, Instant, search_dialog_applies_after_debounce_and_discards_only_pending_edits_on_escape()

### Community 266 - "Q: Create a devcontainer directory that consists of docker-compose.yaml with Neo4j."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Create a devcontainer directory that consists of docker-compose.yaml with Neo4j., Source Nodes

### Community 268 - "Option"
Cohesion: 0.33
Nodes (7): FakeWindowLookup, Option, SystemUnrealWindowLookup, unreal_window_pid(), unreal_window_pid_with(), unreal_window_selection_fails_closed_and_returns_only_a_nonzero_pid(), UnrealWindowLookup

### Community 269 - "Q: Also the when doing save and also generate please make it popup for the progress bar and also it is very hard to quit when opening TUI."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Also the when doing save and also generate please make it popup for the progress bar and also it is very hard to quit when opening TUI., Source Nodes

### Community 270 - "Q: What is the highest test seam for eager one-attachment runtime capture, detached TUI selection, and combined selected publication?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is the highest test seam for eager one-attachment runtime capture, detached TUI selection, and combined selected publication?, Source Nodes

### Community 271 - "Pattern-assisted current-invocation bootstrap discovery"
Cohesion: 0.40
Nodes (5): Consequences, Context, Decision, Pattern-assisted current-invocation bootstrap discovery, Supersession

### Community 272 - "normalized_args"
Cohesion: 0.50
Nodes (4): OsString, implicit_and_explicit_run_select_the_pinned_mode_without_a_catalog(), normalized_args(), I

### Community 273 - "TemporalReplayMemory"
Cohesion: 0.15
Nodes (11): NoReadMemory, read_vec3(), ReplayObject, AtomicUsize, BTreeMap, BTreeSet, Instant, Mutex (+3 more)

### Community 274 - "ADR 0015: Publish typed traversal recipes in Rust and JSON"
Cohesion: 0.40
Nodes (5): ADR 0015: Publish typed traversal recipes in Rust and JSON, Consequences, Context, Decision, Status

### Community 275 - ".new"
Cohesion: 0.21
Nodes (14): append_gnames_keyed_call(), bind_runtime_dependencies(), blocked_target_outcomes(), build_target_outcome(), build_target_outcomes(), gnames_accessor(), gnames_consumer(), gworld_failure_record() (+6 more)

### Community 276 - "ADR 0016: Layer core offsets and runtime enrichment"
Cohesion: 0.40
Nodes (5): ADR 0016: Layer core offsets and runtime enrichment, Consequences, Context, Decision, Status

### Community 277 - "First-milestone live acceptance procedure"
Cohesion: 0.40
Nodes (4): Failure handling, First-milestone live acceptance procedure, Preconditions, Procedure

### Community 282 - "Publish external-consumer coverage and the primary Actor List native layout"
Cohesion: 0.29
Nodes (6): Consequences, Context, Decision, Publish external-consumer coverage and the primary Actor List native layout, Rejected alternatives, Verification

### Community 284 - "Q: Okay now I want to do $research again, if the UWorld based on our research is alike of an array that sometime is null and live. Then how we can get the UWorld value? Then as well I want you to find all the offsets from ../external/src/game/address.rs to the $research as well. Find it from SDK."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay now I want to do $research again, if the UWorld based on our research is alike of an array that sometime is null and live. Then how we can get the UWorld value? Then as well I want you to find all the offsets from ../external/src/game/address.rs to the $research as well. Find it from SDK., Source Nodes

### Community 285 - "Q: I need to know where does the SDK come from and also where the offset come from"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: I need to know where does the SDK come from and also where the offset come from, Source Nodes

### Community 286 - "Q: After finding UWorld from an AOB and verifying it as Engine.World, how do we get the Actors array when it is absent from the SDK?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: After finding UWorld from an AOB and verifying it as Engine.World, how do we get the Actors array when it is absent from the SDK?, Source Nodes

### Community 287 - "Q: As you say that the Actors unable to show as <Actor> instead of padding, because no FProperty describes it. How can we mitigate this?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: As you say that the Actors unable to show as <Actor> instead of padding, because no FProperty describes it. How can we mitigate this?, Source Nodes

### Community 288 - "Q: What if the Actor address change? This Dumper function is to find all the offset as the executable changes, module base, etc."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What if the Actor address change? This Dumper function is to find all the offset as the executable changes, module base, etc., Source Nodes

## Knowledge Gaps
- **1205 isolated node(s):** `block-dangerous-git.sh script`, `CapturePublication<'a>`, `LiveMemory<'a>`, `CapturedModuleDescription<'a>`, `Context hygiene` (+1200 more)
  These have ≤1 connection - possible missing edges or undocumented components.
- **13 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Work-memory lessons

**Preferred sources** — corroborated by past sessions; start here.
- `TuiState` (24× useful, score=23.287968161) _(code changed — re-verify)_
- `SdkSnapshot` (21× useful, score=20.2439397) _(code changed — re-verify)_
- `runtime_offsets.rs` (9× useful, score=8.530633193)
- `reflection_layout.rs` (8× useful, score=7.480195178)
- `SelectionManifest` (7× useful, score=6.683406399) _(code changed — re-verify)_
- `ObjectSnapshot` (7× useful, score=6.609236534)
- `offset_generator.rs` (6× useful, score=5.609002565) _(code changed — re-verify)_
- `capture_single_pass()` (6× useful, score=5.47463634)
- `Runtime semantic authority for bootstrap and generated offsets` (6× useful, score=5.380712168)
- `BrowserNode` (5× useful, score=4.902633874) _(code changed — re-verify)_

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SdkSnapshot` connect `Require a canonical-name overlay companion SDK` to `selected_publication.rs`, `Pattern-assisted current-invocation bootstrap discovery`, `main.rs`, `ADR 0012: Schema 6 persists complete UObject and reflection recipes`, `pinned_sdk.rs`, `offset_generator.rs`, `canonical_names.rs`, `live_capture.rs`, `sdk_dump.rs`, `.new`, `ObjectSnapshot`, `bootstrap.rs`, `.new`, `CaptureRequest`, `current_build_module`, `sdk_runtime.rs`, `AggregateIdentity`, `sdk_snapshot.rs`, `DecodedPropertyOffsetProgram`, `Option`, `provenance`, `WordDecoder32`, `Self`, `BootstrapDiscoveryRecord`, `RuntimeDiscoveryRecord`, `RuntimeOffsetId`, `PlainGNamesHeapDecrypt`, `ProcessMemory`, `ReviewedBuildPinnedAuthority`, `discover_component_transform`, `Pattern Catalog family checklist`, `6. Hardcoded discovery envelopes and ABI assumptions`, `Bounded current-build discovery procedure`?**
  _High betweenness centrality (0.073) - this node is a cross-community bridge._
- **Why does `MemoryReader` connect `MemoryReader` to `TuiState`, `pinned_sdk.rs`, `live_capture.rs`, `sdk_dump_replay.rs`, `GNames`, `ObjectSnapshot`, `TemporalReplayMemory`, `SdkProvenance`, `decrypt.rs`, `reflection_layout.rs`, `DiscoveryDebugCandidate`, `gworld.rs`, `runtime_offsets.rs`, `provenance`, `memory.rs`, `SdkSnapshot`, `RuntimeDiscoveryRecord`, `game_version.rs`, `MemoryReadResult`, `Result`, `.validate`, `ProcessMemory`, `.with_protocol`, `Option`, `Pattern Catalog family checklist`, `6. Hardcoded discovery envelopes and ABI assumptions`, `Bounded current-build discovery procedure`?**
  _High betweenness centrality (0.035) - this node is a cross-community bridge._
- **Why does `Dumper domain context and offset-authority policy` connect `Dumper domain context and offset-authority policy` to `Required tests`, `CONTEXT.md`, `Canonical terms`?**
  _High betweenness centrality (0.025) - this node is a cross-community bridge._
- **What connects `block-dangerous-git.sh script`, `CapturePublication<'a>`, `LiveMemory<'a>` to the rest of the system?**
  _1205 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `TuiState` be split into smaller, more focused modules?**
  _Cohesion score 0.0703306939916162 - nodes in this community are weakly interconnected._
- **Should `pattern_catalog.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06606353881758889 - nodes in this community are weakly interconnected._
- **Should `main.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.08547008547008547 - nodes in this community are weakly interconnected._