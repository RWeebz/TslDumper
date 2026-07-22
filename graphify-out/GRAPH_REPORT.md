# Graph Report - E:\E-Xenon\test-external\Dumper  (2026-07-23)

## Corpus Check
- 37 files · ~84,582 words
- Verdict: corpus is large enough that graph structure adds value.

## Summary
- 1223 nodes · 3856 edges · 31 communities (28 shown, 3 thin omitted)
- Extraction: 100% EXTRACTED · 0% INFERRED · 0% AMBIGUOUS · INFERRED: 1 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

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
- GObjects Registry Walking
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
- Schema Validation
- Pipeline Progress
- Artifact Output
- GWorld Discovery
- GNames Replay
- Formatting Helpers
- Issue Tracking
- Triage Label Vocabulary
- Fail-Closed Results

## God Nodes (most connected - your core abstractions)
1. `MemoryReader` - 71 edges
2. `PointerDecrypt` - 70 edges
3. `SdkSnapshot` - 50 edges
4. `TuiState` - 40 edges
5. `ObjectSnapshot` - 38 edges
6. `GNames` - 37 edges
7. `CapturedModule` - 36 edges
8. `Ue4Layout` - 34 edges
9. `RuntimeDiscoveryRecord` - 34 edges
10. `DriverError` - 29 edges

## Surprising Connections (you probably didn't know these)
- `ExecutableSection` --references--> `current_locator_sections()`  [EXTRACTED]
  bootstrap.rs → gnames_replay.rs
- `WritableSection` --references--> `capture_single_pass()`  [EXTRACTED]
  bootstrap.rs → sdk_runtime.rs
- `CapturedModule` --references--> `frozen_fixture()`  [EXTRACTED]
  bootstrap.rs → gnames_replay.rs
- `CapturedModule` --references--> `replay_gnames()`  [EXTRACTED]
  bootstrap.rs → gnames_replay.rs
- `CapturedModule` --references--> `discover()`  [EXTRACTED]
  bootstrap.rs → gworld.rs

## Import Cycles
- None detected.

## Communities (31 total, 3 thin omitted)

### Community 0 - "Actor Array Discovery"
Cohesion: 0.05
Nodes (133): ObjectSnapshot, HashMap, actor_array_discovers_encrypted_data_with_raw_actor_elements(), actor_array_discovers_raw_data_with_encrypted_actor_elements(), actor_array_discovers_the_unique_bounded_tarray_of_captured_actor_instances(), actor_array_discovery_follows_member_relocation_without_an_oracle_input(), actor_array_keeps_duplicate_semantic_arrays_ambiguous_even_when_they_share_storage(), actor_array_omits_a_value_when_no_candidate_has_actor_semantics() (+125 more)

### Community 1 - "Bootstrap Discovery"
Cohesion: 0.07
Nodes (84): CapturedModule, canonical_user_address(), complete_bootstrap_after_gnames(), CountTransform, decode_count(), decode_plain_gnames_heap_pointer(), decode_pointer_with_key(), decoded_keyed_call_data_flow_yields_its_runtime_key_argument() (+76 more)

### Community 2 - "Process Memory Transport"
Cohesion: 0.05
Nodes (49): HANDLE, AttachedProcess, batch_ranges(), capture_ranges_deduplicates_equal_live_reads(), CapturedRanges, CapturedRead, configure_compute_workers(), CountingMemory (+41 more)

### Community 3 - "Offset Generation"
Cohesion: 0.09
Nodes (63): actor_array_path_generates_separate_pointer_and_array_components(), add_bootstrap_constants(), add_runtime_constant(), aggregate(), catalog_and_rust_have_exact_name_value_bijection_and_fixed_labels(), classify_manifest(), discovery_status(), duplicate_exact_declarations_are_ambiguous_even_when_numbers_match() (+55 more)

### Community 4 - "Driver Memory Operations"
Cohesion: 0.08
Nodes (50): Box, command_name(), command_scoped_read_memory_v2_uses_a_fresh_connection_and_returns_classified_result(), complete_page_walk_round_trip_covers_resident_4k_2m_and_1g_mappings(), concurrent_page_table_change_retry_count_and_failing_level_are_preserved(), decoded(), deterministic_demand_zero_page_captures_all_non_resident_evidence(), deterministic_resident_4k_page_walk_captures_all_paging_evidence() (+42 more)

### Community 5 - "C++ SDK Emission"
Cohesion: 0.08
Nodes (50): aggregate_order_places_local_dependencies_before_consumers(), cpp_enum_name(), cpp_identifiers(), cpp_type_name(), decode_address_selected_property_offset(), decode_optional_pointer_with(), emit_snapshot(), encrypted_object_cpp_type() (+42 more)

