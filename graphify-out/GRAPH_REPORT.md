# Graph Report - Dumper  (2026-07-30)

## Corpus Check
- 318 files · ~436,360 words
- Verdict: corpus is large enough that graph structure adds value.

## Summary
- 5266 nodes · 13921 edges · 349 communities (337 shown, 12 thin omitted)
- Extraction: 100% EXTRACTED · 0% INFERRED · 0% AMBIGUOUS · INFERRED: 34 edges (avg confidence: 0.8)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `beda5155`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- SdkDeclarationBrowser
- bootstrap_discovery.rs
- pattern_catalog.rs
- offset_generator.rs
- sdk_dump.rs
- pinned_sdk.rs
- canonical_names.rs
- MemoryReader
- driver.rs
- SelectedOffsetLayout
- TuiState
- GNames
- sdk_dump_replay.rs
- selected_publication.rs
- tui.rs
- RuntimeOffsetId
- String
- Invocation
- sdk_runtime.rs
- ObjectSnapshot
- RuntimeDiscoveryTargetId
- sdk_snapshot.rs
- CaptureRequest
- XeDecrypt
- reflection_layout.rs
- Result
- current_build_module
- .into_records
- Issue tracker: GitHub
- Result
- String
- String
- bootstrap.rs
- runtime_offsets.rs
- SdkSnapshot
- Triage
- SemanticAnchor
- discover_actor_array_from_world
- engine.rs
- Process
- Capture runtime eagerly before detached selection and publish one combined selected catalog
- TslGame current-build index decoder and World-path research
- teach/SKILL.md
- TslGame UObject, FName, and reflection-name decoder research
- gworld.rs
- Result
- live_capture.rs
- provenance
- Build-Agnostic TslGame Access, Traversal, and Enumeration
- Option
- main.rs
- What You Must Do When Invoked
- HexU32
- Primary Actor Array runtime path and `ActorsForGC`
- Codebase Design
- Runtime Publication Selection
- Result
- runtime_publication.rs
- .new
- PipelineStage
- During the session
- .new
- WordDecoder32
- tslgame-build-agnostic-access-traversal-enumeration-20260728.md
- HTML Report Format
- RuntimeHandoff
- Decision
- Dumper offset-catalog integration evidence
- Result
- managed_publication.rs
- Vec
- template.sh
- Decision
- Production bootstrap AOB research: `XeDecrypt` and `GNames`
- game_version.rs
- BTreeSet
- SdkDeclarationIdentity
- Decision
- TslGame opaque SDK-name recovery
- SDK Declaration Tree TUI performance research
- Unreal Engine startup versus SDK bootstrap roots
- memory.rs
- MemoryReadResult
- pe_dumper.rs
- Single-pass, profile-driven SDK dump
- Decision
- Production bootstrap AOB research: `GWorld` / live `UWorld`
- Vec
- MemoryTuning
- Version refresh evidence report
- snapshot_version_surfaces.py
- Answers
- target_offset.txt coverage against the SDK and selected offsets
- gnames_replay.rs
- DecodedPropertyOffsetProgram
- select_validated_unreal_target
- Diagnosing Bugs
- Publish an authority-discriminated pinned SDK index
- Vec
- AggregateIdentity
- Refresh TslGame Version
- Steps
- Test-Driven Development
- Process
- .with_protocol
- Steps
- wayfinder/SKILL.md
- TslGame current-build name-index generator evidence
- EngineDefinition
- For each issue the user raises
- TslGame Unreal Engine version evidence
- MemoryReadResult
- Ask Matt
- Workflow
- Migrate to Shoehorn
- Obsidian Vault
- TslGame version-sensitive surfaces
- Runtime attachment, World selection, and catalog publication
- SDK runtime-layout architecture recommendation
- TslGame hardcoded data and pattern-searching audit
- Staged checklist
- select_function_flags_with_native_evidence
- Result
- RuntimeDiscoveryRecord
- ADR 0015: Publish typed traversal recipes in Rust and JSON
- Steps
- Ghidra MCP and Cheat Engine MCP build-refresh walkthrough
- Scaffold Exercises
- to-spec/SKILL.md
- graphify reference: extra exports and benchmark
- ADR 0014: Make exact-identity build-pinned SDK capture the default
- ADR 0017: Select runtime discovery targets before reattachment
- CaptureAndEmitResult
- Dumper
- BuildIdentity
- Result
- Result
- provenance
- Bounded current-build discovery procedure
- Process
- Runtime Catalog Refresh ownership and `ActorsForGC` diagnosis
- request-refactor-plan/SKILL.md
- <Questionnaire title>
- writing-shape/SKILL.md
- resolve_locator
- .rebuild_browser
- Semantic closure by family
- 8. Family walkthroughs
- Ubiquitous Language
- Process
- SDK model authority for reflected offsets
- Publish external-consumer coverage and the primary Actor List native layout
- Publish Component Transform and a live-runtime capture catalog
- Domain Docs
- TslGame build-pinned live acceptance — 2026-07-27
- write_capture_failure
- ReflectionRoleFailure
- First-milestone live acceptance procedure
- Agent skills
- writing-beats/SKILL.md
- graphify reference: query, path, explain
- C++ SDK as the primary automatic output
- Q: Create the script on the root working directory. so I can execute by doing `sudo --inline ./script.ps1` something like that.
- Q: Okay lets fix those
- Keep runtime layout recipes typed and role-complete
- Q: Why can PlayerCameraManager FOV be found from the SDK Dump but not manually through the TUI, and how should a CLI lookup adapter provide the same output?
- Index SDK declaration browsing and retain exact enum links
- ValidatedPatternCatalog
- loop-me/SKILL.md
- Pattern Catalog family checklist
- Schema 5 requires pre-consumption bootstrap evidence
- Pattern-assisted current-invocation bootstrap discovery
- Pattern-assisted current-invocation bootstrap discovery
- Issue Tracker
- SDK dump versus pasted and selected offsets for 2607.1.2.3
- CoordinateKind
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
- Q: Why is the Offset Generator TUI slow on output-selected-process-20260727-225645-skip-data, and should a flag filter it to structs or enums?
- Q: It seem based on the output-selected-process-20260727-225645-skip-data/offsets.rs we miss alot alike of XeDecrypt, GNames, Chunk_Size, UWorld. If Uworld is able to find on runtime as it is need to traverse all the array then we need to do it. But for the other else, we need to find from the SDK. Example would be Actors. The pipeline is already exist on "Full Offset Tree_[unknowncheats.me]_.html" and also ../external/src/game/mod.rs; I want it you to find through SDK.
- Q: What I am missing is where is the actor container after Engine.UWorld -> CurrentLevel
- Q: Can you find where is the Ulevel -> NativeActorContainer? What I see on Engine_classes.h:5416 is a char pad_160[0x48]; // 0x0160(0x0048) That does not represent anything. I want it to be clear on the SDK.
- Q: Why is ULevel NativeActorContainer not reflected, can it be mitigated, and how does ActorsForGC at 0x358 affect the actor-array path?
- Q: How should ULevel ActorsForGC be discovered and published without misrepresenting reflected Engine_classes.h?
- Q: How can enum declarations be browsed from enum-typed SDK properties in the TUI?
- Q: Why could alias rename not be accepted interactively in the TUI?
- Q: How should SDK declaration search avoid rebuilding the TUI tree for every keystroke?
- Q: Should the declaration kind filter support multiple kinds simultaneously or exactly one kind?
- Q: Summarize every accepted TUI performance and navigation recommendation before implementation, with examples.
- Q: How should SDK package names such as /Game/Engine/** be parsed into a hierarchical TUI tree without corrupting identity?
- Q: How should the Offset Generator TUI make the SDK Declaration Tree responsive while adding optional kind filters, package paths, bounded search, and exact enum reference navigation without changing SDK authority?
- Q: Does the neo4j able to support a different domain or project?
- Q: How to do seaprate database or separate project on neo4j?
- Q: Create a devcontainer directory that consists of docker-compose.yaml with Neo4j.
- Q: How does the responsive SDK declaration browser connect CLI kind scope, one-pass SDK loading, viewport projection, enum navigation, and tests?
- Q: It seems we are still unable to do scroll horizontal or vertial by using keyboard. I think we can use alike of vim motion. What do you think?
- Q: What about changing the save-and-generate to use s lowercase for save then X uppercase for save-and-generate
- Q: Also the when doing save and also generate please make it popup for the progress bar and also it is very hard to quit when opening TUI.
- Q: What is the highest test seam for eager one-attachment runtime capture, detached TUI selection, and combined selected publication?
- Q: Okay now I want to do $research again, if the UWorld based on our research is alike of an array that sometime is null and live. Then how we can get the UWorld value? Then as well I want you to find all the offsets from ../external/src/game/address.rs to the $research as well. Find it from SDK.
- Q: I need to know where does the SDK come from and also where the offset come from
- Q: After finding UWorld from an AOB and verifying it as Engine.World, how do we get the Actors array when it is absent from the SDK?
- Q: As you say that the Actors unable to show as <Actor> instead of padding, because no FProperty describes it. How can we mitigate this?
- Q: What if the Actor address change? This Dumper function is to find all the offset as the executable changes, module base, etc.
- Q: Do verify with the cheat eengine mcp
- Q: Okay now I want to do $research especially regarding the SDK. We know some of them are like this (TslGame::*fdc37f7e0a::*c39f86b6f7) that alphanumerical struct is very essential or needed in our case of SDK Dumping. How can we ge tthose data with the real name of it, instead of the gibberish alphanumerical?
- Q: Okay now how can we ensure that our dumper doesn't have anything to be hardcoded for access,traverse,and enumerate TslGame when it is updating the game?
- Q: Why does the Runtime Publication Selection manifest reject component_transform in offset-selections.toml?
- Q: I think instead of that four changes, we need to know the walkthrough how we get that value by using ghidra mcp and cheat engine mcp. So when another build-version released, we still able to find it. So lets do $skill-creator
- Q: -me It seems I want to add some UI/UX on TUI when adding an item to the group or non group on popup when failed we have a message because of what.
- Q: $grill-me It seems I want to add some UI/UX on TUI when adding an item to the group or non group on popup when failed we have a message because of what.
- Q: I want to ask and do $research in terms of SDK and also UnrealEngine how does the Engine init at first? Is it from GName, or the init is on UWorld? As this is helping me to find the SDK offset that I need.
- Q: How should this project distinguish GNames, GObjects, GWorld, UWorld, reflected member offsets, native offsets, registry layouts, and runtime addresses?
- Q: Okay lets create the $to-spec
- Q: Implement the typed SDK discovery domain contract across capture, SDK index, Core publication, and selected publication.
- Q: It seems on the TUI, I unable to rename because of the type of the row is function/recipe. Oh yea please add a enable/disable on the row so when generating it can be neat. So I want you to $implement but give me an example first then stop.
- Q: TUI rows shown as function/recipe cannot be renamed; add row enable/disable and distinguish the two generated output types
- sha256.rs
- hitl-loop.template.sh
- coordinate_eager_runtime_and_detached_selection
- .validate
- GLOSSARY.md Format
- writing-fragments/SKILL.md
- graphify reference: add a URL and watch a folder
- graphify reference: commit hook and native CLAUDE.md integration
- graphify reference: incremental update and cluster-only
- Interactive offset onboarding via `sig-review`
- SDK dump via `sdk-dump` subcommand ported from TslDumper
- Q: Find how the external consumer derives LOCAL_PLAYER, ACTORS_ARRAY, PLAYER_CONTROLLER, TIME_SECONDS, TIME_TILL_EXPLOSION, EXPLODE_STATE, TRAINING_MAP_GRID, RECENTLY_RENDERED, MORTAR_ROTATION, and MORTAR_ENTITY using Ghidra, Cheat Engine, and SDK reflection, then update offset-selections.yaml safely.
- 3. Production semantic route: Pattern Catalog AOBs
- 4. Runtime and non-AOB semantic discovery
- 3. Production semantic route: Pattern Catalog AOBs
- Q: Where should production AOB discovery meet live Ghidra and Cheat Engine evidence for current XeDecrypt and GNames?
- Q: How should live XeDecrypt catalog discovery avoid false RIP operands and cross-page routine reads?
- .handle_key_at
- CaptureSafetyPolicy
- Expose SDK traversal through a stateless JSON-first CLI adapter
- Q: Design the corrected SDK-first TUI-triggered live Offset Catalog refresh flow
- graphify reference: GitHub clone and cross-repo merge
- graphify reference: transcribe video and audio
- Separate layout identity from generated output settings
- Q: Okay that is very nasty, Can you improve on this on the TUI? Oh yea the search navigation as well need an example to the searchbox as it is very important.
- block-dangerous-git.sh
- extraction-spec.md
- agents/triage-labels.md
- pre-commit
- .githooks/README.md
- Q: Create a CLI adapter that traverses the SDK dump like the TUI so humans and agents receive the same context and data.
- Q: Compare every pasted 2607.1.2.3 offset with selected-offsets.rs and find support in the local SDK dump only.
- .value
- 4. Runtime and non-AOB semantic discovery
- PlainGNamesHeapDecrypt
- XorKeyDecrypt
- IdentityDecrypt
- OffsetsProvenance
- runtime_publication.rs
- Q: How does to find the offset of Local_Players and Actors, also UWorld, and summarize it?
- Q: But the current_level of 0x7D8 is working. Do you want to test it as well on the ../external?
- Q: So basically we have a two fallback for the Current_level as it pinpoint to the same as well. How does everyone knowing from the unreflected padding region and currently mirrors the same encrypted payload? By knowing this we can also know how the Actor Container and Actor data comes from as well.
- Q: Okay then if we basically don't know that the unreflected region is exist and provide anything useful, then how can basically reverse and find of the usage that we want?
- Q: I see. Thats worth to remember. So on current session I want you to remember and record it on the docs/research by invoking $research
- Q: Do we need anything to update on existing skills on .agent/skills ?
- CaptureArgs
- generate_artifacts_with_candidates
- MemoryTuning
- velocity_fixture
- RuntimeTargetOutcomeRecord
- capture_and_emit_with_decision
- ADR 0017: Select runtime discovery targets before reattachment
- Staged checklist
- coordinate_eager_runtime_and_detached_selection
- ADR 0013: Emit the SDK before runtime reattachment
- Phased implementation plan
- Bounded current-build discovery procedure
- Fingerprint stable code and bound runtime decrypt routines
- First-milestone live acceptance procedure
- First-milestone reflection and runtime acceptance boundary
- RuntimeRefreshId
- 7. Legacy, test, fixture, and research-only values

## God Nodes (most connected - your core abstractions)
1. `SdkSnapshot` - 218 edges
2. `TuiState` - 167 edges
3. `MemoryReader` - 125 edges
4. `PointerDecrypt` - 108 edges
5. `CapturedModule` - 98 edges
6. `ObjectSnapshot` - 86 edges
7. `SdkDeclarationBrowser` - 74 edges
8. `AggregateIdentity` - 62 edges
9. `RuntimeDiscoveryRecord` - 54 edges
10. `FakeMemory` - 52 edges

## Surprising Connections (you probably didn't know these)
- `xe_step()` --references--> `GNamesXeStep`  [EXTRACTED]
  src/pinned_sdk.rs → src/engine.rs
- `runtime_discovery_label()` --references--> `RuntimeOffsetId`  [EXTRACTED]
  src/live_capture.rs → src/sdk_snapshot.rs
- `exact_identity_mismatch_performs_no_pinned_memory_reads()` --calls--> `NoReadMemory`  [INFERRED]
  src/pinned_sdk.rs → src/live_capture.rs
- `DetachedRuntimeDecision` --references--> `RuntimeDiscoveryRequest`  [EXTRACTED]
  src/main.rs → src/runtime_selection.rs
- `resolve_catalog()` --calls--> `resolve_fname_decoders()`  [INFERRED]
  src/selected_publication.rs → src/offset_generator.rs

## Import Cycles
- None detected.

## Hyperedges (group relationships)
- **Detached TUI Action Model** — docs_adr_0025_vim_navigation_and_progress_tracked_tui_actions_save_only_action, docs_adr_0025_vim_navigation_and_progress_tracked_tui_actions_execute_action, docs_adr_0025_vim_navigation_and_progress_tracked_tui_actions_fresh_capture_action, docs_adr_0025_vim_navigation_and_progress_tracked_tui_actions_detached_tslgame_state [EXTRACTED 1.00]
- **Visible TUI Feedback Model** — docs_adr_0025_vim_navigation_and_progress_tracked_tui_actions_modal_progress_state, docs_adr_0025_vim_navigation_and_progress_tracked_tui_actions_discard_confirmation_modal, docs_adr_0025_vim_navigation_and_progress_tracked_tui_actions_actions_panel, docs_adr_0025_vim_navigation_and_progress_tracked_tui_actions_standalone_recapture_notice [INFERRED 0.85]

## Communities (349 total, 12 thin omitted)

### Community 0 - "SdkDeclarationBrowser"
Cohesion: 0.15
Nodes (25): direct_read_chunk_size(), direct_read_layout(), DriverClient, DriverError, DriverReadOutcome, DriverReadResult, legacy_read_chunk_size(), legacy_read_memory_preserves_an_explicit_driver_read_failure() (+17 more)

### Community 1 - "bootstrap_discovery.rs"
Cohesion: 0.07
Nodes (96): canonical_gnames_count_transforms(), canonical_gnames_pointer_keys(), canonical_gnames_xe_keys(), canonical_user_address(), catalog_family_evidence(), catalog_gnames_root_recipe_executes_ordered_keyed_dereferences(), catalog_instruction_windows(), catalog_rip_targets() (+88 more)

### Community 2 - "pattern_catalog.rs"
Cohesion: 0.06
Nodes (81): DecodedCandidateCatalog, catalog_entry(), append_keyed_call(), catalog_rejects_duplicate_ids_unknown_kinds_and_decoder_mismatches(), catalog_rejects_static_or_executable_shapes_before_any_capture(), complete_catalog(), current_gnames_consumers_close_the_reviewed_accessor_root_recipe(), current_gnames_helper_closes_one_three_step_root_recipe() (+73 more)

### Community 3 - "offset_generator.rs"
Cohesion: 0.06
Nodes (105): actor_array_path_generates_separate_pointer_and_array_components(), add_bootstrap_outputs(), add_decoder_function(), add_runtime_constant(), aggregate(), catalog_and_rust_have_exact_name_value_bijection_and_fixed_labels(), checked_in_manifest_is_canonical_yaml(), classify_manifest() (+97 more)

### Community 4 - "sdk_dump.rs"
Cohesion: 0.07
Nodes (67): OnceLock, SdkModel, Sized, aggregate_order_places_local_dependencies_before_consumers(), capture_includes_generated_types_and_derives_class_prefixes_from_inheritance(), cpp_enum_name(), cpp_identifiers(), decode_address_selected_property_offset() (+59 more)

### Community 5 - "pinned_sdk.rs"
Cohesion: 0.06
Nodes (75): ReviewedCodeIdentity, artifact_tree(), capture_bound(), capture_fixture(), capture_live(), capture_then_publish_fixture(), capture_with_decrypt(), CapturedModuleDescription (+67 more)

### Community 6 - "canonical_names.rs"
Cohesion: 0.08
Nodes (60): aggregate(), aggregate_alias_rejects_each_independent_identity_and_inheritance_anchor(), aggregate_cpp_alias(), aggregates(), canonical_collision_is_rejected_deterministically(), canonical_collisions_are_rejected_in_every_generated_symbol_namespace(), canonical_cpp_keeps_raw_comments_and_uses_one_symbol_for_inheritance(), CanonicalAliasOutcome (+52 more)

### Community 7 - "MemoryReader"
Cohesion: 0.08
Nodes (49): AtomicU8, closes_to_gobjects_slot(), DiscoveredGObjects, has_acyclic_outer_chain(), has_metaclass_closure(), IdentityDecrypt, probe_plain_uobject_tuples(), probe_uobject_layout() (+41 more)

### Community 8 - "driver.rs"
Cohesion: 0.13
Nodes (11): Color, CatalogSortField, compare_optional_last(), layout_header(), layout_table_row(), LayoutIssue, LayoutTableColumns, name_viewport() (+3 more)

### Community 9 - "SelectedOffsetLayout"
Cohesion: 0.10
Nodes (29): applying_a_preview_order_requires_the_same_group_membership(), assignment_is_atomic_and_confirming_the_current_group_is_a_no_op(), explicit_groups_order_available_items_and_preserve_unavailable_slots(), failed_item_rename_leaves_the_layout_unchanged(), is_locked_item(), locked_core_items_cannot_be_deleted_or_renamed_but_can_move_and_reorder(), output_settings_validate_kind_uniqueness_and_required_rows(), per_item_publication_settings_keep_identity_separate_from_output() (+21 more)

### Community 10 - "TuiState"
Cohesion: 0.08
Nodes (9): KeyCode, LayoutRow, Pane, Arc, Into, Result, runtime_target_selection_expands_read_only_dependencies_and_compatibility(), SavedView (+1 more)

### Community 11 - "GNames"
Cohesion: 0.09
Nodes (35): CaptureSafetyPolicy, Result, complete_walk_accounts_for_every_reported_name_id(), complete_walk_extends_to_a_1024_byte_name_without_truncation(), current_build_definition_decodes_the_verified_root_metadata_and_entry_header(), CurrentBuildDecrypt, decompose_index(), empty_name_walk_entry() (+27 more)

### Community 12 - "sdk_dump_replay.rs"
Cohesion: 0.09
Nodes (46): JoinHandle, capture_and_emit_from_module(), capture_and_emit_replay(), command_scoped_driver_sdk_dump_replay(), compact_driver_fixture(), current_build_fixture(), current_build_module(), current_build_sdk_dump_replay_verifies_success_and_unreliable_reads() (+38 more)

### Community 13 - "selected_publication.rs"
Cohesion: 0.16
Nodes (42): actor_gc_fixture(), actor_gc_list_publishes_a_complete_typed_runtime_sdk_companion(), actor_list_omission_withholds_native_aliases_but_keeps_sdk_alias(), actor_list_publication_preserves_each_pointer_recipe_independently(), actor_list_publishes_separate_property_runtime_aliases_and_typed_recipe(), compile_cpp_header(), compile_rust_catalog(), complete_external_consumer_coverage_publishes_accepted_items_and_typed_omissions() (+34 more)

### Community 14 - "tui.rs"
Cohesion: 0.10
Nodes (65): add_alias_dialog_validates_live_and_preserves_the_draft(), add_flow_can_explicitly_choose_unassigned_and_explains_the_consequence(), add_flow_commits_alias_and_named_group_as_one_transaction(), add_without_a_property_opens_an_actionable_notice(), alias_rename_dialog_is_visible_and_enter_commits(), applied_sort_saves_order_but_never_serializes_transient_catalog_state(), bulk_folding_uses_parent_headers_and_never_persists_or_dirties(), cancelling_add_at_either_step_leaves_the_manifest_unchanged() (+57 more)

### Community 15 - "RuntimeOffsetId"
Cohesion: 0.12
Nodes (17): 1. Establish the reflected boundary, 2. Enumerate pointer interpretations, 3. Enumerate bounded structural grammars, 4. Close exact object semantics, 5. Require uniqueness and preserve failures, 6. Publish the traversal, not a flattened number, Conservative consumer behavior, Corrected current-build result (+9 more)

### Community 16 - "String"
Cohesion: 0.09
Nodes (41): RawValue, aggregate(), Artifacts, BoundaryKind, CapturedRegistries, CaptureInput, CaptureResult, complete_registry_walks() (+33 more)

### Community 17 - "Invocation"
Cohesion: 0.05
Nodes (40): Branch, Co-location, Cognitive Load, Completion Criterion, Context Load, Context Pointer, Description, Duplication (+32 more)

### Community 18 - "sdk_runtime.rs"
Cohesion: 0.12
Nodes (34): ResolvedBootstrap, InteractiveSemanticSession, capture(), capture_single_pass(), complete_gnames_stage(), complete_gobjects_stage(), complete_reflection_layout_stage(), CompletedGNamesStage (+26 more)

### Community 19 - "ObjectSnapshot"
Cohesion: 0.13
Nodes (32): ambiguous_convenience_input_returns_structured_exact_candidates(), declaration_kind_name(), fixture(), json_is_the_authoritative_search_contract_with_exact_identity(), property(), render_search_text(), render_traversal_text(), request_error() (+24 more)

### Community 20 - "RuntimeDiscoveryTargetId"
Cohesion: 0.15
Nodes (18): actor_gc_list_is_a_distinct_target_with_actor_list_as_its_prerequisite(), closed_dependencies(), collect_dependencies(), compile_with_dependencies(), component_transform_is_dependency_closed_and_owns_two_runtime_discoveries(), request_compiler_rejects_dependency_cycles(), request_expands_dependencies_deterministically(), BTreeMap (+10 more)

### Community 21 - "sdk_snapshot.rs"
Cohesion: 0.12
Nodes (14): ActorArrayProbe, ComponentTransformProbe, prepend_actor_path_debug_steps(), PrimaryLevelActorArrayCandidate, retained_class_addresses(), retained_class_identity_resolution_visits_each_object_once(), BTreeSet, F (+6 more)

### Community 22 - "CaptureRequest"
Cohesion: 0.10
Nodes (19): CaptureRequest, current_capture_safety_policy_has_reviewed_registry_boundaries(), deferred_omissions_do_not_block_but_a_required_omission_does(), eager_runtime_attempts_every_closed_target_once(), first_milestone_requires_only_included_runtime_results(), OptionalCapability, OutputProfile, ProfileRequirements (+11 more)

### Community 23 - "XeDecrypt"
Cohesion: 0.11
Nodes (27): AtomicU64, c_void, KeyedXeDecryptFn, capture_bounded_xe_shellcode(), capture_keyed_shellcode(), decoded_xe_routine_extent(), decodes_the_complete_current_keyed_routine_through_its_return(), DefaultXeDecryptAbi (+19 more)

### Community 24 - "reflection_layout.rs"
Cohesion: 0.22
Nodes (37): coherent_empty_enums_do_not_erase_the_evidenced_names_role(), current_build_module(), current_build_replay_ignores_live_compatible_linker_mask_member_for_function_flags(), current_build_replay_rejects_two_closing_alignment_roles(), current_build_replay_selects_one_complete_reflection_layout(), equivalent_native_dispatch_sites_canonicalize_to_one_function_flags_candidate(), function_flags_selection_ignores_catalog_site_and_object_order(), function_flags_selection_is_relocation_invariant() (+29 more)

### Community 25 - "Result"
Cohesion: 0.13
Nodes (15): BrowserIdentity, BrowserRow, BrowserView, BrowserWork, format_path_row(), PackageDeclaration, PackagePathNode, Arc (+7 more)

### Community 26 - "current_build_module"
Cohesion: 0.19
Nodes (17): acyclic(), decode_setup_offset_program(), executable_window(), former_generic_function_flag_nominations(), function_flags_consumer_facts(), is_register(), OffsetProgramVm, register_family() (+9 more)

### Community 27 - ".into_records"
Cohesion: 0.15
Nodes (32): acknowledged_pawn_spec(), acknowledged_pawn_uses_unique_encrypted_pawn_fingerprint_when_name_is_raw(), actor_array_discovers_encrypted_data_with_raw_actor_elements(), actor_array_discovers_raw_data_with_encrypted_actor_elements(), actor_array_discovers_the_unique_bounded_tarray_of_captured_actor_instances(), actor_array_discovery_follows_independently_relocated_geometry_and_addresses(), actor_array_discovery_follows_member_relocation_without_an_oracle_input(), actor_array_keeps_bounded_tombstones_and_duplicates_visible_without_weakening_identity() (+24 more)

### Community 28 - "Issue tracker: GitHub"
Cohesion: 0.06
Nodes (30): Before exploring, read these, Domain Docs, File structure, Flag ADR conflicts, Use the glossary's vocabulary, Conventions, Issue tracker: GitHub, Pull requests as a triage surface (+22 more)

### Community 29 - "Result"
Cohesion: 0.11
Nodes (20): CrosstermBackend, Event, KeyEvent, drain_runtime_refresh(), escape_cancels_refresh_detached_and_preserves_the_accepted_catalog(), read_tui_event(), Drop, Duration (+12 more)

### Community 30 - "String"
Cohesion: 0.18
Nodes (31): HexU64, RuntimePathRole, accepted_member_offset(), accepted_runtime_record(), add_actor_list_aliases(), add_canonical_alias(), add_canonical_alias_from_property_alias(), add_canonical_property_aliases() (+23 more)

### Community 31 - "String"
Cohesion: 0.08
Nodes (29): ProjectedBrowserRow, AliasAction, AliasEditorState, automatic_discoveries_are_visible_but_not_editable_selections(), BrowserNode, BrowserRow, BrowserTreeRow, CatalogFilterEditorState (+21 more)

### Community 32 - "bootstrap.rs"
Cohesion: 0.08
Nodes (33): decoded_reflection_facts(), DecodedReflectionFacts, FieldTraversalEvidence, function_flags_site_module(), FunctionFlagsConsumerFact, has_primary_type_role(), IdentityDecrypt, is_executable_module_pointer() (+25 more)

### Community 33 - "runtime_offsets.rs"
Cohesion: 0.16
Nodes (24): component_transform_discovery(), component_velocity_record(), ComponentTransformCandidate, ComponentTransformDiscovery, ComponentVelocityCandidate, ComponentVelocityProbe, discover_component_transform_from_retained_actors(), discover_component_velocity() (+16 more)

### Community 34 - "SdkSnapshot"
Cohesion: 0.06
Nodes (67): Receiver, RecvTimeoutError, run_live_runtime_refresh_attempt(), runtime_refresh_error_requires_recapture(), a_detached_cancellation_can_retry_with_a_new_refresh_identity(), a_provisional_outcome_from_another_refresh_epoch_is_rejected(), ActiveRefreshGuard, asynchronous_cancellation_marks_pending_work_cancelled_and_reserves_one_attempt() (+59 more)

### Community 35 - "Triage"
Cohesion: 0.06
Nodes (29): Bad agent brief, Behavioral, not procedural, Complete acceptance criteria, Durability over precision, Examples, Explicit scope boundaries, Good agent brief (bug), Good agent brief (enhancement) (+21 more)

### Community 36 - "SemanticAnchor"
Cohesion: 0.11
Nodes (41): accepts_single_and_double_question_mark_wildcards_identically(), AobPattern, capture_executable_sections(), capture_executable_sections_with_policy(), captured_module_from_image(), CapturedModule, current_build_fixture_resolves_all_three_embedded_locators(), data_section_test_image() (+33 more)

### Community 37 - "discover_actor_array_from_world"
Cohesion: 0.16
Nodes (10): current_schema_round_trips_identity_evidence_and_zero_member_offset(), derive_enum_references(), LiveAddress, BTreeSet, Default, FnMut, Item, Iterator (+2 more)

### Community 38 - "engine.rs"
Cohesion: 0.07
Nodes (43): BitMix64, current_engine(), current_fuobject_item_reads_live_pointer_at_offset_zero(), current_reflection_layout_matches_live_ue427_records(), current_secondary_name_index_uses_updated_low_word_recipe(), current_uobject_fname_uses_high_word_for_name_index(), EngineDefinition, GNamesDefinition (+35 more)

### Community 39 - "Process"
Cohesion: 0.07
Nodes (27): 1. State the question, 2. Pick the language, 3. Isolate the logic in a portable module, 4. Build the smallest TUI that exposes the state, 5. Make it runnable in one command, 6. Hand it over, 7. Capture the answer and the prototype, Anti-patterns (+19 more)

### Community 40 - "Capture runtime eagerly before detached selection and publish one combined selected catalog"
Cohesion: 0.04
Nodes (41): Capture runtime eagerly before detached selection and publish one combined selected catalog, Combined physical artifact with preserved authority sections, Complete GNames and GObjects recipes, Context, Decision, Eager runtime outcomes and detached publication selection, Failure boundaries, Illustrative generated Rust (+33 more)

### Community 41 - "TslGame current-build index decoder and World-path research"
Cohesion: 0.07
Nodes (30): 2026-07-24 implementation update: SDK-first runtime reattachment, 2026-07-25 build-pinned GObjects companion correction, 2026-07-25 build-pinned live acceptance, Acceptance gaps and limitations, Actor-container branch, Actor schema and validator do not fit the live shape, Anchored code site and bytes, Authority boundary (+22 more)

### Community 42 - "teach/SKILL.md"
Cohesion: 0.07
Nodes (25): Learning Record Format, Numbering, Optional sections, Supersession, Template, What does _not_ qualify, When to write a learning record, MISSION.md Format (+17 more)

### Community 43 - "TslGame UObject, FName, and reflection-name decoder research"
Cohesion: 0.09
Nodes (22): 1. UObject `NamePrivate` / FName field decoding, 2026-07-24 reflection-layout promotion update, 2026-07-25 SetupOffset / V3 promotion update, 2026-07-27 FunctionFlags locator correction, 2026-07-27 UEnum entry-orientation correction, 2. FName component semantics, 3. GNames/FNameEntry decoding, 4. Class pointer decoding (+14 more)

### Community 44 - "gworld.rs"
Cohesion: 0.16
Nodes (23): broad_function_search_is_exact_cardinality_and_viewport_bounded(), browser_sort_reorders_only_declaration_siblings_and_preserves_selection(), coincident_native_and_script_packages_share_one_node_with_both_raw_identities(), collapsed_package_path_tree_projects_only_the_requested_root_range(), declaration_fixture(), declaration_kind_filter_uses_union_semantics_and_keeps_context_only_owners(), declaration_sections_collapse_without_rebuilding_unrelated_rows(), enum_reference_navigation_is_read_only_and_back_returns_to_exact_property() (+15 more)

### Community 45 - "Result"
Cohesion: 0.16
Nodes (29): Ok, S, build_runtime_enrichment(), edge(), gnames_recipe(), gobjects_recipe(), HexU32, load_provenance() (+21 more)

### Community 46 - "live_capture.rs"
Cohesion: 0.14
Nodes (31): Serialize, CanonicalDisplayProjection, SdkPropertyIdentity, aggregate(), convenience_and_exact_paths_share_the_same_composition(), convenience_resolution_fails_closed_with_exact_candidates(), fixture(), property() (+23 more)

### Community 47 - "provenance"
Cohesion: 0.14
Nodes (34): object_read_failure(), object_walk_entry(), ObjectInfo, ObjectSnapshot, ObjectWalkEntry, ObjectWalkStatus, HashMap, Into (+26 more)

### Community 48 - "Build-Agnostic TslGame Access, Traversal, and Enumeration"
Cohesion: 0.11
Nodes (19): Access invariants, Build-Agnostic TslGame Access, Traversal, and Enumeration, Capability dependencies and failure behavior, Capability pipeline, CI and architectural enforcement, Current baseline and residual hardcoding, Executive answer, External primary sources (+11 more)

### Community 49 - "Option"
Cohesion: 0.21
Nodes (23): binary_registers(), current_split_register_word_programs_are_recovered_from_data_flow(), decoded_word_programs(), decoder_programs_do_not_cross_word_and_pointer_register_widths(), immediate_u32(), immediate_u64(), is_gpr32(), ordered_word_programs() (+15 more)

### Community 50 - "main.rs"
Cohesion: 0.08
Nodes (8): capture_until_review_complete(), detached_recapture_repeats_full_capture_until_review_completes(), DetachedRuntimeDecision, FnMut, semantic_generation_rejects_nonempty_output_before_capture_without_force(), semantic_window_target_requires_the_tslgame_module_name(), validate_full_output_destination(), validate_semantic_target_module()

### Community 51 - "What You Must Do When Invoked"
Cohesion: 0.08
Nodes (24): For /graphify add and --watch, For /graphify query, For the commit hook and native CLAUDE.md integration, For --update and --cluster-only, /graphify, Honesty Rules, Interpreter guard for subcommands, Part A - Structural extraction for code files (+16 more)

### Community 52 - "HexU32"
Cohesion: 0.18
Nodes (22): discover_fixture_ownership(), discover_world_ownership(), discover_world_ownership_from_world(), ownership_chain_accepts_unrelated_acyclic_game_instance_outer(), ownership_chain_accepts_unrelated_acyclic_local_player_outer(), ownership_chain_discovers_complete_path_from_sdk_proved_unreferenced_gaps(), ownership_chain_discovery_follows_every_relocated_member_and_array_component(), ownership_chain_does_not_treat_fields_after_tarray_header_as_array_geometry() (+14 more)

### Community 53 - "Primary Actor Array runtime path and `ActorsForGC`"
Cohesion: 0.13
Nodes (12): Consequences, Context, Decision, Publish native Level-tail layout separately from reflected SDK declarations, Rejected alternatives, External consumer: numerically compatible, semantically flattened, How to retrieve the primary Actor List after `GWorld`, Primary Actor Array runtime path and `ActorsForGC` (+4 more)

### Community 54 - "Codebase Design"
Cohesion: 0.09
Nodes (21): 1. In-process, 2. Local-substitutable, 3. Remote but owned (Ports & Adapters), 4. True external (Mock), Deepening, Dependency categories, Seam discipline, Testing strategy: replace, don't layer (+13 more)

### Community 55 - "Runtime Publication Selection"
Cohesion: 0.09
Nodes (24): Actions Panel, ADR 0018, Detached TslGame State, Discard-Confirmation Modal, Deliberate Execute Action, Fresh Capture Action, Independent Horizontal and Vertical Viewports, Locked Rows (+16 more)

### Community 56 - "Result"
Cohesion: 0.12
Nodes (15): Accepted Pattern Catalog families, Build identity, Capture progression, Count-width follow-up, FunctionFlags, GNames, GObjects, Reflection ABI recovery (+7 more)

### Community 57 - "runtime_publication.rs"
Cohesion: 0.14
Nodes (28): automatic_bootstrap_provenance(), GeneratedProvenance, ReflectionRoleFailure, Display, Error, Formatter, bootstrap_evidence(), canonical_anchors() (+20 more)

### Community 58 - ".new"
Cohesion: 0.25
Nodes (22): Frame, Rect, centered_rect(), draw(), draw_alias_dialog(), draw_browser(), draw_catalog_filter(), draw_catalog_sort() (+14 more)

### Community 59 - "PipelineStage"
Cohesion: 0.16
Nodes (13): completed_counter_is_one_hundred_but_has_no_implicit_outcome(), incomplete_progress_never_rounds_to_one_hundred_percent(), PipelineStage, progress_report(), ProgressReport, Display, Drop, Duration (+5 more)

### Community 60 - "During the session"
Cohesion: 0.09
Nodes (19): ADR Format, Numbering, Optional sections, Template, What qualifies, When to offer an ADR, CONTEXT.md Format, Rules (+11 more)

### Community 61 - ".new"
Cohesion: 0.13
Nodes (36): bind_runtime_dependencies(), current_schema_replay(), current_schema_replay_accepts_bounded_xedecrypt_routine_reads(), current_schema_replay_accepts_zero_only_fname_number_cohort(), current_schema_replay_collapses_runtime_equivalent_gobjects_key_recipes(), current_schema_replay_crosses_sdk_json_then_same_attachment_runtime_gate(), current_schema_replay_ignores_untyped_reflection_member_prefixes(), current_schema_replay_rejects_distinct_xedecrypt_routine_identities() (+28 more)

### Community 62 - "WordDecoder32"
Cohesion: 0.13
Nodes (22): DecryptEvidence, GNamesEvidence, GObjectsEvidence, ReflectionLayoutEvidence, BootstrapDiscoveryRecord, capture_normalizes_encrypted_object_wrapper_to_its_exact_sdk_target(), current_capture_retains_exact_direct_array_and_set_enum_references(), false_boolean_and_zero_layout_members_are_preserved() (+14 more)

### Community 63 - "tslgame-build-agnostic-access-traversal-enumeration-20260728.md"
Cohesion: 0.15
Nodes (8): ADR 0016: Layer core offsets and runtime enrichment, Consequences, Context, Decision, Status, Consequences, Considered options, Persist the Selected Offset Layout separately from provenance

### Community 64 - "HTML Report Format"
Cohesion: 0.10
Nodes (18): Call-graph collapse, Candidate card, Cross-section (good for layered shallowness), Diagram patterns, Hand-built boxes-and-arrows (when Mermaid's layout fights you), Header, HTML Report Format, Mass diagram (good for "interface as wide as implementation") (+10 more)

### Community 65 - "RuntimeHandoff"
Cohesion: 0.25
Nodes (5): MouseEvent, ensure_index_visible(), enum_navigation_and_back_leave_composition_manifest_and_dirty_state_unchanged(), rect_contains(), state_supports_add_retarget_rename_remove_and_inline_breadcrumbs()

### Community 66 - "Decision"
Cohesion: 0.10
Nodes (19): 10. DecryptCIndex discovery model, 11. Provenance and repair, 1. Scope and output boundary, 2. Self-derived build profiles, 3. Signature and AOB policy, 4. Atomic live probing, 5. Persistent configuration and resolved state, 6. Offset Workbench TUI (+11 more)

### Community 67 - "Dumper offset-catalog integration evidence"
Cohesion: 0.10
Nodes (19): Bootstrap and globals, Camera, health, and roster, Classification, Conclusion, Discovery bounds, Dumper offset-catalog integration evidence, Elevated production acceptance, Evidence boundary and build identity (+11 more)

### Community 68 - "Result"
Cohesion: 0.18
Nodes (9): NoReadMemory, read_vec3(), AtomicUsize, BTreeMap, BTreeSet, Instant, Mutex, TemporalReplayMemory (+1 more)

### Community 69 - "managed_publication.rs"
Cohesion: 0.23
Nodes (16): forced_sdk_and_runtime_promotion_replace_managed_artifacts_only(), incomplete_stage_and_mid_promotion_failure_preserve_prior_managed_set(), promote(), promote_impl(), promote_runtime_complete(), promote_runtime_incomplete(), promote_sdk(), root() (+8 more)

### Community 70 - "Vec"
Cohesion: 0.10
Nodes (28): HashSet, WritableSection, catalog_route_reads_only_authorized_store_when_bulk_data_capture_is_skipped(), catalog_route_uses_only_authorized_direct_store_targets_without_writable_fallback(), catalog_storage_qword(), decoded_worlds(), discover(), discover_from_catalog() (+20 more)

### Community 71 - "template.sh"
Cohesion: 0.22
Nodes (16): ask(), ask_secret(), banner(), _clear(), finish(), note(), open_url(), pause() (+8 more)

### Community 72 - "Decision"
Cohesion: 0.11
Nodes (18): 10. TslDumper is a read-only behavioral oracle, 1. Progress and terminal outcomes are separate, 2. Normal process memory is the default Dumper transport, 3. Live reads and local checking have a hard boundary, 4. GNames validation is a complete walk, 5. Every finalist receives a complete GObjects Walk, 6. Capture epochs prevent mixed live state, 7. Parallelism is bounded and deterministic (+10 more)

### Community 73 - "Production bootstrap AOB research: `XeDecrypt` and `GNames`"
Cohesion: 0.10
Nodes (21): 2026-07-25 build-pinned GNames locator correction, Accepted current-build code locator, Accessor-derived current-build fixture, Authority boundary, Closed decoder output, Closed decoder output, Current routine-pair fixture, Evidence ledger (+13 more)

### Community 74 - "game_version.rs"
Cohesion: 0.23
Nodes (16): detect_from_memory(), detects_current_live_tslgame_version_through_driver(), extend_version_scan(), find_rdata_section(), find_version_markers(), is_version_char(), parse_version_at(), read_u16() (+8 more)

### Community 75 - "BTreeSet"
Cohesion: 0.40
Nodes (5): Accepted consumer and AOB, Rejected locators and limitations, Semantic closure and rejected linker evidence, Target and build identity, TslGame FunctionFlags locator refresh — 2026-07-27

### Community 76 - "SdkDeclarationIdentity"
Cohesion: 0.11
Nodes (14): crate::engine::BitMix64, crate::engine::PointerDecoding, GObjectsItemLayoutValue, GObjectsSlotIdentityValue, ObjectRegistryItemLayout, PointerDecodingValue, ReviewedBuildPinnedAuthority, From (+6 more)

### Community 77 - "Decision"
Cohesion: 0.11
Nodes (17): 10. Cleanup and repository boundary, 1. Product and command surface, 2. Reference-style bootstrap scanning, 3. Memory and traversal, 4. TslDumper-compatible SDK output, 5. SDK index boundary, 6. Offset Generator scope, 7. Selection manifest and generated Rust (+9 more)

### Community 78 - "TslGame opaque SDK-name recovery"
Cohesion: 0.11
Nodes (18): 1. Runtime FName/UObject/FField reflection: exact shipped identity, 2. Same-build source, UHT products, rename maps, and PDBs: possible exact original spelling, 3. Cooked assets, packages, metadata, and redirects: sometimes an exact mapping, 4. Historical/version-correlated SDKs: candidate recovery, not automatic proof, 5. Heuristic/canonical overlays: readable SDK without corrupting identity, Hard facts and inferences, Immediate conclusion for the concrete path, Phase A — retain the raw evidence first (+10 more)

### Community 79 - "SDK Declaration Tree TUI performance research"
Cohesion: 0.11
Nodes (17): 1. Loading is wasteful but bounded, 2. Projection dominates the perceived hang, 3. Rendering is already viewport-sliced, 4. Search multiplies the same work, A. Build a detached navigation index once, B. Expose a lazy/range browser projection, C. Separate search results from tree expansion, Complexity and memory tradeoffs (+9 more)

### Community 80 - "Unreal Engine startup versus SDK bootstrap roots"
Cohesion: 0.11
Nodes (17): 1. Do not start the SDK walk from UWorld, 2. Find and validate registries by semantics, not by who initialized first, 3. Treat generated outputs as different kinds of values, 4. Use the startup lifecycle only to choose good code neighborhoods, Concrete consequences for SDK and runtime discovery, Do not merge three different meanings of “init”, FName registry / “GNames”, FWorldContext, UWorld, and “GWorld” (+9 more)

### Community 81 - "memory.rs"
Cohesion: 0.07
Nodes (39): Range, batch_ranges(), capture_ranges_deduplicates_equal_live_reads(), compute_worker_pool_configuration_survives_a_complete_recapture(), configure_compute_workers(), CountingMemory, driver_attachment_uses_the_protocol_advertised_by_the_server(), driver_batch_safe() (+31 more)

### Community 82 - "MemoryReadResult"
Cohesion: 0.15
Nodes (12): Evidence boundary, External-consumer member-offset authority for TslGame v2607.1.2.3, Gameplay/private field assessment, Ghidra and Cheat Engine corroboration, Historical `kaka code` application-path corroboration, Local player and controller, Primary actor list, Question (+4 more)

### Community 83 - "pe_dumper.rs"
Cohesion: 0.24
Nodes (11): parse_sections(), PeDumper, PeDumper<'a, M>, read_u16(), read_u32(), M, Path, Result (+3 more)

### Community 84 - "Single-pass, profile-driven SDK dump"
Cohesion: 0.12
Nodes (15): 1. Normal runtime is one linear pipeline, 2. Profiles are exact and manually maintained, 3. Memory transport is explicit, 4. PE Dump and machine-readable output are optional, 5. Traversal errors are reported without restarting the walk, 6. Discovery tooling is outside normal SDK generation, Acceptance criteria, Accepted operational baseline (+7 more)

### Community 85 - "Decision"
Cohesion: 0.12
Nodes (16): 1. Production authority is closed, 2. Bootstrap is independent semantic discovery, 3. Reflection authority means exact declaration identity, 4. Native offsets use bounded post-walk semantics, 5. Discovery is fail-closed and omission is explicit, 6. Every emitted value has machine-readable provenance, 7. Known values are test/debug oracles only, 8. Tests prove semantic authority (+8 more)

### Community 86 - "Production bootstrap AOB research: `GWorld` / live `UWorld`"
Cohesion: 0.12
Nodes (16): Build identity, Class closure, Cross-check against supplied working constants, Current-build accounting, Evidence ledger, Existing direct-store pattern, Ghidra readers, GObjects membership and internal index (+8 more)

### Community 87 - "Vec"
Cohesion: 0.14
Nodes (13): HANDLE, DriverReadProtocol, legacy_live_memory_batches_as_individual_direct_reads(), LiveMemory, LiveMemory<'a>, ProcessMemory, Drop, Result (+5 more)

### Community 88 - "MemoryTuning"
Cohesion: 0.33
Nodes (11): executable_native_pointer_strengthens_one_competing_flags_candidate(), executable_native_strengthening_follows_the_live_member_when_relocated(), former_generic_mask_and_live_cohort_path_admits_both_regression_candidates(), function_address(), null_native_member_on_non_native_functions_is_valid_evidence(), readable_non_executable_native_pointer_does_not_become_required(), select_function_flags_with_native_evidence(), SelectedFunctionFlags (+3 more)

### Community 89 - "Version refresh evidence report"
Cohesion: 0.12
Nodes (16): Authorization and blockers, Baseline failures, Build identity, Build-pinned promotion, Canonical names and selectors, Capture sessions and elevation, Duplicate-surface audit, Live semantic probes (+8 more)

### Community 90 - "snapshot_version_surfaces.py"
Cohesion: 0.31
Nodes (15): build_snapshot(), file_record(), git_status(), main(), parse_args(), parse_offset_selections(), parse_pattern_catalog(), parse_rust_surface() (+7 more)

### Community 91 - "Answers"
Cohesion: 0.13
Nodes (15): 1. Why are the five symbols missing?, 2. What authority supplies each missing symbol?, 3. Can `UWORLD` be recovered by traversing all objects at runtime?, 4. Which required path members actually exist in the captured SDK?, 5. What does the Actors example establish?, 6. Why are `GAME_INSTANCE`, `LOCAL_PLAYERS`, and `PLAYER_CONTROLLER` absent as flat constants while their values are in recipes?, 7. What should a later implementation session verify or change?, Answers (+7 more)

### Community 92 - "target_offset.txt coverage against the SDK and selected offsets"
Cohesion: 0.13
Nodes (14): Captured-artifact outcome, Complete 206-entry matrix, Implementation follow-up, Important semantic refinements, Intentionally excluded (1), Limitations, Method, Missing from both: 86 proved absences (+6 more)

### Community 93 - "gnames_replay.rs"
Cohesion: 0.33
Nodes (10): changed_records(), compare(), file_transition(), keyed(), load_snapshot(), main(), parse_args(), Namespace (+2 more)

### Community 94 - "DecodedPropertyOffsetProgram"
Cohesion: 0.20
Nodes (20): component_transform_emits_two_typed_records_from_one_common_multi_object_layout(), component_transform_equal_semantic_regions_remain_ambiguous(), component_transform_follows_relocated_layout_without_oracle_input(), component_transform_follows_relocated_translation_member_grammar(), component_transform_omits_both_values_when_no_layout_agrees(), component_transform_reports_read_failed_without_selecting_partial_samples(), component_transform_requires_diverse_location_samples(), component_transform_requires_exact_owned_scene_component_samples() (+12 more)

### Community 95 - "select_validated_unreal_target"
Cohesion: 0.19
Nodes (8): SectionCapturePolicy, FakeTargetValidation, FakeUnrealTargetAdapter, LiveUnrealTargetAdapter, select_validated_unreal_target(), semantic_target_adapter_fails_closed_for_every_window_module_and_pe_boundary(), UnrealTargetAdapter, Target

### Community 96 - "Diagnosing Bugs"
Cohesion: 0.14
Nodes (13): Completion criterion — a tight loop that goes red, Diagnosing Bugs, Minimise, Non-deterministic bugs, Phase 1 — Build a feedback loop, Phase 2 — Reproduce + minimise, Phase 3 — Hypothesise, Phase 4 — Instrument (+5 more)

### Community 98 - "Publish an authority-discriminated pinned SDK index"
Cohesion: 0.29
Nodes (6): Consequences, Context, Decision, Publish an authority-discriminated pinned SDK index, Rejected alternatives, Supersedes

### Community 99 - "Vec"
Cohesion: 0.29
Nodes (4): KindScope, BTreeSet, Default, KindFilterState

### Community 100 - "AggregateIdentity"
Cohesion: 0.14
Nodes (27): command_name(), command_scoped_read_memory_v2_uses_a_fresh_connection_and_returns_classified_result(), complete_page_walk_round_trip_covers_resident_4k_2m_and_1g_mappings(), concurrent_page_table_change_retry_count_and_failing_level_are_preserved(), decoded(), deterministic_demand_zero_page_captures_all_non_resident_evidence(), deterministic_resident_4k_page_walk_captures_all_paging_evidence(), deterministic_untouched_page_becomes_readable_after_target_touch() (+19 more)

### Community 102 - "Refresh TslGame Version"
Cohesion: 0.14
Nodes (14): Define completion before changing code, Establish repository authority, Preflight capture and elevation, Promote reviewed build-pinned authority, Recover the new values with the MCP walkthrough, Refresh all Pattern Catalog families, Refresh evidence, tests, and duplicate surfaces, Refresh presentation and selection intent (+6 more)

### Community 103 - "Steps"
Cohesion: 0.15
Nodes (12): 1. Detect package manager, 2. Install dependencies, 3. Initialize Husky, 4. Create `.husky/pre-commit`, 5. Create `.lintstagedrc`, 6. Create `.prettierrc` (if missing), 7. Verify, 8. Commit (+4 more)

### Community 104 - "Test-Driven Development"
Cohesion: 0.15
Nodes (10): Designing for Mockability, When to Mock, Anti-patterns, Rules of the loop, Seams — where tests go, Test-Driven Development, What a good test is, Bad Tests (+2 more)

### Community 105 - "Process"
Cohesion: 0.15
Nodes (12): 1. Gather context, 2. Explore the codebase (optional), 3. Draft vertical slices, 4. Quiz the user, 5. Publish the tickets to the configured tracker, Acceptance criteria, Blocked by, <NN> — <Ticket title> (+4 more)

### Community 106 - ".with_protocol"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Diagnose: Save and generate failed: Selected offset layout has unassigned planned items: CURRENT_LEVEL, Source Nodes

### Community 107 - "Steps"
Cohesion: 0.17
Nodes (11): 1. Detect the environment, 2. Install dependency-cruiser, 3. Write the config, 4. Wire it into the checks, 5. Scaffold the example package, 6. Prove the rules bite, 7. Document the convention, Notes (+3 more)

### Community 108 - "wayfinder/SKILL.md"
Cohesion: 0.17
Nodes (11): Chart the map, Fog of war, Invocation, Out of scope, Plan, don't do, Refer by name, The Map, The map body (+3 more)

### Community 109 - "TslGame current-build name-index generator evidence"
Cohesion: 0.17
Nodes (12): Cheat Engine live semantic closure, Comparison index closes through retained GNames, Exact current-build programs, Ghidra consumer and data-flow evidence, Locked invocation identity, Non-zero number behavior, `OBJECT_ID_2` must remain separate, Production acceptance boundary (+4 more)

### Community 110 - "EngineDefinition"
Cohesion: 0.21
Nodes (13): LiveRuntimeCapture<'a, M>, push_runtime_record(), ReplayObject, Duration, FnMut, Into, Option, Result (+5 more)

### Community 111 - "For each issue the user raises"
Cohesion: 0.18
Nodes (10): 1. Listen and lightly clarify, 2. Explore the codebase in the background, 3. Assess scope: single issue or breakdown?, 4. File the GitHub issue(s), 5. Continue the session, For a breakdown (multiple issues), For a single issue, For each issue the user raises (+2 more)

### Community 112 - "TslGame Unreal Engine version evidence"
Cohesion: 0.18
Nodes (11): Archived v2607 target identity is not an engine version, Compiled version records, Conclusion, Consequences for Dumper, Direct engine-version evidence in the archived v2607 image, Embedded metadata strings, Historical TslDumper evidence, Limitations and next proof step (+3 more)

### Community 113 - "MemoryReadResult"
Cohesion: 0.18
Nodes (9): DriverMappingKind, DriverPagingEvidence, CapturedRanges, CapturedRead, MemoryReadOutcome, MemoryReadResult, BTreeMap, From (+1 more)

### Community 114 - "Ask Matt"
Cohesion: 0.20
Nodes (9): Ask Matt, Codebase health, Context hygiene, Crossing sessions, On-ramps, Precondition, Standalone, The main flow: idea → ship (+1 more)

### Community 115 - "Workflow"
Cohesion: 0.20
Nodes (9): 1. Gather Requirements, 2. Generate Designs (Parallel Sub-Agents), 3. Present Designs, 4. Compare Designs, 5. Synthesize, Anti-Patterns, Design an Interface, Evaluation Criteria (+1 more)

### Community 116 - "Migrate to Shoehorn"
Cohesion: 0.20
Nodes (9): `as Type` → `fromPartial()`, `as unknown as Type` → `fromAny()`, Install, Large objects with few needed properties, Migrate to Shoehorn, Migration patterns, When to use each, Why shoehorn? (+1 more)

### Community 117 - "Obsidian Vault"
Cohesion: 0.20
Nodes (9): Create a new note, Find index notes, Find related notes, Linking, Naming conventions, Obsidian Vault, Search for notes, Vault location (+1 more)

### Community 118 - "TslGame version-sensitive surfaces"
Cohesion: 0.25
Nodes (8): 8.1 XeDecrypt, 8.2 GNames, 8.3 GObjects, 8.4 UObjectLayout, 8.5 ReflectionLayout, 8.6 GWorld, 8.7 Unreflected native fields and compatibility mirrors, 8. Family walkthroughs

### Community 119 - "Runtime attachment, World selection, and catalog publication"
Cohesion: 0.20
Nodes (10): Decisions to pressure-test before implementation, Detach versus retain, Executive answer, Publication recommendation, Recommended TUI and attachment state machine, Runtime attachment, World selection, and catalog publication, What the current output proves, What Windows requires (+2 more)

### Community 120 - "SDK runtime-layout architecture recommendation"
Cohesion: 0.20
Nodes (10): Current implementation gaps, Decisive findings, Field-by-field disposition, GObjects has three decoding boundaries, Implementation sequence for the later `$implement` pass, Recommended module boundary, Reflection roles were inverted or flattened, Review conclusion (+2 more)

### Community 121 - "TslGame hardcoded data and pattern-searching audit"
Cohesion: 0.11
Nodes (19): 10. Implication for a future TslGame version-refresh skill, 1. Current CLI authority routing, 2.1 Pinned definition and identity, 2.2 Fixed extraction and layout program, 2.3 Classification, 2. Default Build-Pinned SDK Capture: mixed constants and AOB locators, 5.1 Canonical Name Catalog, 5.2 Offset Manifest / selection file (+11 more)

### Community 122 - "Staged checklist"
Cohesion: 0.17
Nodes (27): AggregateLocation, BrowserActivation, BrowserRowKind, BrowserSort, build_aggregate_locations(), build_declaration_orders(), build_enum_locations(), build_package_declarations() (+19 more)

### Community 123 - "select_function_flags_with_native_evidence"
Cohesion: 0.33
Nodes (5): ADR 0012: Schema 6 persists complete UObject and reflection recipes, Consequences, Context, Decision, Status

### Community 124 - "Result"
Cohesion: 0.27
Nodes (17): build_live_runtime_capture_catalog(), CombinedCoreSupportingSection, load_provenance(), render_combined_core_item(), render_rust(), require_document_schema(), require_recipe(), resolve_combined_core() (+9 more)

### Community 125 - "RuntimeDiscoveryRecord"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why does lowercase x in the offset catalog appear to do nothing, and how should save, publish, and TslGame recapture behave?, Source Nodes

### Community 126 - "ADR 0015: Publish typed traversal recipes in Rust and JSON"
Cohesion: 0.20
Nodes (4): Refresh capture runner, Route contract, State and elevation, Surface snapshots

### Community 127 - "Steps"
Cohesion: 0.22
Nodes (8): 1. Ask scope, 2. Copy the hook script, 3. Add hook to settings, 4. Ask about customization, 5. Verify, Setup Git Guardrails, Steps, What Gets Blocked

### Community 128 - "Ghidra MCP and Cheat Engine MCP build-refresh walkthrough"
Cohesion: 0.12
Nodes (17): 10. Evidence capture, 1. Safety and authority, 2.1 Attach Cheat Engine without a debugger, 2.2 Open the matching static program, 2.3 Prove static/live identity, 2. Open and lock one build, 3. Discover Ghidra MCP capabilities, 4. Recover a candidate from static semantics (+9 more)

### Community 129 - "Scaffold Exercises"
Cohesion: 0.22
Nodes (8): Directory naming, Example: stubbing from a plan, Exercise variants, Lint rules summary, Moving/renaming exercises, Required files, Scaffold Exercises, Workflow

### Community 130 - "to-spec/SKILL.md"
Cohesion: 0.22
Nodes (8): Further Notes, Implementation Decisions, Out of Scope, Problem Statement, Process, Solution, Testing Decisions, User Stories

### Community 131 - "graphify reference: extra exports and benchmark"
Cohesion: 0.22
Nodes (8): graphify reference: extra exports and benchmark, Step 6b - Wiki (only if --wiki flag), Step 7 - Neo4j export (only if --neo4j or --neo4j-push flag), Step 7a - FalkorDB export (only if --falkordb or --falkordb-push flag), Step 7b - SVG export (only if --svg flag), Step 7c - GraphML export (only if --graphml flag), Step 7d - MCP server (only if --mcp flag), Step 8 - Token reduction benchmark (only if total_words > 5000)

### Community 132 - "ADR 0014: Make exact-identity build-pinned SDK capture the default"
Cohesion: 0.22
Nodes (8): ADR 0014: Make exact-identity build-pinned SDK capture the default, Consequences, Context, Date, Decision, Rejected alternatives, Status, Supersedes

### Community 133 - "ADR 0017: Select runtime discovery targets before reattachment"
Cohesion: 0.18
Nodes (10): InitialRegisterValues, SelectorRegisterValues, DecodedPropertyOffsetProgram, live_zero_element_sizes_do_not_erase_ue4_13_property_base_roles(), property_base_replay(), property_stride_is_not_used_as_unknown_type_alignment(), PropertyOffsetProgramShape, Self (+2 more)

### Community 134 - "CaptureAndEmitResult"
Cohesion: 0.20
Nodes (11): OsString, format_rust(), invalid_generated_rust_reports_rustfmt_failure(), Result, Vec, rustfmt_formats_generated_source_from_standard_input(), implicit_and_explicit_run_select_the_pinned_mode_without_a_catalog(), normalized_args() (+3 more)

### Community 135 - "Dumper"
Cohesion: 0.11
Nodes (14): ADR 0015: Publish typed traversal recipes in Rust and JSON, Consequences, Context, Decision, Status, Dump only the PE image, Dump the build-pinned SDK, Dump the fixed Core Offset Catalog (+6 more)

### Community 136 - "BuildIdentity"
Cohesion: 0.17
Nodes (21): RuntimeOffsetId, alias_source_comment(), published_discovery_paths(), published_recipe_matches_target(), PublishedPathAlternative, PublishedPathEdge, PublishedPathLocation, PublishedPathRecipe (+13 more)

### Community 137 - "Result"
Cohesion: 0.29
Nodes (7): Authority routing, Duplicates, fixtures, and historical oracles, Non-AOB discovery envelopes, Pattern families, Presentation and consumer intent, Route-specific artifact expectations, TslGame version-sensitive surfaces

### Community 138 - "Result"
Cohesion: 0.29
Nodes (6): Consequences, Context, Decision, Refresh the live Runtime Capture Catalog from the SDK-first TUI, Rejected alternatives, Supersedes and preserves

### Community 139 - "provenance"
Cohesion: 0.16
Nodes (27): actor_cohort_relation(), actor_container_path_discovers_a_relocated_unreferenced_field_inside_an_sdk_gap(), actor_container_path_uses_reflection_and_returns_the_selected_actor_cohort(), actor_gc_array_discovers_a_relocated_inline_native_tail_at_properties_size_boundary(), ActorArrayDiscovery, aggregate(), captured_class_addresses(), captured_class_addresses_include_exact_subclasses_and_exclude_unrelated_classes() (+19 more)

### Community 140 - "Bounded current-build discovery procedure"
Cohesion: 0.14
Nodes (38): ActorArrayCandidate, align_up(), array_layout_candidates(), CandidateWindow, captured_class_full_name(), captured_instance_addresses(), contiguous_qword_windows(), decode_pointer() (+30 more)

### Community 141 - "Process"
Cohesion: 0.25
Nodes (7): 1. Pin the fixed point, 2. Identify the spec source, 3. Identify the standards sources, 4. Spawn both sub-agents in parallel, 5. Aggregate, Process, Why two axes

### Community 142 - "Runtime Catalog Refresh ownership and `ActorsForGC` diagnosis"
Cohesion: 0.25
Nodes (7): `ActorsForGC` result, Ownership root cause and fix, Pawn and camera dependency result, Reproduced outcomes, Runtime Catalog Refresh ownership and `ActorsForGC` diagnosis, Scope and authority boundary, Verification

### Community 143 - "request-refactor-plan/SKILL.md"
Cohesion: 0.25
Nodes (7): Commits, Decision Document, Further Notes (optional), Out of Scope, Problem Statement, Solution, Testing Decisions

### Community 144 - "<Questionnaire title>"
Cohesion: 0.25
Nodes (7): Anything else?, Context, Document structure, How to answer, <Questionnaire title>, <Theme heading>, What load is the system expected to handle at launch?

### Community 145 - "writing-shape/SKILL.md"
Cohesion: 0.25
Nodes (7): Conversational feel, Format arguments to actually have, Grounding, Out of scope, Pulling from the pile, The loop, Writing rhythm

### Community 146 - "resolve_locator"
Cohesion: 0.29
Nodes (7): 1. Start from a fresh current-invocation capture, 2. Verify the capture identity and bootstrap before inspecting numbers, 3. Inspect GWorld candidate accounting, 4. Inspect the complete LocalPlayers ownership chain, 5. Inspect the complete Actor List path, 6. Validate detached publication and migrate the consumer, Rediscovery playbook after a game update

### Community 147 - ".rebuild_browser"
Cohesion: 0.10
Nodes (13): atomic_write(), atomic_write_bundle(), BuildIdentity, DiscoveryOutcome<T>, replace_file(), Formatter, Path, Result (+5 more)

### Community 148 - "Semantic closure by family"
Cohesion: 0.20
Nodes (9): Evidence record, GNames, GObjects, GWorld, Pattern Catalog family checklist, ReflectionLayout, Semantic closure by family, UObjectLayout (+1 more)

### Community 149 - "8. Family walkthroughs"
Cohesion: 0.10
Nodes (20): 1. Resolve the active Level from reflection, 2. Find the actor container, 3. Discover and validate the array header, Authority model, Bounded candidate windows, Candidate generation, Complete-chain validation, Current accepted evidence (+12 more)

### Community 150 - "Ubiquitous Language"
Cohesion: 0.29
Nodes (6): Example dialogue, Output Format, Process, Re-running, Rules, Ubiquitous Language

### Community 151 - "Process"
Cohesion: 0.29
Nodes (6): 1. Scope the procedure, 2. Map each stage's journey, 3. Author the wizard, 4. Verify and hand off, Process, Wizard

### Community 152 - "SDK model authority for reflected offsets"
Cohesion: 0.29
Nodes (6): Consequences, Considered Options, Context, Decision, SDK model authority for reflected offsets, Supersedes

### Community 153 - "Publish external-consumer coverage and the primary Actor List native layout"
Cohesion: 0.29
Nodes (6): Consequences, Context, Decision, Publish external-consumer coverage and the primary Actor List native layout, Rejected alternatives, Verification

### Community 154 - "Publish Component Transform and a live-runtime capture catalog"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Fill TRAJECTORY_GRAVITY_Z in offset-selections.yaml Weapons and output/2607.1.2.3/selected-offsets.rs using Ghidra, Cheat Engine, and ../external/src/game/address.rs, Source Nodes

### Community 155 - "Domain Docs"
Cohesion: 0.29
Nodes (6): ADRs, Before Exploring, Consumer Rules, Domain Docs, Layout, Normative Context and Glossary

### Community 156 - "TslGame build-pinned live acceptance — 2026-07-27"
Cohesion: 0.29
Nodes (6): Locator and runtime-decrypt evidence, Reflection safety evidence, Scope, Stable build identity, Successful elevated acceptance, TslGame build-pinned live acceptance — 2026-07-27

### Community 157 - "write_capture_failure"
Cohesion: 0.29
Nodes (6): capture_failure_bundle_preserves_the_original_error_and_phase_authority(), CapturePhase, preserve_capture_failure(), Error, T, write_capture_failure()

### Community 158 - "ReflectionRoleFailure"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Can we do the standard script from README.md using target/release/dumper.exe run with process memory, semantic discovery, pattern-catalog.yaml, offset-selections.yaml, and an output directory?, Source Nodes

### Community 159 - "First-milestone live acceptance procedure"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Create a stateless CLI adapter that traverses the SDK dump like the TUI, with JSON parity, text rendering, and fail-closed convenience paths., Source Nodes

### Community 160 - "Agent skills"
Cohesion: 0.33
Nodes (5): Agent skills, Domain docs, graphify, Issue tracker, Triage labels

### Community 161 - "writing-beats/SKILL.md"
Cohesion: 0.33
Nodes (5): Ending the journey, Grounding, Pulling from the pile, What is a beat, Writing rhythm

### Community 162 - "graphify reference: query, path, explain"
Cohesion: 0.33
Nodes (5): For /graphify explain, For /graphify path, graphify reference: query, path, explain, Step 0 — Constrained query expansion (REQUIRED before traversal), Step 1 — Traversal

### Community 163 - "C++ SDK as the primary automatic output"
Cohesion: 0.33
Nodes (5): C++ SDK as the primary automatic output, Consequences, Context, Decision, Supersedes

### Community 164 - "Q: Create the script on the root working directory. so I can execute by doing `sudo --inline ./script.ps1` something like that."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Create the script on the root working directory. so I can execute by doing `sudo --inline ./script.ps1` something like that., Source Nodes

### Community 165 - "Q: Okay lets fix those"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay lets fix those, Source Nodes

### Community 166 - "Keep runtime layout recipes typed and role-complete"
Cohesion: 0.33
Nodes (5): Consequences, Context, Decision, Keep runtime layout recipes typed and role-complete, Rejected alternatives

### Community 167 - "Q: Why can PlayerCameraManager FOV be found from the SDK Dump but not manually through the TUI, and how should a CLI lookup adapter provide the same output?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why can PlayerCameraManager FOV be found from the SDK Dump but not manually through the TUI, and how should a CLI lookup adapter provide the same output?, Source Nodes

### Community 168 - "Index SDK declaration browsing and retain exact enum links"
Cohesion: 0.12
Nodes (15): Consequences, Context, Decision, Index SDK declaration browsing and retain exact enum links, Rejected alternatives, CLI audit, Conclusion, Exact camera-cache path in the current SDK (+7 more)

### Community 169 - "ValidatedPatternCatalog"
Cohesion: 0.15
Nodes (13): Debug, LiveCapture, LiveCapture<'a, M>, LiveCaptureResult, LiveRuntimeCapture, Display, Error, Formatter (+5 more)

### Community 170 - "loop-me/SKILL.md"
Cohesion: 0.40
Nodes (4): Definition of done, The loop lens, The workspace, Vocabulary

### Community 171 - "Pattern Catalog family checklist"
Cohesion: 0.22
Nodes (9): Collect independent static and live evidence, Decode before accepting, Open one research session, Publish a verified refresh, Refresh Pattern Catalog, Reproduce and bound the failure, Start from repository authority, Verify the repository state (+1 more)

### Community 173 - "Schema 5 requires pre-consumption bootstrap evidence"
Cohesion: 0.40
Nodes (4): Consequences, Context, Decision, Schema 5 requires pre-consumption bootstrap evidence

### Community 174 - "Pattern-assisted current-invocation bootstrap discovery"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How does CAMERA_CACHE_FOV get the two 0x10 components when Engine::PlayerCameraManager::*6335449dc4 GObjects Reflection is not accessible in the TUI?, Source Nodes

### Community 175 - "Pattern-assisted current-invocation bootstrap discovery"
Cohesion: 0.40
Nodes (5): Consequences, Context, Decision, Pattern-assisted current-invocation bootstrap discovery, Supersession

### Community 176 - "Issue Tracker"
Cohesion: 0.40
Nodes (4): Conventions, Frontmatter, Issue Tracker, Publishing and Fetching

### Community 177 - "SDK dump versus pasted and selected offsets for 2607.1.2.3"
Cohesion: 0.25
Nodes (7): Bitfield and bool cautions, Exhaustive 206-row comparison, Nested field-path cautions, Question and evidence boundary, Result, SDK dump versus pasted and selected offsets for 2607.1.2.3, What the SDK dump can and cannot add to selected output

### Community 178 - "CoordinateKind"
Cohesion: 0.22
Nodes (12): build_relationship_index(), default_declaration_relationships(), relationship_failure_states_round_trip_without_selecting_an_endpoint(), Into, Self, schema_ten_round_trips_exact_declaration_relationships(), SdkDeclarationIdentity, SdkDeclarationRelationship (+4 more)

### Community 179 - "Q: Fix all current git pre-commit errors"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Fix all current git pre-commit errors, Source Nodes

### Community 180 - "Q: What Unreal Engine version does the current Tsl/TslGame target use, and can UE 4.23 be confirmed?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What Unreal Engine version does the current Tsl/TslGame target use, and can UE 4.23 be confirmed?, Source Nodes

### Community 181 - "Q: Assess current Dumper against ADR 0007 and confirm the Unreal Engine version used by TslGame"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Assess current Dumper against ADR 0007 and confirm the Unreal Engine version used by TslGame, Source Nodes

### Community 182 - "Q: How should Dumper architecturally find GNames, GObjects, FNamePool-like layouts, and decryption while using TslDumper patterns without blind implementation?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should Dumper architecturally find GNames, GObjects, FNamePool-like layouts, and decryption while using TslDumper patterns without blind implementation?, Source Nodes

### Community 183 - "Q: Where should production AOB discovery meet Ghidra and Cheat Engine research while preserving exactly-once capture?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Where should production AOB discovery meet Ghidra and Cheat Engine research while preserving exactly-once capture?, Source Nodes

### Community 184 - "Q: Where should a runtime-loaded YAML PatternCatalog enter production capture?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Where should a runtime-loaded YAML PatternCatalog enter production capture?, Source Nodes

### Community 185 - "Q: Okay thats for GNames, what about UWorld?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay thats for GNames, what about UWorld?, Source Nodes

### Community 186 - "Q: Continue the Dumper handoff with research and architectural analysis before confirming the full pipeline."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Continue the Dumper handoff with research and architectural analysis before confirming the full pipeline., Source Nodes

### Community 187 - "Q: How do XeDecrypt Pattern Catalog candidates flow into patched-bytecode execution and LiveCapture acceptance?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How do XeDecrypt Pattern Catalog candidates flow into patched-bytecode execution and LiveCapture acceptance?, Source Nodes

### Community 188 - "Q: As based on the C:/Users/erdha/AppData/Local/Temp/dumper-handoff-dufWiD.md; we haven't test the pipeline from running the dumper. Lets run it and elevate it run as admin"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: As based on the C:/Users/erdha/AppData/Local/Temp/dumper-handoff-dufWiD.md; we haven't test the pipeline from running the dumper. Lets run it and elevate it run as admin, Source Nodes

### Community 189 - "Q: Based on the handoff, should GObjects ambiguity be solved by the offset-generator TUI with CRUD and alias naming?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Based on the handoff, should GObjects ambiguity be solved by the offset-generator TUI with CRUD and alias naming?, Source Nodes

### Community 190 - "Q: Trace the full Dumper pipeline from live discovery and GObjects/reflection walking through SDK and generated offsets, then run it elevated to locate the blocker."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Trace the full Dumper pipeline from live discovery and GObjects/reflection walking through SDK and generated offsets, then run it elevated to locate the blocker., Source Nodes

### Community 191 - "Q: Based on these evidence, why it is showing error? Why can't we have a simple implementation from ../reference/TslDumper; perhaps it does not need many offsets?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Based on these evidence, why it is showing error? Why can't we have a simple implementation from ../reference/TslDumper; perhaps it does not need many offsets?, Source Nodes

### Community 192 - "Q: What is the percentage of our progress to solve this? Also what are we are kinda fighting for?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is the percentage of our progress to solve this? Also what are we are kinda fighting for?, Source Nodes

### Community 193 - "Q: What is the simplest way to make default run use a build-pinned current-build SDK path while preserving the existing semantic-discovery pipeline behind an explicit flag, and where are the CLI, capture, and test seams?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is the simplest way to make default run use a build-pinned current-build SDK path while preserving the existing semantic-discovery pipeline behind an explicit flag, and where are the CLI, capture, and test seams?, Source Nodes

### Community 194 - "Q: Okay now the current state of our codebase is fully working and able to traverse and dump all the SDK we need. Now what I need is to not overcomplicate the current requirement. Currently I want it to have full pipeline to be generating an offset. So SDK is our reflection helper, but for XeDecrypt, UWorld, GameInstance, Actors, LocalPlayers, etc. It needed to attach the livegame then knowing which one is the correct and not null. After that mostly we able to traverse through SDK and publish an offset. Are there anything that I miss on this? Let me know. Lets do grill-with-docs"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay now the current state of our codebase is fully working and able to traverse and dump all the SDK we need. Now what I need is to not overcomplicate the current requirement. Currently I want it to have full pipeline to be generating an offset. So SDK is our reflection helper, but for XeDecrypt, UWorld, GameInstance, Actors, LocalPlayers, etc. It needed to attach the livegame then knowing which one is the correct and not null. After that mostly we able to traverse through SDK and publish an offset. Are there anything that I miss on this? Let me know. Lets do grill-with-docs, Source Nodes

### Community 195 - "Q: Yes I agree. Oh yea all the research is already on docs/research I hope you use it very carefully."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Yes I agree. Oh yea all the research is already on docs/research I hope you use it very carefully., Source Nodes

### Community 196 - "Q: Yes. All the pipeline exist on "Full Offset Tree_[unknowncheats.me]_.html""
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Yes. All the pipeline exist on "Full Offset Tree_[unknowncheats.me]_.html", Source Nodes

### Community 197 - "Q: On the stable branch we have correctly define that. Can you check it out?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: On the stable branch we have correctly define that. Can you check it out?, Source Nodes

### Community 198 - "Q: Okay lets try run again to elevate and debug it"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay lets try run again to elevate and debug it, Source Nodes

### Community 199 - "Q: How does reflection property offset validation distinguish ElementSize stride from alignment and StructProperty referenced alignment?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How does reflection property offset validation distinguish ElementSize stride from alignment and StructProperty referenced alignment?, Source Nodes

### Community 200 - "Q: Why does live reflection layout discovery report UEnum.Names/name-index ambiguity between offsets 0 and 4?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why does live reflection layout discovery report UEnum.Names/name-index ambiguity between offsets 0 and 4?, Source Nodes

### Community 201 - "Q: Why does live reflection layout discovery report UFunction.FunctionFlags ambiguity between 0xF0 and 0x124?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why does live reflection layout discovery report UFunction.FunctionFlags ambiguity between 0xF0 and 0x124?, Source Nodes

### Community 202 - "Q: Lets try to find these offsets. It able to find because of the UWorld is found. Remember that the pipeline is we attach it again based on the SDK and also TUI is for deciding where is the pipeline after attaching."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Lets try to find these offsets. It able to find because of the UWorld is found. Remember that the pipeline is we attach it again based on the SDK and also TUI is for deciding where is the pipeline after attaching., Source Nodes

### Community 203 - "Q: Do all the recommendation"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Do all the recommendation, Source Nodes

### Community 204 - "Q: What is the highest existing test seam for TUI-selected runtime discovery between SDK capture and same-PID reattachment, and which modules orchestrate it?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is the highest existing test seam for TUI-selected runtime discovery between SDK capture and same-PID reattachment, and which modules orchestrate it?, Source Nodes

### Community 205 - "Q: Okay now I want you to $diagnosing-bugs and also compare with our SDK dumper with community's from. The community's dumper result is on `E:\E-Xenon\PUBG\SDK 2607.1.1.91` and our dumper's result is on output-selected-runtime; The difference is a lot. Our dumper's has 145 files and the community's is 711 files. Please compare and which one is the difference and investigate it."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay now I want you to $diagnosing-bugs and also compare with our SDK dumper with community's from. The community's dumper result is on `E:\E-Xenon\PUBG\SDK 2607.1.1.91` and our dumper's result is on output-selected-runtime; The difference is a lot. Our dumper's has 145 files and the community's is 711 files. Please compare and which one is the difference and investigate it., Source Nodes

### Community 206 - "Q: Do all the recommendation regarding to solve the dumper hole."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Do all the recommendation regarding to solve the dumper hole., Source Nodes

### Community 207 - "Q: Okay what about the RUNTIME_ENRICHMENT how can I fill this?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay what about the RUNTIME_ENRICHMENT how can I fill this?, Source Nodes

### Community 208 - "Q: What about the command to run and show the TUI"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What about the command to run and show the TUI, Source Nodes

### Community 209 - "Q: What is the command when I ran the ./output-selected-runtime ? It seems i unable to ran it again."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is the command when I ran the ./output-selected-runtime ? It seems i unable to ran it again., Source Nodes

### Community 210 - "Q: The offset selections in output-selected-runtime are our reference and do not match the new one. How can I generate like those again?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: The offset selections in output-selected-runtime are our reference and do not match the new one. How can I generate like those again?, Source Nodes

### Community 211 - "Q: Document how to run Dumper from source and generate offsets from an existing dump."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Document how to run Dumper from source and generate offsets from an existing dump., Source Nodes

### Community 212 - "Q: Solve the UWorld->CurrentLevel pipeline into actors using the external executable in ../external as reference."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Solve the UWorld->CurrentLevel pipeline into actors using the external executable in ../external as reference., Source Nodes

### Community 213 - "Q: What bounded candidate ranges does the actor-container discovery use?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What bounded candidate ranges does the actor-container discovery use?, Source Nodes

### Community 214 - "Q: How should Dumper recover current actor and ownership paths without catalog constants selecting values?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should Dumper recover current actor and ownership paths without catalog constants selecting values?, Source Nodes

### Community 215 - "Q: How should offset-generator produce address.rs-like grouped sortable output and show each offset source in a scrollable TUI?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should offset-generator produce address.rs-like grouped sortable output and show each offset source in a scrollable TUI?, Source Nodes

### Community 216 - "Q: How should selected offsets be grouped, sourced, include FName decoders, and browsed in the TUI?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should selected offsets be grouped, sourced, include FName decoders, and browsed in the TUI?, Source Nodes

### Community 217 - "Q: Improve the TUI UX: make group changing smooth and complete, make the SDK declaration tree identify inheritance, polymorphism, and super relationships, and support manual sorting."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Improve the TUI UX: make group changing smooth and complete, make the SDK declaration tree identify inheritance, polymorphism, and super relationships, and support manual sorting., Source Nodes

### Community 218 - "Q: What is the highest existing behavioral seam to test the agreed TUI group picker, manual Selected Offset Layout ordering, and exact SDK Declaration Relationships?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is the highest existing behavioral seam to test the agreed TUI group picker, manual Selected Offset Layout ordering, and exact SDK Declaration Relationships?, Source Nodes

### Community 219 - "Q: Why did sdk_capture fail with UEnum.Names/name-index has no closing candidate?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why did sdk_capture fail with UEnum.Names/name-index has no closing candidate?, Source Nodes

### Community 220 - "Q: Okay what about the struct that is named alike of this `u_217821sj`? Is that our problem or the GObjects itself being named that?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay what about the struct that is named alike of this `u_217821sj`? Is that our problem or the GObjects itself being named that?, Source Nodes

### Community 221 - "Q: Okay then what about like these? E_009780ff04 _b01a55f6c8; // 0x0040(0x0001), UParticleModuleOrbit : U_70bcf80b27. Can we not able to fix those?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay then what about like these? E_009780ff04 _b01a55f6c8; // 0x0040(0x0001), UParticleModuleOrbit : U_70bcf80b27. Can we not able to fix those?, Source Nodes

### Community 222 - "Q: Okay yes please add it to the spec. So do the $to-spec"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay yes please add it to the spec. So do the $to-spec, Source Nodes

### Community 223 - "Q: What is --canonical-sdk?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is --canonical-sdk?, Source Nodes

### Community 224 - "Q: Make canonical SDK processing mandatory rather than optional."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Make canonical SDK processing mandatory rather than optional., Source Nodes

### Community 225 - "Q: Where is the highest existing test seam for ReflectionLayout FunctionFlags candidate provenance from Pattern Catalog through complete layout selection, and what tests cover competing role candidates?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Where is the highest existing test seam for ReflectionLayout FunctionFlags candidate provenance from Pattern Catalog through complete layout selection, and what tests cover competing role candidates?, Source Nodes

### Community 226 - "Q: How does the driver memory transport perform legacy/v2 reads and surface exact failures in live semantic capture?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How does the driver memory transport perform legacy/v2 reads and surface exact failures in live semantic capture?, Source Nodes

### Community 227 - "Q: Okay now continue to test the dumper via driver. As the TslGame is ready"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay now continue to test the dumper via driver. As the TslGame is ready, Source Nodes

### Community 228 - "Q: Okay now lets run the Dumper by using pwsh7 and use driver communication to start the pipeline from SDK dumping to TUI to offset generation."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay now lets run the Dumper by using pwsh7 and use driver communication to start the pipeline from SDK dumping to TUI to offset generation., Source Nodes

### Community 229 - "Q: Okay now lets run the Dumper by using pwsh7 and use driver communication to start the pipeline from SDK dumping to TUI to offset generation."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay now lets run the Dumper by using pwsh7 and use driver communication to start the pipeline from SDK dumping to TUI to offset generation., Source Nodes

### Community 230 - "Q: Why did live SDK capture fail with UEnum.Names/name-index after GNames and GObjects completed?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why did live SDK capture fail with UEnum.Names/name-index after GNames and GObjects completed?, Source Nodes

### Community 231 - "Q: Why did live SDK capture still report no UEnum.Names/name-index candidate after correcting entry +0 versus +4?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why did live SDK capture still report no UEnum.Names/name-index candidate after correcting entry +0 versus +4?, Source Nodes

### Community 232 - "Q: How can Process Memory Transport resolve the image base when Toolhelp module enumeration is access denied but ReadProcessMemory works?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How can Process Memory Transport resolve the image base when Toolhelp module enumeration is access denied but ReadProcessMemory works?, Source Nodes

### Community 233 - "Q: Why did UEnum Names +0x58 with entry word +0x4 falsely pass live reflection selection?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why did UEnum Names +0x58 with entry word +0x4 falsely pass live reflection selection?, Source Nodes

### Community 234 - "Q: Why did current exact_path selections using _hash property names fail even though the generated C++ SDK showed those fields?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why did current exact_path selections using _hash property names fail even though the generated C++ SDK showed those fields?, Source Nodes

### Community 235 - "Q: Why did GWorld runtime discovery fail when --skip-data-sections was enabled even though the catalog decoded 16 direct-store targets?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why did GWorld runtime discovery fail when --skip-data-sections was enabled even though the catalog decoded 16 direct-store targets?, Source Nodes

### Community 236 - "Q: How should LocalPawn runtime discovery select AcknowledgedPawn when schema-13 exposes only an obfuscated raw property name?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should LocalPawn runtime discovery select AcknowledgedPawn when schema-13 exposes only an obfuscated raw property name?, Source Nodes

### Community 237 - "Q: Why is the Offset Generator TUI slow on output-selected-process-20260727-225645-skip-data, and should a flag filter it to structs or enums?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why is the Offset Generator TUI slow on output-selected-process-20260727-225645-skip-data, and should a flag filter it to structs or enums?, Source Nodes

### Community 238 - "Q: It seem based on the output-selected-process-20260727-225645-skip-data/offsets.rs we miss alot alike of XeDecrypt, GNames, Chunk_Size, UWorld. If Uworld is able to find on runtime as it is need to traverse all the array then we need to do it. But for the other else, we need to find from the SDK. Example would be Actors. The pipeline is already exist on "Full Offset Tree_[unknowncheats.me]_.html" and also ../external/src/game/mod.rs; I want it you to find through SDK."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: It seem based on the output-selected-process-20260727-225645-skip-data/offsets.rs we miss alot alike of XeDecrypt, GNames, Chunk_Size, UWorld. If Uworld is able to find on runtime as it is need to traverse all the array then we need to do it. But for the other else, we need to find from the SDK. Example would be Actors. The pipeline is already exist on "Full Offset Tree_[unknowncheats.me]_.html" and also ../external/src/game/mod.rs; I want it you to find through SDK., Source Nodes

### Community 239 - "Q: What I am missing is where is the actor container after Engine.UWorld -> CurrentLevel"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What I am missing is where is the actor container after Engine.UWorld -> CurrentLevel, Source Nodes

### Community 240 - "Q: Can you find where is the Ulevel -> NativeActorContainer? What I see on Engine_classes.h:5416 is a char pad_160[0x48]; // 0x0160(0x0048) That does not represent anything. I want it to be clear on the SDK."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Can you find where is the Ulevel -> NativeActorContainer? What I see on Engine_classes.h:5416 is a char pad_160[0x48]; // 0x0160(0x0048) That does not represent anything. I want it to be clear on the SDK., Source Nodes

### Community 241 - "Q: Why is ULevel NativeActorContainer not reflected, can it be mitigated, and how does ActorsForGC at 0x358 affect the actor-array path?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why is ULevel NativeActorContainer not reflected, can it be mitigated, and how does ActorsForGC at 0x358 affect the actor-array path?, Source Nodes

### Community 242 - "Q: How should ULevel ActorsForGC be discovered and published without misrepresenting reflected Engine_classes.h?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should ULevel ActorsForGC be discovered and published without misrepresenting reflected Engine_classes.h?, Source Nodes

### Community 243 - "Q: How can enum declarations be browsed from enum-typed SDK properties in the TUI?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How can enum declarations be browsed from enum-typed SDK properties in the TUI?, Source Nodes

### Community 244 - "Q: Why could alias rename not be accepted interactively in the TUI?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why could alias rename not be accepted interactively in the TUI?, Source Nodes

### Community 245 - "Q: How should SDK declaration search avoid rebuilding the TUI tree for every keystroke?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should SDK declaration search avoid rebuilding the TUI tree for every keystroke?, Source Nodes

### Community 246 - "Q: Should the declaration kind filter support multiple kinds simultaneously or exactly one kind?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Should the declaration kind filter support multiple kinds simultaneously or exactly one kind?, Source Nodes

### Community 247 - "Q: Summarize every accepted TUI performance and navigation recommendation before implementation, with examples."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Summarize every accepted TUI performance and navigation recommendation before implementation, with examples., Source Nodes

### Community 248 - "Q: How should SDK package names such as /Game/Engine/** be parsed into a hierarchical TUI tree without corrupting identity?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should SDK package names such as /Game/Engine/** be parsed into a hierarchical TUI tree without corrupting identity?, Source Nodes

### Community 249 - "Q: How should the Offset Generator TUI make the SDK Declaration Tree responsive while adding optional kind filters, package paths, bounded search, and exact enum reference navigation without changing SDK authority?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should the Offset Generator TUI make the SDK Declaration Tree responsive while adding optional kind filters, package paths, bounded search, and exact enum reference navigation without changing SDK authority?, Source Nodes

### Community 250 - "Q: Does the neo4j able to support a different domain or project?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Does the neo4j able to support a different domain or project?, Source Nodes

### Community 251 - "Q: How to do seaprate database or separate project on neo4j?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How to do seaprate database or separate project on neo4j?, Source Nodes

### Community 252 - "Q: Create a devcontainer directory that consists of docker-compose.yaml with Neo4j."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Create a devcontainer directory that consists of docker-compose.yaml with Neo4j., Source Nodes

### Community 253 - "Q: How does the responsive SDK declaration browser connect CLI kind scope, one-pass SDK loading, viewport projection, enum navigation, and tests?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How does the responsive SDK declaration browser connect CLI kind scope, one-pass SDK loading, viewport projection, enum navigation, and tests?, Source Nodes

### Community 254 - "Q: It seems we are still unable to do scroll horizontal or vertial by using keyboard. I think we can use alike of vim motion. What do you think?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: It seems we are still unable to do scroll horizontal or vertial by using keyboard. I think we can use alike of vim motion. What do you think?, Source Nodes

### Community 255 - "Q: What about changing the save-and-generate to use s lowercase for save then X uppercase for save-and-generate"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What about changing the save-and-generate to use s lowercase for save then X uppercase for save-and-generate, Source Nodes

### Community 256 - "Q: Also the when doing save and also generate please make it popup for the progress bar and also it is very hard to quit when opening TUI."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Also the when doing save and also generate please make it popup for the progress bar and also it is very hard to quit when opening TUI., Source Nodes

### Community 257 - "Q: What is the highest test seam for eager one-attachment runtime capture, detached TUI selection, and combined selected publication?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What is the highest test seam for eager one-attachment runtime capture, detached TUI selection, and combined selected publication?, Source Nodes

### Community 258 - "Q: Okay now I want to do $research again, if the UWorld based on our research is alike of an array that sometime is null and live. Then how we can get the UWorld value? Then as well I want you to find all the offsets from ../external/src/game/address.rs to the $research as well. Find it from SDK."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay now I want to do $research again, if the UWorld based on our research is alike of an array that sometime is null and live. Then how we can get the UWorld value? Then as well I want you to find all the offsets from ../external/src/game/address.rs to the $research as well. Find it from SDK., Source Nodes

### Community 259 - "Q: I need to know where does the SDK come from and also where the offset come from"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: I need to know where does the SDK come from and also where the offset come from, Source Nodes

### Community 260 - "Q: After finding UWorld from an AOB and verifying it as Engine.World, how do we get the Actors array when it is absent from the SDK?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: After finding UWorld from an AOB and verifying it as Engine.World, how do we get the Actors array when it is absent from the SDK?, Source Nodes

### Community 261 - "Q: As you say that the Actors unable to show as <Actor> instead of padding, because no FProperty describes it. How can we mitigate this?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: As you say that the Actors unable to show as <Actor> instead of padding, because no FProperty describes it. How can we mitigate this?, Source Nodes

### Community 262 - "Q: What if the Actor address change? This Dumper function is to find all the offset as the executable changes, module base, etc."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: What if the Actor address change? This Dumper function is to find all the offset as the executable changes, module base, etc., Source Nodes

### Community 263 - "Q: Do verify with the cheat eengine mcp"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Do verify with the cheat eengine mcp, Source Nodes

### Community 264 - "Q: Okay now I want to do $research especially regarding the SDK. We know some of them are like this (TslGame::*fdc37f7e0a::*c39f86b6f7) that alphanumerical struct is very essential or needed in our case of SDK Dumping. How can we ge tthose data with the real name of it, instead of the gibberish alphanumerical?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay now I want to do $research especially regarding the SDK. We know some of them are like this (TslGame::*fdc37f7e0a::*c39f86b6f7) that alphanumerical struct is very essential or needed in our case of SDK Dumping. How can we ge tthose data with the real name of it, instead of the gibberish alphanumerical?, Source Nodes

### Community 265 - "Q: Okay now how can we ensure that our dumper doesn't have anything to be hardcoded for access,traverse,and enumerate TslGame when it is updating the game?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay now how can we ensure that our dumper doesn't have anything to be hardcoded for access,traverse,and enumerate TslGame when it is updating the game?, Source Nodes

### Community 266 - "Q: Why does the Runtime Publication Selection manifest reject component_transform in offset-selections.toml?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why does the Runtime Publication Selection manifest reject component_transform in offset-selections.toml?, Source Nodes

### Community 267 - "Q: I think instead of that four changes, we need to know the walkthrough how we get that value by using ghidra mcp and cheat engine mcp. So when another build-version released, we still able to find it. So lets do $skill-creator"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: I think instead of that four changes, we need to know the walkthrough how we get that value by using ghidra mcp and cheat engine mcp. So when another build-version released, we still able to find it. So lets do $skill-creator, Source Nodes

### Community 268 - "Q: -me It seems I want to add some UI/UX on TUI when adding an item to the group or non group on popup when failed we have a message because of what."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: -me It seems I want to add some UI/UX on TUI when adding an item to the group or non group on popup when failed we have a message because of what., Source Nodes

### Community 269 - "Q: $grill-me It seems I want to add some UI/UX on TUI when adding an item to the group or non group on popup when failed we have a message because of what."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: $grill-me It seems I want to add some UI/UX on TUI when adding an item to the group or non group on popup when failed we have a message because of what., Source Nodes

### Community 270 - "Q: I want to ask and do $research in terms of SDK and also UnrealEngine how does the Engine init at first? Is it from GName, or the init is on UWorld? As this is helping me to find the SDK offset that I need."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: I want to ask and do $research in terms of SDK and also UnrealEngine how does the Engine init at first? Is it from GName, or the init is on UWorld? As this is helping me to find the SDK offset that I need., Source Nodes

### Community 271 - "Q: How should this project distinguish GNames, GObjects, GWorld, UWorld, reflected member offsets, native offsets, registry layouts, and runtime addresses?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How should this project distinguish GNames, GObjects, GWorld, UWorld, reflected member offsets, native offsets, registry layouts, and runtime addresses?, Source Nodes

### Community 272 - "Q: Okay lets create the $to-spec"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay lets create the $to-spec, Source Nodes

### Community 273 - "Q: Implement the typed SDK discovery domain contract across capture, SDK index, Core publication, and selected publication."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Implement the typed SDK discovery domain contract across capture, SDK index, Core publication, and selected publication., Source Nodes

### Community 274 - "Q: It seems on the TUI, I unable to rename because of the type of the row is function/recipe. Oh yea please add a enable/disable on the row so when generating it can be neat. So I want you to $implement but give me an example first then stop."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: It seems on the TUI, I unable to rename because of the type of the row is function/recipe. Oh yea please add a enable/disable on the row so when generating it can be neat. So I want you to $implement but give me an example first then stop., Source Nodes

### Community 275 - "Q: TUI rows shown as function/recipe cannot be renamed; add row enable/disable and distinguish the two generated output types"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: TUI rows shown as function/recipe cannot be renamed; add row enable/disable and distinguish the two generated output types, Source Nodes

### Community 277 - "hitl-loop.template.sh"
Cohesion: 0.83
Nodes (3): capture(), hitl-loop.template.sh script, step()

### Community 278 - "coordinate_eager_runtime_and_detached_selection"
Cohesion: 0.33
Nodes (5): Consequences, Context, Decision, Rejected alternatives, Require a canonical-name overlay companion SDK

### Community 279 - ".validate"
Cohesion: 0.14
Nodes (29): actor_array_path_keeps_the_pointer_boundary_typed(), closed_models_reject_unknown_fields(), current_schema_load_rederives_normalized_targets_from_captured_cpp_types(), enriched_eager_accounting_requires_every_supported_target_exactly_once(), fixture(), immediately_preceding_schema_requires_recapture_for_typed_discovery_contract(), malformed_duplicate_identities_and_unsupported_schema_are_rejected(), missing_and_ambiguous_outcomes_enforce_exactly_one_semantics() (+21 more)

### Community 280 - "GLOSSARY.md Format"
Cohesion: 0.50
Nodes (3): GLOSSARY.md Format, Rules, Structure

### Community 281 - "writing-fragments/SKILL.md"
Cohesion: 0.50
Nodes (3): File format, What is a fragment, Writing rhythm

### Community 282 - "graphify reference: add a URL and watch a folder"
Cohesion: 0.50
Nodes (3): For /graphify add, For --watch, graphify reference: add a URL and watch a folder

### Community 283 - "graphify reference: commit hook and native CLAUDE.md integration"
Cohesion: 0.50
Nodes (3): For git commit hook, For native CLAUDE.md integration, graphify reference: commit hook and native CLAUDE.md integration

### Community 284 - "graphify reference: incremental update and cluster-only"
Cohesion: 0.50
Nodes (3): For --cluster-only, For --update (incremental re-extraction), graphify reference: incremental update and cluster-only

### Community 285 - "Interactive offset onboarding via `sig-review`"
Cohesion: 0.50
Nodes (3): Consequences, Considered Options, Interactive offset onboarding via `sig-review`

### Community 286 - "SDK dump via `sdk-dump` subcommand ported from TslDumper"
Cohesion: 0.50
Nodes (3): Consequences, Considered Options, SDK dump via `sdk-dump` subcommand ported from TslDumper

### Community 287 - "Q: Find how the external consumer derives LOCAL_PLAYER, ACTORS_ARRAY, PLAYER_CONTROLLER, TIME_SECONDS, TIME_TILL_EXPLOSION, EXPLODE_STATE, TRAINING_MAP_GRID, RECENTLY_RENDERED, MORTAR_ROTATION, and MORTAR_ENTITY using Ghidra, Cheat Engine, and SDK reflection, then update offset-selections.yaml safely."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Find how the external consumer derives LOCAL_PLAYER, ACTORS_ARRAY, PLAYER_CONTROLLER, TIME_SECONDS, TIME_TILL_EXPLOSION, EXPLODE_STATE, TRAINING_MAP_GRID, RECENTLY_RENDERED, MORTAR_ROTATION, and MORTAR_ENTITY using Ghidra, Cheat Engine, and SDK reflection, then update offset-selections.yaml safely., Source Nodes

### Community 288 - "3. Production semantic route: Pattern Catalog AOBs"
Cohesion: 0.15
Nodes (18): DiscoveryStatus, discovery_diagnostic(), external_mapping_items(), ExternalConsumerCoverageOutcome, ExternalConsumerCoverageReport, ExternalConsumerCoverageResult, LiveRuntimeCaptureCatalog, LiveRuntimeCaptureDiscoveryCatalogEntry (+10 more)

### Community 289 - "4. Runtime and non-AOB semantic discovery"
Cohesion: 0.15
Nodes (27): aggregate_rejection_summary(), AuthorityEvidence, bootstrap_detector_report(), debug_candidate_report(), debug_candidate_sort_key(), DebugCandidateReport, DebugPointerStepReport, DependencyReport (+19 more)

### Community 290 - "3. Production semantic route: Pattern Catalog AOBs"
Cohesion: 0.50
Nodes (4): 3.1 Current catalog inventory, 3.2 Selection semantics, 3.3 What must be refreshed, 3. Production semantic route: Pattern Catalog AOBs

### Community 291 - "Q: Where should production AOB discovery meet live Ghidra and Cheat Engine evidence for current XeDecrypt and GNames?"
Cohesion: 0.50
Nodes (3): Answer, Outcome, Q: Where should production AOB discovery meet live Ghidra and Cheat Engine evidence for current XeDecrypt and GNames?

### Community 292 - "Q: How should live XeDecrypt catalog discovery avoid false RIP operands and cross-page routine reads?"
Cohesion: 0.50
Nodes (3): Answer, Outcome, Q: How should live XeDecrypt catalog discovery avoid false RIP operands and cross-page routine reads?

### Community 293 - ".handle_key_at"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay yes do the recommended updates to the skills., Source Nodes

### Community 294 - "CaptureSafetyPolicy"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Why on the TUI we cannot attach to TslGame and do semantic or runtime discovery directly, see the result, and save it directly?, Source Nodes

### Community 295 - "Expose SDK traversal through a stateless JSON-first CLI adapter"
Cohesion: 0.33
Nodes (5): Consequences, Context, Decision, Expose SDK traversal through a stateless JSON-first CLI adapter, Rejected alternatives

### Community 296 - "Q: Design the corrected SDK-first TUI-triggered live Offset Catalog refresh flow"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Design the corrected SDK-first TUI-triggered live Offset Catalog refresh flow, Source Nodes

### Community 300 - "Q: Okay that is very nasty, Can you improve on this on the TUI? Oh yea the search navigation as well need an example to the searchbox as it is very important."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay that is very nasty, Can you improve on this on the TUI? Oh yea the search navigation as well need an example to the searchbox as it is very important., Source Nodes

### Community 317 - "Q: Create a CLI adapter that traverses the SDK dump like the TUI so humans and agents receive the same context and data."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Create a CLI adapter that traverses the SDK dump like the TUI so humans and agents receive the same context and data., Source Nodes

### Community 318 - "Q: Compare every pasted 2607.1.2.3 offset with selected-offsets.rs and find support in the local SDK dump only."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Compare every pasted 2607.1.2.3 offset with selected-offsets.rs and find support in the local SDK dump only., Source Nodes

### Community 319 - ".value"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay have we update the offset catalog as well to the new one? I want to adapt because we have 148 offsets that absent., Source Nodes

### Community 320 - "4. Runtime and non-AOB semantic discovery"
Cohesion: 0.50
Nodes (4): 4.1 GWorld, 4.2 Ownership and gameplay paths, 4.3 Consequence, 4. Runtime and non-AOB semantic discovery

### Community 323 - "IdentityDecrypt"
Cohesion: 0.18
Nodes (24): exact_sdk_query_request_accepts_the_utf8_bom_emitted_by_powershell_pipes(), initialize_tracing(), interactive_terminal(), lexical_normalize(), LiveArgs, main(), pinned_mode_rejects_semantic_and_post_sdk_options(), read_exact_traversal_request() (+16 more)

### Community 324 - "OffsetsProvenance"
Cohesion: 0.17
Nodes (22): Deserialize, AuthorityKind, DetachedRepresentation, GNamesRootRecipe, GObjectsItemLayoutRecipe, GObjectsRegistryRecipe, GObjectsSlotIdentityRecipe, OffsetsProvenance (+14 more)

### Community 325 - "runtime_publication.rs"
Cohesion: 0.25
Nodes (17): ActorsBranch, LocalPlayersPath, OwnershipBranch, PublishedArrayGeometry, PublishedPathEdge, PublishedPathLocation, PublishedPathRole, PublishedTransitionKind (+9 more)

### Community 326 - "Q: How does to find the offset of Local_Players and Actors, also UWorld, and summarize it?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: How does to find the offset of Local_Players and Actors, also UWorld, and summarize it?, Source Nodes

### Community 327 - "Q: But the current_level of 0x7D8 is working. Do you want to test it as well on the ../external?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: But the current_level of 0x7D8 is working. Do you want to test it as well on the ../external?, Source Nodes

### Community 328 - "Q: So basically we have a two fallback for the Current_level as it pinpoint to the same as well. How does everyone knowing from the unreflected padding region and currently mirrors the same encrypted payload? By knowing this we can also know how the Actor Container and Actor data comes from as well."
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: So basically we have a two fallback for the Current_level as it pinpoint to the same as well. How does everyone knowing from the unreflected padding region and currently mirrors the same encrypted payload? By knowing this we can also know how the Actor Container and Actor data comes from as well., Source Nodes

### Community 329 - "Q: Okay then if we basically don't know that the unreflected region is exist and provide anything useful, then how can basically reverse and find of the usage that we want?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Okay then if we basically don't know that the unreflected region is exist and provide anything useful, then how can basically reverse and find of the usage that we want?, Source Nodes

### Community 330 - "Q: I see. Thats worth to remember. So on current session I want you to remember and record it on the docs/research by invoking $research"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: I see. Thats worth to remember. So on current session I want you to remember and record it on the docs/research by invoking $research, Source Nodes

### Community 331 - "Q: Do we need anything to update on existing skills on .agent/skills ?"
Cohesion: 0.40
Nodes (4): Answer, Outcome, Q: Do we need anything to update on existing skills on .agent/skills ?, Source Nodes

### Community 332 - "CaptureArgs"
Cohesion: 0.18
Nodes (17): CaptureArgs, CapturePublication<'a>, Cli, Commands, PatternCatalogArgs, PatternCatalogCommand, PatternCatalogInitArgs, PeDumpArgs (+9 more)

### Community 333 - "generate_artifacts_with_candidates"
Cohesion: 0.18
Nodes (18): complete_fixture_publishes_fixed_schema_seven_catalog_and_compilable_rust(), core_failure_still_writes_the_discovery_report_and_no_authoritative_pair(), CoreCatalog, enrichment_is_atomic_and_explicitly_null_without_blocking_core(), every_core_family_and_typed_failure_outcome_writes_only_a_report(), fixture(), generate_artifacts(), generate_artifacts_with_candidates() (+10 more)

### Community 334 - "MemoryTuning"
Cohesion: 0.25
Nodes (9): attach_capture_target(), ValidatedWindowTarget, AttachedProcess, MemoryTransport, MemoryTuning, Default, Display, Formatter (+1 more)

### Community 335 - "velocity_fixture"
Cohesion: 0.26
Nodes (15): ActorComponentPair, component_velocity_discovers_one_common_two_epoch_member_with_moving_and_stationary_samples(), component_velocity_equal_semantic_members_remain_ambiguous(), component_velocity_follows_member_relocation_without_oracle_input(), component_velocity_omits_when_no_vector_agrees_with_temporal_displacement(), component_velocity_rejects_a_stale_actor_component_identity(), component_velocity_rejects_insufficient_or_unbounded_elapsed_time(), component_velocity_rejects_root_component_identity_change_between_epochs() (+7 more)

### Community 336 - "RuntimeTargetOutcomeRecord"
Cohesion: 0.24
Nodes (13): append_gnames_keyed_call(), blocked_target_outcomes(), build_target_outcome(), build_target_outcomes(), gnames_accessor(), gnames_consumer(), requested_runtime_ids(), Vec (+5 more)

### Community 337 - "capture_and_emit_with_decision"
Cohesion: 0.26
Nodes (12): capture_and_emit(), capture_and_emit_with_decision(), capture_interactive_sdk_baseline(), CaptureAndEmitResult, CapturePublication, CaptureTarget, incomplete_pattern_catalog_fails_before_output_or_process_attachment(), malformed_pattern_catalog_creates_no_capture_output_before_attachment() (+4 more)

### Community 338 - "ADR 0017: Select runtime discovery targets before reattachment"
Cohesion: 0.20
Nodes (10): ADR 0017: Select runtime discovery targets before reattachment, Alias and recipe authority, Consequences, Context, Decision, Detached selection boundary, Goal-oriented targets, Per-target outcomes and publication (+2 more)

### Community 339 - "Staged checklist"
Cohesion: 0.20
Nodes (10): Stage 0 — Freeze scope and authority, Stage 1 — Generate a complete version-sensitive inventory, Stage 2 — Refresh Reviewed Build-Pinned SDK Authority, Stage 3 — Refresh the semantic Pattern Catalog, Stage 4 — Revalidate non-AOB semantic envelopes, Stage 5 — Refresh presentation and selection inputs, Stage 6 — Refresh fixtures, tests, and evidence, Stage 7 — Run integrity gates (+2 more)

### Community 340 - "coordinate_eager_runtime_and_detached_selection"
Cohesion: 0.29
Nodes (7): A, E, coordinate_eager_runtime_and_detached_selection(), eager_coordinator_fake_proves_single_attachment_counts_order_and_detached_selection(), D, FnOnce, M

### Community 341 - "ADR 0013: Emit the SDK before runtime reattachment"
Cohesion: 0.29
Nodes (6): ADR 0013: Emit the SDK before runtime reattachment, Consequences, Context, Decision, Status, Supersedes

### Community 342 - "Phased implementation plan"
Cohesion: 0.29
Nodes (7): Phase 0 — Define and measure the guarantee, Phase 1 — Strengthen boundaries without changing discovery, Phase 2 — Complete dialect recipes, Phase 3 — Add sealed capture epochs, Phase 4 — Certify semantic validators and publication, Phase 5 — Decide the product default, Phased implementation plan

### Community 343 - "Bounded current-build discovery procedure"
Cohesion: 0.29
Nodes (7): Bounded current-build discovery procedure, Phase 0: lock the invocation, Phase 1: find the UObject name consumer from its use, Phase 2: discover Class and Outer independently, Phase 3: validate a joint UObject tuple without a complete walk, Phase 4: run adversarial negatives, Phase 5: decide the reflection ABI and its name path

### Community 344 - "Fingerprint stable code and bound runtime decrypt routines"
Cohesion: 0.33
Nodes (6): Consequences, Context, Decision, Fingerprint stable code and bound runtime decrypt routines, Rejected alternatives, Supersedes

### Community 345 - "First-milestone live acceptance procedure"
Cohesion: 0.40
Nodes (4): Failure handling, First-milestone live acceptance procedure, Preconditions, Procedure

### Community 346 - "First-milestone reflection and runtime acceptance boundary"
Cohesion: 0.40
Nodes (5): First-milestone reflection and runtime acceptance boundary, Purpose, Reflection ABI acceptance, Remaining live acceptance work, World and native actor-container acceptance

### Community 348 - "7. Legacy, test, fixture, and research-only values"
Cohesion: 0.50
Nodes (4): 7.1 Legacy engine/bootstrap definitions, 7.2 Pattern-catalog initialization seeds, 7.3 Frozen replay evidence and reference material, 7. Legacy, test, fixture, and research-only values

## Knowledge Gaps
- **1385 isolated node(s):** `block-dangerous-git.sh script`, `CapturePublication<'a>`, `LiveMemory<'a>`, `CapturedModuleDescription<'a>`, `Context hygiene` (+1380 more)
  These have ≤1 connection - possible missing edges or undocumented components.
- **12 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Work-memory lessons

**Preferred sources** — corroborated by past sessions; start here.
- `SelectionManifest` (14× useful, score=13.159915434)
- `GWorld` (10× useful, score=9.378646809)
- `runtime_offsets.rs` (9× useful, score=8.14747991) _(code changed — re-verify)_
- `reflection_layout.rs` (8× useful, score=7.144222306)
- `Runtime semantic authority for bootstrap and generated offsets` (8× useful, score=7.052448071)
- `SelectedOffsetLayout` (7× useful, score=6.618565753)
- `Cli` (7× useful, score=6.574961376)
- `LiveCapture` (7× useful, score=6.420383348) _(code changed — re-verify)_
- `offset_generator.rs` (7× useful, score=6.314608567)
- `ObjectSnapshot` (7× useful, score=6.312382758)

**Known dead ends** — questions that led nowhere; don't re-derive.
- "Compare every pasted 2607.1.2.3 offset with selected-offsets.rs and find support in the local SDK dump only." -> `GNames`, `GObjects`, `SdkSnapshot`

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `SdkSnapshot` connect `discover_actor_array_from_world` to `offset_generator.rs`, `sdk_dump.rs`, `pinned_sdk.rs`, `canonical_names.rs`, `BuildIdentity`, `TuiState`, `provenance`, `Bounded current-build discovery procedure`, `selected_publication.rs`, `tui.rs`, `String`, `sdk_runtime.rs`, `ObjectSnapshot`, `RuntimeDiscoveryTargetId`, `.rebuild_browser`, `CaptureRequest`, `.validate`, `Result`, `.into_records`, `Result`, `String`, `3. Production semantic route: Pattern Catalog AOBs`, `runtime_offsets.rs`, `SdkSnapshot`, `4. Runtime and non-AOB semantic discovery`, `ValidatedPatternCatalog`, `gworld.rs`, `Result`, `live_capture.rs`, `CoordinateKind`, `HexU32`, `runtime_publication.rs`, `.new`, `.new`, `WordDecoder32`, `SdkDeclarationIdentity`, `generate_artifacts_with_candidates`, `RuntimeTargetOutcomeRecord`, `capture_and_emit_with_decision`, `RuntimeRefreshId`, `EngineDefinition`, `Staged checklist`, `Result`?**
  _High betweenness centrality (0.080) - this node is a cross-community bridge._
- **Why does `TuiState` connect `TuiState` to `4. Runtime and non-AOB semantic discovery`, `SdkSnapshot`, `offset_generator.rs`, `RuntimeHandoff`, `discover_actor_array_from_world`, `Staged checklist`, `driver.rs`, `SdkDeclarationIdentity`, `tui.rs`, `live_capture.rs`, `Result`, `.new`, `Result`, `String`?**
  _High betweenness centrality (0.044) - this node is a cross-community bridge._
- **Why does `MemoryReader` connect `MemoryReader` to `bootstrap_discovery.rs`, `pinned_sdk.rs`, `ADR 0017: Select runtime discovery targets before reattachment`, `GNames`, `Bounded current-build discovery procedure`, `provenance`, `sdk_dump_replay.rs`, `sdk_runtime.rs`, `XeDecrypt`, `reflection_layout.rs`, `.into_records`, `bootstrap.rs`, `runtime_offsets.rs`, `SemanticAnchor`, `provenance`, `HexU32`, `.new`, `Result`, `Vec`, `game_version.rs`, `memory.rs`, `Vec`, `MemoryTuning`, `DecodedPropertyOffsetProgram`, `MemoryReadResult`?**
  _High betweenness centrality (0.026) - this node is a cross-community bridge._
- **What connects `block-dangerous-git.sh script`, `CapturePublication<'a>`, `LiveMemory<'a>` to the rest of the system?**
  _1385 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `SdkDeclarationBrowser` be split into smaller, more focused modules?**
  _Cohesion score 0.1475609756097561 - nodes in this community are weakly interconnected._
- **Should `bootstrap_discovery.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.0728937728937729 - nodes in this community are weakly interconnected._
- **Should `pattern_catalog.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06354060482500849 - nodes in this community are weakly interconnected._