### Community 6 - "SDK Dump Replay"
Cohesion: 0.09
Nodes (46): AtomicBool, JoinHandle, capture_and_emit_from_module(), capture_and_emit_replay(), command_scoped_driver_sdk_dump_replay(), compact_driver_fixture(), current_build_fixture(), current_build_module() (+38 more)

### Community 7 - "Terminal User Interface"
Cohesion: 0.11
Nodes (32): CrosstermBackend, Frame, KeyCode, Rect, SdkSelector, Stdout, Terminal, AliasAction (+24 more)

### Community 8 - "Decryption Support"
Cohesion: 0.12
Nodes (23): AtomicU64, c_void, capture_keyed_shellcode(), DefaultXeDecryptAbi, DefaultXeDecryptFn, is_canonical_user_address(), keyed_default_storage_uses_the_keyed_call_abi(), keyed_stub_preserves_the_rdx_to_rcx_shuffle() (+15 more)

### Community 9 - "Pattern Bootstrap Scanning"
Cohesion: 0.13
Nodes (30): accepts_single_and_double_question_mark_wildcards_identically(), AobPattern, capture_executable_sections(), current_build_fixture_resolves_all_three_embedded_locators(), decode_pattern_candidates(), decode_rip_relative_target(), decoded_catalog_deduplicates_sites_by_complete_candidate(), decoded_catalog_keeps_distinct_key_immediates_ambiguous() (+22 more)

### Community 10 - "GObjects Registry Walking"
Cohesion: 0.10
Nodes (31): Default, Ue4Layout, bounded_item_probe_requires_a_complete_item_member(), complete_gobjects_walk_accounts_for_every_slot_without_retrying(), CountingFailureMemory, current_build_fname_ciphers_keep_primary_and_secondary_index_pairing(), DecodedFName, GObjects (+23 more)

### Community 11 - "Engine Runtime Discovery"
Cohesion: 0.12
Nodes (21): BitMix32, BitMix64, current_engine(), current_fuobject_item_reads_live_pointer_at_offset_zero(), current_reflection_layout_matches_live_ue427_records(), current_secondary_name_index_uses_updated_low_word_recipe(), current_uobject_fname_uses_high_word_for_name_index(), GNamesDefinition (+13 more)

### Community 12 - "GNames Registry Discovery"
Cohesion: 0.10
Nodes (33): complete_walk_accounts_for_every_reported_name_id(), current_build_definition_decodes_the_verified_root_metadata_and_entry_header(), CurrentBuildDecrypt, decompose_index(), empty_name_walk_entry(), GNames, GNamesDereferenceEvidence, GNamesInitializationEvidence (+25 more)

### Community 13 - "SDK Runtime Capture"
Cohesion: 0.11
Nodes (35): ResolvedBootstrap, capture(), capture_single_pass(), complete_gnames_stage(), complete_gobjects_stage(), complete_reflection_layout_stage(), CompletedGNamesStage, CompletedGObjectsStage (+27 more)

### Community 14 - "Command Line Interface"
Cohesion: 0.11
Nodes (28): capture_and_emit(), Cli, Commands, initialize_tracing(), interactive_terminal(), lexical_normalize(), LiveArgs, main() (+20 more)

### Community 15 - "Bootstrap Evidence Models"
Cohesion: 0.10
Nodes (16): DecryptEvidence, GNamesEvidence, GObjectsEvidence, ReflectionLayoutEvidence, BootstrapDiscoveryRecord, CaptureId, DiscoveryKind, GObjectsValue (+8 more)

### Community 16 - "Capture Aggregation"
Cohesion: 0.16
Nodes (26): property(), property(), AggregateIdentity, BoundaryKind, CapturedRegistries, CaptureInput, CaptureResult, current_schema_round_trips_identity_evidence_and_zero_member_offset() (+18 more)

### Community 17 - "Runtime Provenance"
Cohesion: 0.18
Nodes (21): automatic_bootstrap_provenance(), GeneratedProvenance, runtime_dependency(), RuntimeDiscoveryOutcome, BootstrapDiscoveryId, CandidateAccounting, DecryptValue, DiscoveryDependency (+13 more)

### Community 18 - "Runtime Offset Encoding"
Cohesion: 0.14
Nodes (11): PropertyOffsetEncoding, crate::engine::BitMix32, crate::engine::BitMix64, property(), ReflectionLayoutValue, From, Self, uobject_evidence_round_trips_word_and_pointer_decoders() (+3 more)

### Community 19 - "Game Version Detection"
Cohesion: 0.23
Nodes (16): detect_from_memory(), detects_current_live_tslgame_version_through_driver(), extend_version_scan(), find_rdata_section(), find_version_markers(), is_version_char(), parse_version_at(), read_u16() (+8 more)

### Community 20 - "PE Image Dumping"
Cohesion: 0.24
Nodes (11): parse_sections(), PeDumper, PeDumper<'a, M>, read_u16(), read_u32(), M, Path, Result (+3 more)

### Community 21 - "Architecture Decisions"
Cohesion: 0.14
Nodes (26): ADR 0001: Interactive Offset Onboarding via sig-review, ADR 0002: SDK Dump via sdk-dump, ADR 0003: SDK Model Authority for Reflected Offsets, ADR 0004: C++ SDK as the Primary Automatic Output, ADR 0005: Self-derived Build Profiles and Offset Workbench, ADR 0006: Process Memory and Exhaustive Parallel Walks, ADR 0007: Single-pass Profile-driven SDK Dump, ADR 0008: TslDumper-mirrored SDK Dump and SDK Offset Generator (+18 more)

### Community 22 - "Schema Validation"
Cohesion: 0.17
Nodes (15): actor_array_path_keeps_the_pointer_boundary_typed(), closed_models_reject_unknown_fields(), false_boolean_and_zero_layout_members_are_preserved(), fixture(), later_walk_success_cannot_retroactively_authorize_gnames_bootstrap(), malformed_duplicate_identities_and_unsupported_schema_are_rejected(), missing_and_ambiguous_outcomes_enforce_exactly_one_semantics(), pre_gnames_bootstrap_accepts_only_the_two_prior_stages() (+7 more)

### Community 23 - "Pipeline Progress"
Cohesion: 0.16
Nodes (13): Duration, Instant, completed_counter_is_one_hundred_but_has_no_implicit_outcome(), incomplete_progress_never_rounds_to_one_hundred_percent(), PipelineStage, progress_report(), ProgressReport, Display (+5 more)

### Community 24 - "Artifact Output"
Cohesion: 0.23
Nodes (11): Artifacts, atomic_write(), replace_file(), RequestedOutputs, Path, PathBuf, Result, schema_five_load_requires_a_pointer_decoder_recapture() (+3 more)

### Community 25 - "GWorld Discovery"
Cohesion: 0.18
Nodes (15): WritableSection, decoded_world(), discover(), duplicate_pattern_sites_for_one_storage_do_not_create_ambiguity(), GWorldDiscovery, IdentityDecrypt, materialized_store_pattern(), object() (+7 more)

### Community 26 - "GNames Replay"
Cohesion: 0.21
Nodes (16): ResolvedLocator, EngineDefinition, current_build_semantic_replay_rejects_the_diagnosed_scalar_and_accepts_the_root(), current_locator_sections(), frozen_fixture(), frozen_xe_shellcode(), GNamesReplayReport, intentionally_wrong_chunk_size_is_rejected_by_the_same_replay() (+8 more)

### Community 27 - "Formatting Helpers"
Cohesion: 0.40
Nodes (4): step(), AggregateKind, Display, Formatter

## Knowledge Gaps
- **7 isolated node(s):** `LiveMemory<'a>`, `DecryptValue`, `GNamesValue`, `ADR 0012: Schema 6 Persists Complete UObject and Reflection Recipes`, `Local Issue Tracker Workflow` (+2 more)
  These have ≤1 connection - possible missing edges or undocumented components.
- **3 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `MemoryReader` connect `Bootstrap Discovery` to `Actor Array Discovery`, `Process Memory Transport`, `SDK Dump Replay`, `Decryption Support`, `Pattern Bootstrap Scanning`, `GObjects Registry Walking`, `GNames Registry Discovery`, `SDK Runtime Capture`, `Game Version Detection`?**
  _High betweenness centrality (0.182) - this node is a cross-community bridge._
- **Why does `PointerDecrypt` connect `Bootstrap Discovery` to `Actor Array Discovery`, `C++ SDK Emission`, `Decryption Support`, `GObjects Registry Walking`, `GNames Registry Discovery`, `SDK Runtime Capture`, `GWorld Discovery`?**
  _High betweenness centrality (0.113) - this node is a cross-community bridge._
- **Why does `SdkSnapshot` connect `Capture Aggregation` to `Actor Array Discovery`, `Offset Generation`, `C++ SDK Emission`, `Terminal User Interface`, `Command Line Interface`, `Bootstrap Evidence Models`, `Runtime Provenance`, `Runtime Offset Encoding`, `Schema Validation`, `Artifact Output`?**
  _High betweenness centrality (0.087) - this node is a cross-community bridge._
- **What connects `LiveMemory<'a>`, `DecryptValue`, `GNamesValue` to the rest of the system?**
  _7 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `Actor Array Discovery` be split into smaller, more focused modules?**
  _Cohesion score 0.05149023638232271 - nodes in this community are weakly interconnected._
- **Should `Bootstrap Discovery` be split into smaller, more focused modules?**
  _Cohesion score 0.07292929292929293 - nodes in this community are weakly interconnected._
- **Should `Process Memory Transport` be split into smaller, more focused modules?**
  _Cohesion score 0.05303392259913999 - nodes in this community are weakly interconnected._