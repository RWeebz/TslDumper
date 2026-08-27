mod bootstrap;
mod bootstrap_discovery;
mod canonical_names;
mod capture_profile;
mod decrypt;
mod driver;
mod engine;
mod game_version;
mod generated_format;
#[cfg(test)]
mod gnames_replay;
mod gworld;
mod live_capture;
mod loot_item_evidence;
mod managed_publication;
mod memory;
mod names;
mod objects;
#[allow(dead_code)]
// Legacy rendering remains regression-tested for explicit rejection.
mod offset_generator;
mod pattern_catalog;
mod pe_dumper;
mod pinned_sdk;
mod pipeline_debug;
mod reflection_layout;
mod runtime_catalog_refresh;
#[allow(dead_code)] // Retained out-of-scope component detectors remain replay-tested.
mod runtime_offsets;
mod runtime_publication;
mod runtime_selection;
mod sdk_browser;
mod sdk_dump;
#[cfg(test)]
mod sdk_dump_replay;
mod sdk_query;
mod sdk_runtime;
mod sdk_snapshot;
mod sdk_traversal;
mod selected_layout;
mod selected_publication;
mod sha256;
mod tui;

use anyhow::Context;
use clap::{Args, Parser, Subcommand};
use memory::{AttachedProcess, MemoryTransport, MemoryTuning};
use pe_dumper::PeDumper;
use sdk_browser::{DeclarationKind, KindScope};
use sdk_snapshot::{RequestedOutputs, SdkLoadStage, SdkSnapshot};
use std::io::{IsTerminal, Read, Write};
use std::path::{Component, Path, PathBuf};
use tracing_subscriber::prelude::*;

const DEFAULT_SELECTIONS: &str = "offset-selections.yaml";
const DEFAULT_PE_DUMP: &str = "output/TslGame_dump.exe";
const DEFAULT_RUNTIME_SAMPLE_LIMIT: usize = 4_096;
const DEFAULT_RUNTIME_INTERVAL_MS: u64 = 50;
const TSLGAME_MODULE_NAME: &str = "TslGame.exe";

#[derive(Parser, Debug)]
#[command(
    name = "dumper",
    about = "Current-build TslGame SDK dumper and Offset Generator",
    disable_help_subcommand = true
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Generate the exact-build pinned SDK/index/dumps, or opt into semantic discovery
    Run(LiveArgs),
    /// Generate the SDK, optionally including a machine-readable index
    #[command(name = "sdk-dump")]
    SdkDump(SdkDumpArgs),
    /// Reconstruct the current live module as a Ghidra-loadable PE image
    #[command(name = "pe-dump")]
    PeDump(PeDumpArgs),
    /// Initialize or inspect the closed Pattern Catalog input
    #[command(name = "pattern-catalog")]
    PatternCatalog(PatternCatalogArgs),
    /// Browse schema-19 semantic or pinned SDK indexes and curate allowed offsets
    #[command(name = "offset-generator")]
    OffsetGenerator(OffsetGeneratorArgs),
    /// Query and traverse an SDK index noninteractively with stable JSON output
    #[command(name = "sdk-query")]
    SdkQuery(SdkQueryArgs),
}

#[derive(Args, Debug, Clone)]
struct CaptureArgs {
    /// Live-memory transport
    #[arg(long, value_enum, default_value_t = MemoryTransport::Process)]
    memory_transport: MemoryTransport,
    /// Kernel driver TCP address, used only with driver transport
    #[arg(long, default_value = "127.0.0.1:9095")]
    driver: String,
    /// Target process name
    #[arg(long, default_value = "TslGame.exe")]
    process: String,
    /// SDK output directory
    #[arg(long, default_value = "output")]
    output: PathBuf,
    /// Also reconstruct TslGame_dump.exe in the output directory
    #[arg(long)]
    dump_pe: bool,
    /// Omit non-executable writable data sections from semantic module capture
    #[arg(long)]
    skip_data_sections: bool,
    /// Semantic mode: maximum identities used by each bounded runtime detector
    #[arg(long)]
    runtime_sample_limit: Option<usize>,
    /// Semantic mode: delay between temporal runtime samples in milliseconds
    #[arg(long)]
    runtime_interval_ms: Option<u64>,
}

impl CaptureArgs {
    fn section_capture_policy(&self) -> bootstrap::SectionCapturePolicy {
        if self.skip_data_sections {
            bootstrap::SectionCapturePolicy::SkipDataSections
        } else {
            bootstrap::SectionCapturePolicy::Strict
        }
    }
}

#[derive(Args, Debug, Clone)]
struct LiveArgs {
    #[command(flatten)]
    capture: CaptureArgs,
    /// Run the research-oriented current-invocation semantic discovery pipeline
    #[arg(long)]
    semantic_discovery: bool,
    /// Semantic mode: closed, validated current-invocation Pattern Catalog
    #[arg(long)]
    pattern_catalog: Option<PathBuf>,
    /// Semantic mode: rolling YAML offset selection manifest
    #[arg(long)]
    selections: Option<PathBuf>,
    /// Semantic mode: generate after capture without opening the TUI
    #[arg(long)]
    generate: bool,
    /// Semantic generation: include per-candidate and ephemeral details in the Discovery Report
    #[arg(long)]
    debug_discovery: bool,
    /// Semantic generation: replace only Dumper-managed artifacts in a non-empty output directory
    #[arg(long)]
    force_output: bool,
}

#[derive(Args, Debug, Clone)]
struct SdkDumpArgs {
    #[command(flatten)]
    capture: CaptureArgs,
    /// Closed, validated current-invocation Pattern Catalog
    #[arg(long)]
    pattern_catalog: PathBuf,
    /// Machine-readable SDK index path (defaults to <output>/sdk-index.json)
    #[arg(long)]
    sdk_index: Option<PathBuf>,
}

#[derive(Args, Debug, Clone)]
struct PeDumpArgs {
    /// Live-memory transport
    #[arg(long, value_enum, default_value_t = MemoryTransport::Process)]
    memory_transport: MemoryTransport,
    /// Kernel driver TCP address, used only with driver transport
    #[arg(long, default_value = "127.0.0.1:9095")]
    driver: String,
    /// Target process name
    #[arg(long, default_value = "TslGame.exe")]
    process: String,
    /// Reconstructed PE output path
    #[arg(long, default_value = DEFAULT_PE_DUMP)]
    output: PathBuf,
}

#[derive(Args, Debug, Clone)]
struct PatternCatalogArgs {
    #[command(subcommand)]
    command: PatternCatalogCommand,
}

#[derive(Subcommand, Debug, Clone)]
enum PatternCatalogCommand {
    /// Create a no-overwrite review draft from repository research
    Init(PatternCatalogInitArgs),
}

#[derive(Args, Debug, Clone)]
struct PatternCatalogInitArgs {
    /// Review-draft output path
    #[arg(long, default_value = "pattern-catalog.yaml")]
    output: PathBuf,
    /// Attach read-only and verify the seeded AOBs against the current module before writing
    #[arg(long)]
    probe: bool,
    /// Live-memory transport used only with --probe
    #[arg(long, value_enum, default_value_t = MemoryTransport::Process)]
    memory_transport: MemoryTransport,
    /// Kernel driver TCP address, used only with --probe and driver transport
    #[arg(long, default_value = "127.0.0.1:9095")]
    driver: String,
    /// Target process name used only with --probe
    #[arg(long, default_value = "TslGame.exe")]
    process: String,
}

#[derive(Args, Debug, Clone)]
struct OffsetGeneratorArgs {
    /// Existing schema-19 SDK index (pinned indexes require a sibling canonical overlay)
    #[arg(long, default_value = "output/sdk-index.json")]
    index: PathBuf,
    /// Rolling YAML offset selection manifest
    #[arg(long, default_value = DEFAULT_SELECTIONS)]
    selections: PathBuf,
    /// Generated standalone Rust constants file
    #[arg(long, default_value = "output/selected-offsets.rs")]
    output: PathBuf,
    /// Generate immediately from selectors supported by the index authority
    #[arg(long)]
    generate: bool,
    /// Declaration kind visible at startup; repeat to select a union
    #[arg(long, value_enum, conflicts_with = "generate")]
    kind: Vec<DeclarationKind>,
}

#[derive(Args, Debug, Clone)]
struct SdkQueryArgs {
    /// Existing verified SDK index (pinned indexes require a sibling canonical overlay)
    #[arg(long, default_value = "output/sdk-index.json")]
    index: PathBuf,
    /// Output renderer; JSON is the stable contract
    #[arg(long, value_enum, default_value_t = SdkQueryFormat::Json)]
    format: SdkQueryFormat,
    #[command(subcommand)]
    command: SdkQueryCommand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum SdkQueryFormat {
    Json,
    Text,
}

#[derive(Subcommand, Debug, Clone)]
enum SdkQueryCommand {
    /// Search exact direct SDK declarations using the TUI's field semantics
    Search(SdkQuerySearchArgs),
    /// Compose an inline-struct property path and report every exact step
    Traverse(SdkQueryTraverseArgs),
}

#[derive(Args, Debug, Clone)]
struct SdkQuerySearchArgs {
    /// Plain or fielded query, e.g. owner:PlayerCameraManager property:6335449dc4
    #[arg(long)]
    query: String,
    /// Declaration kind included in the result set; repeat to select a union
    #[arg(long, value_enum)]
    kind: Vec<DeclarationKind>,
    /// Zero-based result offset
    #[arg(long, default_value_t = 0)]
    offset: usize,
    /// Maximum returned declarations
    #[arg(long, default_value_t = 50)]
    limit: usize,
}

#[derive(Args, Debug, Clone)]
struct SdkQueryTraverseArgs {
    /// Convenience path: PACKAGE::OWNER::PROPERTY[::PROPERTY...]
    #[arg(long, conflicts_with = "request")]
    path: Option<String>,
    /// Exact JSON identity request; use '-' to read stdin
    #[arg(long, conflicts_with = "path")]
    request: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RunRoute {
    BuildPinned,
    SemanticDiscovery,
}

fn select_run_route(args: &LiveArgs) -> anyhow::Result<RunRoute> {
    if args.semantic_discovery {
        if args.pattern_catalog.is_none() {
            anyhow::bail!(
                "run --semantic-discovery requires --pattern-catalog <PATH> before attachment"
            );
        }
        return Ok(RunRoute::SemanticDiscovery);
    }

    let incompatible = [
        args.pattern_catalog.as_ref().map(|_| "--pattern-catalog"),
        args.capture
            .runtime_sample_limit
            .map(|_| "--runtime-sample-limit"),
        args.capture
            .runtime_interval_ms
            .map(|_| "--runtime-interval-ms"),
        args.capture
            .skip_data_sections
            .then_some("--skip-data-sections"),
        args.selections.as_ref().map(|_| "--selections"),
        args.generate.then_some("--generate"),
        args.debug_discovery.then_some("--debug-discovery"),
        args.force_output.then_some("--force-output"),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    if !incompatible.is_empty() {
        anyhow::bail!(
            "build-pinned run does not accept {}. Use --semantic-discovery only when the research pipeline is intended",
            incompatible.join(", ")
        );
    }
    Ok(RunRoute::BuildPinned)
}

fn main() -> anyhow::Result<()> {
    initialize_tracing();
    let cli = Cli::parse_from(normalized_args(std::env::args_os()));
    match cli.command {
        Commands::Run(args) => run_full(args),
        Commands::SdkDump(args) => run_sdk_dump(args),
        Commands::PeDump(args) => run_pe_dump(args),
        Commands::PatternCatalog(args) => run_pattern_catalog(args),
        Commands::OffsetGenerator(args) => run_offset_generator(args),
        Commands::SdkQuery(args) => run_sdk_query(args),
    }
}

fn normalized_args<I, T>(args: I) -> Vec<std::ffi::OsString>
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString>,
{
    let mut args = args.into_iter().map(Into::into).collect::<Vec<_>>();
    let first = args.get(1).and_then(|value| value.to_str());
    let explicit_command = matches!(
        first,
        Some("run" | "sdk-dump" | "pe-dump" | "pattern-catalog" | "offset-generator" | "sdk-query")
    );
    let top_level_control = matches!(first, Some("-h" | "--help" | "-V" | "--version"));
    if args.len() == 1 || (!explicit_command && !top_level_control) {
        args.insert(1, "run".into());
    }
    args
}

fn initialize_tracing() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer().with_ansi(std::io::stderr().is_terminal()))
        .try_init();
}

fn run_sdk_dump(args: SdkDumpArgs) -> anyhow::Result<()> {
    let output = workspace_write_path(&args.capture.output)?;
    let index = workspace_write_path(
        &args
            .sdk_index
            .unwrap_or_else(|| output.join("sdk-index.json")),
    )?;
    capture_and_emit(
        &args.capture,
        &args.pattern_catalog,
        &output,
        &index,
        CaptureTarget::ProcessName,
        CapturePublication::Direct,
    )?;
    Ok(())
}

fn run_pe_dump(args: PeDumpArgs) -> anyhow::Result<()> {
    let output = workspace_write_path(&args.output)?;
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("create PE dump directory {}", parent.display()))?;
    }

    let tuning = MemoryTuning::default();
    let attached =
        AttachedProcess::attach(args.memory_transport, &args.process, &args.driver, tuning)?;
    PeDumper::new(&attached.memory, attached.module_base)
        .dump_to_file(&output)
        .with_context(|| format!("write reconstructed PE dump {}", output.display()))?;
    tracing::info!(path = %output.display(), "Live PE dump completed");
    Ok(())
}

fn run_pattern_catalog(args: PatternCatalogArgs) -> anyhow::Result<()> {
    match args.command {
        PatternCatalogCommand::Init(args) => run_pattern_catalog_init(args),
    }
}

fn run_pattern_catalog_init(args: PatternCatalogInitArgs) -> anyhow::Result<()> {
    let output = workspace_write_path(&args.output)?;
    if output.exists() {
        anyhow::bail!(
            "Pattern Catalog {} already exists; init never overwrites operator-reviewed work",
            output.display()
        );
    }

    let draft = pattern_catalog::ResearchCatalogDraft::from_repository_research()?;
    if args.probe {
        let tuning = MemoryTuning::default();
        let attached =
            AttachedProcess::attach(args.memory_transport, &args.process, &args.driver, tuning)
                .context("attach read-only Pattern Catalog research probe")?;
        let module = bootstrap::capture_executable_sections(&attached.memory, attached.module_base)
            .context("capture executable sections for Pattern Catalog research probe")?;
        let decoded = draft
            .catalog()
            .decode_all(&module)
            .context("probe every research-seeded Pattern Catalog entry")?;
        tracing::info!(identity = %module.identity, "Pattern Catalog research probe captured module");
        for entry in decoded.entries() {
            tracing::info!(
                pattern_id = %entry.id,
                target = entry.target.as_str(),
                raw_matches = entry.decoded.raw_site_count,
                decoded_candidates = entry.decoded.decoded_candidate_count,
                "Pattern Catalog research probe accounting"
            );
        }
        decoded.require_every_entry_decoded()?;
    }

    draft.write_new(&output)?;
    let missing = draft
        .missing_capture_targets()
        .into_iter()
        .map(pattern_catalog::PatternTargetKind::as_str)
        .collect::<Vec<_>>();
    tracing::warn!(
        path = %output.display(),
        missing_target_families = %missing.join(","),
        "Initialized a research-seeded Pattern Catalog review draft; capture remains fail-closed until every missing family has a reviewed entry"
    );
    Ok(())
}

fn run_full(args: LiveArgs) -> anyhow::Result<()> {
    match select_run_route(&args)? {
        RunRoute::BuildPinned => run_build_pinned(args),
        RunRoute::SemanticDiscovery => run_semantic_full(args),
    }
}

fn run_build_pinned(args: LiveArgs) -> anyhow::Result<()> {
    let output = workspace_write_path(&args.capture.output)?;
    let tuning = MemoryTuning::default();
    tuning.validate()?;
    memory::configure_compute_workers(tuning.compute_workers)?;
    let attached = AttachedProcess::attach(
        args.capture.memory_transport,
        &args.capture.process,
        &args.capture.driver,
        tuning,
    )
    .context("attach the build-pinned SDK capture phase")?;
    let pe_image = PeDumper::new(&attached.memory, attached.module_base)
        .capture_image()
        .context("capture the reconstructed image for pinned code identity verification")?;
    let captured_module = bootstrap::captured_module_from_image(&pe_image)
        .context("parse the identity-gated pinned module image")?;
    let description = pinned_sdk::CapturedModuleDescription::from_module(&captured_module)
        .context("fingerprint the reviewed pinned .text section")?;
    let result = pinned_sdk::capture_live(
        &attached.memory,
        attached.module_base,
        description,
        attached.tuning,
    )
    .context(
        "build-pinned SDK capture failed closed; no prior artifacts were replaced. The definition may need maintenance; semantic discovery is available only through `run --semantic-discovery --pattern-catalog <PATH>`",
    )?;
    pinned_sdk::publish(
        &result,
        &output,
        args.capture.dump_pe.then_some(pe_image.as_slice()),
    )
    .context("publish the complete build-pinned SDK artifact set")?;
    tracing::info!(
        pid = attached.pid,
        output = %output.display(),
        names_reported = result.summary.names_reported,
        names_accepted = result.summary.names_accepted,
        objects_reported = result.summary.objects_reported,
        objects_accepted = result.summary.objects_accepted,
        object_sanity_samples = result.summary.object_sanity_samples,
        aggregate_sanity_samples = result.summary.aggregate_sanity_samples,
        property_sanity_samples = result.summary.property_sanity_samples,
        reflection_omissions = result.summary.reflection_omissions,
        gnames_walks = result.summary.gnames_walks,
        gobjects_walks = result.summary.gobjects_walks,
        "Build-pinned SDK capture and transactional publication completed"
    );
    Ok(())
}

fn run_semantic_full(args: LiveArgs) -> anyhow::Result<()> {
    validate_semantic_target_module(&args.capture.process)?;
    let output = workspace_write_path(&args.capture.output)?;
    if args.generate {
        validate_full_output_destination(&output, args.force_output)?;
        if args.selections.is_some() {
            anyhow::bail!(
                "the fixed semantic publication pipeline does not consume --selections; use the separate offset-generator/TUI workflow for additional reflected fields"
            );
        }
    } else if args.force_output {
        anyhow::bail!("--force-output requires --generate");
    } else if args.debug_discovery && !interactive_terminal() {
        anyhow::bail!(
            "--debug-discovery without --generate requires an interactive semantic terminal"
        );
    }
    let pattern_catalog = args
        .pattern_catalog
        .as_deref()
        .expect("semantic route validation requires the Pattern Catalog");
    if args.generate {
        let staging = managed_publication::StagingDirectory::create(&output)?;
        let stage = staging.path();
        let stage_index = workspace_write_path(&stage.join("sdk-index.json"))?;
        let capture = capture_and_emit(
            &args.capture,
            pattern_catalog,
            stage,
            &stage_index,
            CaptureTarget::UnrealWindow,
            CapturePublication::Staged {
                destination: &output,
            },
        )?;
        let generated = runtime_publication::generate_artifacts_with_candidates(
            &capture.snapshot,
            stage,
            args.debug_discovery,
            &capture.debug_candidates,
        );
        let (rust_path, provenance_path, report_path) = match generated {
            Ok(paths) => {
                managed_publication::promote_runtime_complete(stage, &output)
                    .context("promote the complete runtime index and authoritative catalog")?;
                paths
            }
            Err(error) => {
                if stage.join("offsets-discovery-report.json").is_file() {
                    managed_publication::promote_runtime_incomplete(stage, &output).context(
                        "publish the completed runtime index and diagnostic report without an incomplete authoritative pair",
                    )?;
                }
                return Err(error);
            }
        };
        tracing::info!(
            path = %output.join(rust_path.file_name().expect("generated Rust filename")).display(),
            provenance = %output.join(provenance_path.file_name().expect("provenance filename")).display(),
            report = %output.join(report_path.file_name().expect("report filename")).display(),
            "Published the fixed Core Offset Catalog and optional Runtime Enrichment"
        );
        return Ok(());
    }
    run_selected_semantic_workflow(&args, pattern_catalog, &output)
}

fn run_selected_semantic_workflow(
    args: &LiveArgs,
    pattern_catalog: &Path,
    output: &Path,
) -> anyhow::Result<()> {
    let index_path = workspace_write_path(&output.join("sdk-index.json"))?;
    let selected_rust_path = workspace_write_path(&output.join("selected-offsets.rs"))?;
    let selections_path = workspace_write_path(
        args.selections
            .as_deref()
            .unwrap_or_else(|| Path::new(DEFAULT_SELECTIONS)),
    )?;
    if interactive_terminal() {
        let mut recapture_attempt = 0_u32;
        loop {
            tracing::info!(
                stage = "Locating TslGame",
                recapture_attempt,
                "Starting SDK-first interactive semantic capture"
            );
            let session = capture_interactive_sdk_baseline(
                &args.capture,
                pattern_catalog,
                output,
                &index_path,
                args.debug_discovery,
            )?;
            tracing::info!(
                sdk_packages = session.snapshot.packages.len(),
                names_accepted = session.summary.names_accepted,
                objects_accepted = session.summary.objects_accepted,
                index = %index_path.display(),
                "SDK baseline is durable and detached; opening Runtime Publication Selection"
            );
            let manifest = offset_generator::load_or_new_manifest(&selections_path)
                .context("load the Runtime Publication Selection manifest")?;
            match tui::run_runtime_selection_with_refresh(
                session.snapshot,
                manifest,
                selections_path.clone(),
                index_path.clone(),
                selected_rust_path.clone(),
                session.refresh_capability,
            )? {
                tui::RuntimeSelectionAction::Recapture => {
                    recapture_attempt = recapture_attempt.saturating_add(1);
                    tracing::info!(
                        stage = "Detached",
                        recapture_attempt,
                        "Complete SDK recapture requested from detached review"
                    );
                }
                tui::RuntimeSelectionAction::SaveOnly(_)
                | tui::RuntimeSelectionAction::SaveAndPublish(_) => return Ok(()),
            }
        }
    }

    let manifest_existed = selections_path.is_file();
    let capture = capture_until_review_complete(|recapture_attempt| {
        tracing::info!(
            stage = "Locating TslGame",
            recapture_attempt,
            "Starting live capture before detached publication review"
        );
        capture_and_emit_with_decision(
            &args.capture,
            pattern_catalog,
            output,
            &index_path,
            CaptureTarget::UnrealWindow,
            CapturePublication::Direct,
            capture_profile::CaptureRequest::eager_runtime(),
            |snapshot| {
                if !interactive_terminal() {
                    if !manifest_existed {
                        anyhow::bail!(
                            "Runtime Publication Selection requires a terminal or an existing schema-12 manifest; the enriched SDK index was preserved. Resume with: dumper run --semantic-discovery --pattern-catalog \"{}\" --selections \"{}\" --output \"{}\"",
                            pattern_catalog.display(),
                            selections_path.display(),
                            output.display()
                        );
                    }
                    let manifest = offset_generator::load_or_new_manifest(&selections_path)
                        .context(
                            "load the reviewed Runtime Publication Selection manifest after preserving SDK outputs",
                        )?;
                    return Ok(DetachedRuntimeDecision::Publish(
                        manifest.runtime_request()?,
                    ));
                }
                let manifest = offset_generator::load_or_new_manifest(&selections_path)
                    .context(
                        "load the Runtime Publication Selection manifest for detached interactive layout review",
                    )?;
                match tui::run_runtime_selection(
                    snapshot.clone(),
                    manifest,
                    selections_path.clone(),
                )? {
                    tui::RuntimeSelectionAction::SaveOnly(request) => {
                        Ok(DetachedRuntimeDecision::SaveOnly(request))
                    }
                    tui::RuntimeSelectionAction::SaveAndPublish(request) => {
                        Ok(DetachedRuntimeDecision::Publish(request))
                    }
                    tui::RuntimeSelectionAction::Recapture => {
                        Ok(DetachedRuntimeDecision::Recapture)
                    }
                }
            },
            true,
        )
    })?;
    if !capture.continued_after_selection {
        tracing::info!(
            index = %index_path.display(),
            selections = %selections_path.display(),
            "Saved the Runtime Publication Selection; the eager capture remains detached and unpublished"
        );
        return Ok(());
    }
    let manifest = offset_generator::load_manifest(&selections_path)
        .context("reload the detached Runtime Publication Selection for combined publication")?;
    let (provenance, report) = selected_publication::generate_artifacts(
        &capture.snapshot,
        &manifest,
        &selected_rust_path,
    )?;
    let runtime_sdk = selected_publication::runtime_sdk_path_for(&selected_rust_path);
    tracing::info!(
        rust = %selected_rust_path.display(),
        provenance = %provenance.display(),
        report = %report.display(),
        runtime_sdk = %runtime_sdk.display(),
        "Published the combined Core, Core-supporting, and caller-selected Offset Catalog"
    );
    Ok(())
}

struct InteractiveSemanticSession {
    snapshot: SdkSnapshot,
    refresh_capability: runtime_catalog_refresh::RuntimeRefreshCapability,
    summary: sdk_runtime::TraversalSummary,
}

fn capture_interactive_sdk_baseline(
    args: &CaptureArgs,
    pattern_catalog_path: &Path,
    output: &Path,
    index_path: &Path,
    debug_discovery: bool,
) -> anyhow::Result<InteractiveSemanticSession> {
    let canonical_catalog = canonical_names::ValidatedCanonicalCatalog::load_reviewed()
        .context("load the required Canonical Name Catalog before SDK capture")?;
    let pattern_catalog = pattern_catalog::ValidatedPatternCatalog::load(pattern_catalog_path)
        .with_context(|| {
            format!(
                "load and validate Pattern Catalog before attachment: {}",
                pattern_catalog_path.display()
            )
        })?;
    pattern_catalog
        .require_capture_coverage()
        .context("require complete Pattern Catalog coverage before attachment")?;
    std::fs::create_dir_all(output)
        .with_context(|| format!("create SDK output directory {}", output.display()))?;
    let staging = managed_publication::StagingDirectory::create(output)?;
    let sdk_output = staging.path();
    let sdk_index = sdk_output.join("sdk-index.json");
    let tuning = MemoryTuning::default();
    tuning.validate()?;
    memory::configure_compute_workers(tuning.compute_workers)?;
    let target = select_validated_unreal_target(&LiveUnrealTargetAdapter { args, tuning })?;
    let pid = target.attached.pid;
    let process_creation_identity = memory::process_creation_identity(pid)
        .context("capture the selected process-lifetime identity")?;
    let expected_module_identity = target.module.identity;
    let expected_module_base = target.attached.module_base;
    let runtime_sampling = capture_profile::RuntimeSampling {
        component_sample_limit: args
            .runtime_sample_limit
            .unwrap_or(DEFAULT_RUNTIME_SAMPLE_LIMIT),
        temporal_interval_millis: args
            .runtime_interval_ms
            .unwrap_or(DEFAULT_RUNTIME_INTERVAL_MS),
    };
    runtime_sampling.validate()?;
    let request =
        capture_profile::CaptureRequest::eager_runtime().with_runtime_sampling(runtime_sampling);
    let game_version =
        game_version::detect_from_memory(&target.attached.memory, target.attached.module_base)
            .context("detect live TslGame version metadata")?;
    let result = live_capture::LiveCapture::new(
        &target.attached.memory,
        target.attached.module_base,
        &target.module,
        &pattern_catalog,
        request,
        game_version,
        target.attached.tuning,
    )
    .capture()
    .context("capture the durable SDK baseline before interactive runtime refresh")?;
    require_dumpable_snapshot(&result.capture.snapshot, &result.summary)?;
    if args.dump_pe {
        let path = sdk_output.join("TslGame_dump.exe");
        PeDumper::new(&target.attached.memory, target.attached.module_base)
            .dump_to_file(&path)
            .with_context(|| format!("write optional PE dump {}", path.display()))?;
    }
    result.capture.snapshot.emit_with_registries(
        RequestedOutputs {
            cpp_directory: Some(sdk_output.to_path_buf()),
            index_path: Some(sdk_index),
        },
        Some(&result.capture.registries),
        &canonical_catalog,
    )?;
    result.loot_item_evidence.write_to_directory(sdk_output)?;
    managed_publication::promote_sdk(sdk_output, output, args.dump_pe)
        .context("transactionally publish the SDK baseline before opening the TUI")?;
    let published_index = output.join("sdk-index.json");
    if index_path != published_index {
        std::fs::copy(&published_index, index_path).with_context(|| {
            format!(
                "copy the detached SDK index to requested compatibility path {}",
                index_path.display()
            )
        })?;
    }
    let baseline = SdkSnapshot::load(index_path)
        .context("reload and verify the published SDK baseline before opening the TUI")?;
    let summary = result.summary;
    let runtime_handoff = result.runtime_handoff;
    drop(result.capture);
    drop(target.module);
    drop(target.attached);
    tracing::info!(
        pid,
        index = %index_path.display(),
        "SDK baseline is durable and the initial attachment is closed before TUI input"
    );

    let refresh_args = args.clone();
    let refresh_catalog = pattern_catalog.clone();
    let adapter = runtime_catalog_refresh::LiveRuntimeCatalogRefreshAdapter::new(
        move |request: runtime_catalog_refresh::RuntimeCatalogRefreshRequest,
              emit: &mut dyn FnMut(runtime_catalog_refresh::RuntimeRefreshAdapterEvent),
              cancellation: &runtime_catalog_refresh::RuntimeRefreshCancellation| {
            run_live_runtime_refresh_attempt(
                &refresh_args,
                &refresh_catalog,
                &runtime_handoff,
                pid,
                process_creation_identity,
                expected_module_identity,
                expected_module_base,
                request,
                emit,
                cancellation,
            )
        },
    );
    let refresh_capability = runtime_catalog_refresh::RuntimeRefreshCapability::new_with_debug(
        &baseline,
        adapter,
        debug_discovery,
    )?;
    Ok(InteractiveSemanticSession {
        snapshot: baseline,
        refresh_capability,
        summary,
    })
}

#[allow(clippy::too_many_arguments)]
fn run_live_runtime_refresh_attempt(
    args: &CaptureArgs,
    pattern_catalog: &pattern_catalog::ValidatedPatternCatalog,
    runtime_handoff: &live_capture::RuntimeHandoff,
    pid: u32,
    expected_process_creation_identity: u64,
    expected_module_identity: engine::ModuleIdentity,
    expected_module_base: u64,
    request: runtime_catalog_refresh::RuntimeCatalogRefreshRequest,
    emit: &mut dyn FnMut(runtime_catalog_refresh::RuntimeRefreshAdapterEvent),
    cancellation: &runtime_catalog_refresh::RuntimeRefreshCancellation,
) -> runtime_catalog_refresh::RuntimeRefreshAdapterOutcome {
    use runtime_catalog_refresh::{
        RuntimeRefreshAdapterEvent, RuntimeRefreshStage, RuntimeRefreshStatus,
        RuntimeRefreshTerminal,
    };

    if cancellation.is_requested() {
        return runtime_catalog_refresh::RuntimeRefreshAdapterOutcome {
            terminal: RuntimeRefreshTerminal::Cancelled {
                diagnostic: "runtime refresh cancelled before reattachment".into(),
            },
            detached: true,
        };
    }
    emit(RuntimeRefreshAdapterEvent::stage(
        RuntimeRefreshStage::Reattaching,
        RuntimeRefreshStatus::Running,
        format!("reattaching to captured PID {pid} without process-name fallback"),
    ));
    let attempt = (|| -> anyhow::Result<live_capture::RuntimePublicationCapture> {
        let creation_identity = memory::process_creation_identity(pid)
            .context("revalidate captured PID process-lifetime identity")?;
        if creation_identity != expected_process_creation_identity {
            anyhow::bail!(
                "captured PID {pid} now identifies a different process lifetime; perform a complete SDK recapture"
            );
        }
        if cancellation.is_requested() {
            emit(RuntimeRefreshAdapterEvent::stage(
                RuntimeRefreshStage::Detaching,
                RuntimeRefreshStatus::Cancelling,
                "cancellation acknowledged after process-lifetime validation",
            ));
            anyhow::bail!("Runtime Catalog Refresh cancelled after process-lifetime validation");
        }
        let attached = attach_capture_target(args, MemoryTuning::default(), Some(pid))
            .context("reattach the captured PID for Runtime Catalog Refresh")?;
        if cancellation.is_requested() {
            emit(RuntimeRefreshAdapterEvent::stage(
                RuntimeRefreshStage::Detaching,
                RuntimeRefreshStatus::Cancelling,
                "cancellation acknowledged after PID-pinned reattachment",
            ));
            anyhow::bail!("Runtime Catalog Refresh cancelled after PID-pinned reattachment");
        }
        emit(RuntimeRefreshAdapterEvent::stage(
            RuntimeRefreshStage::ValidatingModule,
            RuntimeRefreshStatus::Running,
            "validating module base, readable PE identity, and SDK build provenance",
        ));
        let module = bootstrap::capture_executable_sections_with_policy(
            &attached.memory,
            attached.module_base,
            args.section_capture_policy(),
        )
        .context("capture and validate the reattached TslGame module")?;
        if cancellation.is_requested() {
            emit(RuntimeRefreshAdapterEvent::stage(
                RuntimeRefreshStage::Detaching,
                RuntimeRefreshStatus::Cancelling,
                "cancellation acknowledged after bounded module validation",
            ));
            anyhow::bail!("Runtime Catalog Refresh cancelled after module validation");
        }
        if attached.pid != pid {
            anyhow::bail!(
                "runtime refresh attached PID {}, expected captured PID {pid}",
                attached.pid
            );
        }
        if attached.module_base != expected_module_base {
            anyhow::bail!(
                "runtime refresh module base changed from 0x{expected_module_base:016X} to 0x{:016X}; perform a complete SDK recapture",
                attached.module_base
            );
        }
        if module.identity != expected_module_identity
            || module.identity != request.baseline.provenance.build.module
        {
            anyhow::bail!(
                "runtime refresh module identity {} does not match captured SDK build {}; perform a complete SDK recapture",
                module.identity,
                request.baseline.provenance.build.module
            );
        }
        let capture = live_capture::LiveRuntimeCapture::new_with_refresh_id(
            &attached.memory,
            attached.module_base,
            &module,
            pattern_catalog,
            request.baseline,
            runtime_handoff,
            request.refresh_id,
        )
        .capture_for_refresh(emit, cancellation);
        emit(RuntimeRefreshAdapterEvent::stage(
            RuntimeRefreshStage::Detaching,
            RuntimeRefreshStatus::Running,
            "dropping the runtime process/module attachment before catalog acceptance",
        ));
        drop(module);
        drop(attached);
        capture
    })();

    match attempt {
        Ok(_capture) if cancellation.is_requested() => {
            runtime_catalog_refresh::RuntimeRefreshAdapterOutcome {
                terminal: RuntimeRefreshTerminal::Cancelled {
                    diagnostic:
                        "runtime refresh cancellation completed after safe detachment; provisional evidence was discarded"
                            .into(),
                },
                detached: true,
            }
        }
        Ok(capture) => runtime_catalog_refresh::RuntimeRefreshAdapterOutcome {
            terminal: RuntimeRefreshTerminal::Completed {
                candidate: Box::new(capture.snapshot),
                debug_candidates: capture.debug_candidates,
            },
            detached: true,
        },
        Err(error) if cancellation.is_requested() => {
            runtime_catalog_refresh::RuntimeRefreshAdapterOutcome {
                terminal: RuntimeRefreshTerminal::Cancelled {
                    diagnostic: format!(
                        "runtime refresh cancelled and detached at a safe checkpoint: {error:#}"
                    ),
                },
                detached: true,
            }
        }
        Err(error) => {
            let diagnostic = format!("{error:#}");
            let recapture_required = runtime_refresh_error_requires_recapture(&diagnostic);
            runtime_catalog_refresh::RuntimeRefreshAdapterOutcome {
                terminal: RuntimeRefreshTerminal::Failed {
                    diagnostic,
                    recapture_required,
                },
                detached: true,
            }
        }
    }
}

fn runtime_refresh_error_requires_recapture(diagnostic: &str) -> bool {
    [
        "captured PID",
        "process lifetime",
        "process-lifetime",
        "module base",
        "module identity",
        "SDK build",
        "different capture",
        "different root capture",
        "Pattern Catalog",
        "retained Object Snapshot",
        "reattach",
    ]
    .iter()
    .any(|needle| diagnostic.contains(needle))
}

fn capture_until_review_complete(
    mut capture: impl FnMut(u32) -> anyhow::Result<CaptureAndEmitResult>,
) -> anyhow::Result<CaptureAndEmitResult> {
    let mut recapture_attempt = 0_u32;
    loop {
        let result = capture(recapture_attempt)?;
        if !result.recapture_requested {
            return Ok(result);
        }
        recapture_attempt = recapture_attempt.saturating_add(1);
        tracing::info!(
            stage = "Detached",
            recapture_attempt,
            "Recapture requested; reopening publication review after a fresh capture"
        );
    }
}

fn validate_semantic_target_module(process: &str) -> anyhow::Result<()> {
    if !process.eq_ignore_ascii_case(TSLGAME_MODULE_NAME) {
        anyhow::bail!(
            "semantic window selection validates the pinned PID against {TSLGAME_MODULE_NAME}; --process cannot name a different module"
        );
    }
    Ok(())
}

fn validate_full_output_destination(output: &Path, force_output: bool) -> anyhow::Result<()> {
    if !output.exists() {
        return Ok(());
    }
    if !output.is_dir() {
        anyhow::bail!(
            "semantic output {} exists but is not a directory",
            output.display()
        );
    }
    let non_empty = std::fs::read_dir(output)
        .with_context(|| format!("inspect semantic output directory {}", output.display()))?
        .next()
        .transpose()?
        .is_some();
    if non_empty && !force_output {
        anyhow::bail!(
            "semantic output directory {} is not empty; choose a new directory or pass --force-output to replace only Dumper-managed artifacts",
            output.display()
        );
    }
    Ok(())
}

fn run_offset_generator(args: OffsetGeneratorArgs) -> anyhow::Result<()> {
    if args.generate && !args.kind.is_empty() {
        anyhow::bail!(
            "--kind controls only the interactive declaration browser and cannot be combined with --generate"
        );
    }
    let kind_scope = if args.kind.is_empty() {
        KindScope::all()
    } else {
        KindScope::from_kinds(args.kind.iter().copied())
    };
    let selections = workspace_write_path(&args.selections)?;
    let output = workspace_write_path(&args.output)?;
    let index = SdkSnapshot::load_with_stages(&args.index, |stage| {
        let name = match stage {
            SdkLoadStage::Reading => "Reading",
            SdkLoadStage::Deserializing => "Deserializing",
            SdkLoadStage::Normalizing => "Normalizing",
            SdkLoadStage::Verifying => "Verifying",
        };
        tracing::info!(stage = name, "Offset Generator startup");
    })?;
    tracing::info!(
        stage = "Validating canonical presentation",
        "Offset Generator startup"
    );
    let presentation =
        canonical_names::CanonicalDisplayProjection::load_for_index(&args.index, &index)
            .context("load the authority-bound canonical display projection")?;
    if args.generate {
        let manifest = offset_generator::load_or_new_manifest(&selections)?;
        let (provenance_path, report_path) =
            selected_publication::generate_artifacts(&index, &manifest, &output)?;
        let runtime_sdk_path = selected_publication::runtime_sdk_path_for(&output);
        tracing::info!(
            path = %output.display(),
            provenance = %provenance_path.display(),
            report = %report_path.display(),
            runtime_sdk = %runtime_sdk_path.display(),
            "Generated the selected Offset Catalog from detached accepted evidence"
        );
        return Ok(());
    }
    if !interactive_terminal() {
        anyhow::bail!(
            "offset-generator requires an interactive terminal: dumper offset-generator --index \"{}\" --selections \"{}\" --output \"{}\"",
            args.index.display(),
            selections.display(),
            output.display()
        );
    }
    let manifest = offset_generator::load_or_new_manifest(&selections)?;
    tui::run_with_presentation_and_scope(
        index,
        presentation,
        kind_scope,
        manifest,
        selections,
        output,
    )
}

fn run_sdk_query(args: SdkQueryArgs) -> anyhow::Result<()> {
    let index = SdkSnapshot::load_with_stages(&args.index, |_| {})?;
    let presentation =
        canonical_names::CanonicalDisplayProjection::load_for_index(&args.index, &index)
            .context("load the authority-bound canonical display projection")?;
    let output = match args.command {
        SdkQueryCommand::Search(search) => {
            let scope = if search.kind.is_empty() {
                KindScope::all()
            } else {
                KindScope::from_kinds(search.kind)
            };
            sdk_query::search(
                std::sync::Arc::new(index),
                std::sync::Arc::new(presentation),
                search.query,
                scope,
                search.offset,
                search.limit,
            )
        }
        SdkQueryCommand::Traverse(traverse) => match (traverse.path, traverse.request) {
            (Some(path), None) => sdk_query::traverse_convenience(&index, &presentation, path),
            (None, Some(request_path)) => match read_exact_traversal_request(&request_path) {
                Ok(request) => sdk_query::traverse_exact(&index, &presentation, request),
                Err(error) => sdk_query::request_error(
                    "traverse",
                    "invalid_exact_request",
                    format!("{error:#}"),
                ),
            },
            (None, None) => sdk_query::request_error(
                "traverse",
                "missing_input",
                "traverse requires exactly one of --path or --request",
            ),
            (Some(_), Some(_)) => unreachable!("clap rejects conflicting traversal inputs"),
        },
    };
    let failed = output.is_error();
    let rendered = match args.format {
        SdkQueryFormat::Json => output.to_json_pretty()?,
        SdkQueryFormat::Text => output.render_text(),
    };
    writeln!(std::io::stdout().lock(), "{rendered}")?;
    if failed {
        anyhow::bail!("sdk-query failed; the structured diagnostic was written to stdout");
    }
    Ok(())
}

fn read_exact_traversal_request(path: &Path) -> anyhow::Result<sdk_query::ExactTraversalRequest> {
    let mut contents = String::new();
    if path == Path::new("-") {
        std::io::stdin()
            .read_to_string(&mut contents)
            .context("read exact traversal request from stdin")?;
    } else {
        contents = std::fs::read_to_string(path)
            .with_context(|| format!("read exact traversal request {}", path.display()))?;
    }
    serde_json::from_str(contents.trim_start_matches('\u{feff}'))
        .with_context(|| format!("parse exact traversal request from {}", path.display()))
}

fn capture_and_emit(
    args: &CaptureArgs,
    pattern_catalog_path: &Path,
    output: &Path,
    index_path: &Path,
    target: CaptureTarget,
    publication: CapturePublication<'_>,
) -> anyhow::Result<CaptureAndEmitResult> {
    let request = capture_profile::CaptureRequest::eager_runtime();
    let runtime_request = request.runtime_discovery.clone();
    capture_and_emit_with_decision(
        args,
        pattern_catalog_path,
        output,
        index_path,
        target,
        publication,
        request,
        move |_| Ok(DetachedRuntimeDecision::Publish(runtime_request)),
        matches!(publication, CapturePublication::Staged { .. }),
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum DetachedRuntimeDecision {
    SaveOnly(crate::runtime_selection::RuntimeDiscoveryRequest),
    Publish(crate::runtime_selection::RuntimeDiscoveryRequest),
    Recapture,
}

#[allow(clippy::too_many_arguments)]
fn capture_and_emit_with_decision<F>(
    args: &CaptureArgs,
    pattern_catalog_path: &Path,
    output: &Path,
    index_path: &Path,
    target: CaptureTarget,
    publication: CapturePublication<'_>,
    capture_request: capture_profile::CaptureRequest,
    decide: F,
    _retain_incomplete_runtime: bool,
) -> anyhow::Result<CaptureAndEmitResult>
where
    F: FnOnce(&SdkSnapshot) -> anyhow::Result<DetachedRuntimeDecision>,
{
    let canonical_catalog = canonical_names::ValidatedCanonicalCatalog::load_reviewed()
        .context("load the required Canonical Name Catalog before SDK capture")?;
    let pattern_catalog = pattern_catalog::ValidatedPatternCatalog::load(pattern_catalog_path)
        .with_context(|| {
            format!(
                "load and validate Pattern Catalog before attachment: {}",
                pattern_catalog_path.display()
            )
        })?;
    pattern_catalog
        .require_capture_coverage()
        .context("require complete Pattern Catalog coverage before attachment")?;
    std::fs::create_dir_all(output)
        .with_context(|| format!("create SDK output directory {}", output.display()))?;
    let direct_sdk_staging = matches!(publication, CapturePublication::Direct)
        .then(|| managed_publication::StagingDirectory::create(output))
        .transpose()?;
    let sdk_output = direct_sdk_staging.as_ref().map_or_else(
        || output.to_path_buf(),
        |staging| staging.path().to_path_buf(),
    );
    let sdk_index = sdk_output.join("sdk-index.json");
    let tuning = MemoryTuning::default();
    tuning.validate()?;
    let runtime_sampling = capture_profile::RuntimeSampling {
        component_sample_limit: args
            .runtime_sample_limit
            .unwrap_or(DEFAULT_RUNTIME_SAMPLE_LIMIT),
        temporal_interval_millis: args
            .runtime_interval_ms
            .unwrap_or(DEFAULT_RUNTIME_INTERVAL_MS),
    };
    runtime_sampling.validate()?;
    let capture_request = capture_request.with_runtime_sampling(runtime_sampling);
    memory::configure_compute_workers(tuning.compute_workers)?;
    let validated_window_target = match target {
        CaptureTarget::ProcessName => None,
        CaptureTarget::UnrealWindow => {
            tracing::info!(
                stage = "Locating TslGame",
                "Resolving the UnrealWindow target"
            );
            Some(select_validated_unreal_target(&LiveUnrealTargetAdapter {
                args,
                tuning,
            })?)
        }
    };
    if let Some(target) = &validated_window_target {
        tracing::info!(
            stage = "Attached and validating build",
            pid = target.attached.pid,
            "TslGame attachment and module identity validation succeeded"
        );
    }
    let sdk_phase = (|| -> anyhow::Result<_> {
        let (attached, captured_module) = match validated_window_target {
            Some(target) => (target.attached, target.module),
            None => {
                let attached = attach_capture_target(args, tuning, None)
                    .context("attach SDK/declaration capture phase")?;
                let captured_module = bootstrap::capture_executable_sections_with_policy(
                    &attached.memory,
                    attached.module_base,
                    args.section_capture_policy(),
                )
                .context("validate the selected module's readable PE identity")?;
                (attached, captured_module)
            }
        };
        let module_base = attached.module_base;
        tracing::info!(
            stage = "Capturing",
            pid = attached.pid,
            "Capturing SDK and eager runtime evidence"
        );
        let game_version = game_version::detect_from_memory(&attached.memory, module_base)
            .context("detect live TslGame version metadata")?;
        let result = live_capture::LiveCapture::new(
            &attached.memory,
            module_base,
            &captured_module,
            &pattern_catalog,
            capture_request.clone(),
            game_version,
            attached.tuning,
        )
        .capture()?;
        for diagnostic in &result.capture.diagnostics {
            tracing::debug!(diagnostic, "Reflection metadata omission");
        }
        require_dumpable_snapshot(&result.capture.snapshot, &result.summary)?;

        if args.dump_pe {
            let path = sdk_output.join("TslGame_dump.exe");
            PeDumper::new(&attached.memory, module_base)
                .dump_to_file(&path)
                .with_context(|| format!("write optional PE dump {}", path.display()))?;
        }
        result.capture.snapshot.emit_with_registries(
            RequestedOutputs {
                cpp_directory: Some(sdk_output.clone()),
                index_path: Some(sdk_index.clone()),
            },
            Some(&result.capture.registries),
            &canonical_catalog,
        )?;
        result.loot_item_evidence.write_to_directory(&sdk_output)?;
        tracing::info!(
            pid = attached.pid,
            output = %sdk_output.display(),
            "SDK and detached JSON emitted; retaining the semantic attachment for eager runtime discovery"
        );
        Ok((
            result.capture.snapshot,
            result.runtime_handoff,
            result.summary,
            attached,
            captured_module,
        ))
    })();
    let failure_output = publication.destination().unwrap_or(output);
    let (sdk_snapshot, runtime_handoff, summary, attached, captured_module) =
        preserve_capture_failure(sdk_phase, failure_output, CapturePhase::SdkCapture)?;

    let runtime_input_index = match publication {
        CapturePublication::Direct => {
            managed_publication::promote_sdk(&sdk_output, output, args.dump_pe)
                .context("transactionally publish the raw SDK, canonical companion, and overlay")?;
            let published_index = output.join("sdk-index.json");
            if index_path != published_index {
                std::fs::copy(&published_index, index_path).with_context(|| {
                    format!(
                        "copy the detached SDK index to requested compatibility path {}",
                        index_path.display()
                    )
                })?;
            }
            published_index
        }
        CapturePublication::Staged { destination } => {
            managed_publication::promote_sdk(output, destination, args.dump_pe)
                .context("publish the verified SDK phase from staging")?;
            destination.join("sdk-index.json")
        }
    };

    let mut detached_snapshot = SdkSnapshot::load(&runtime_input_index)
        .context("reload the emitted SDK JSON at the durable runtime checkpoint")?;
    let eager_request = capture_request.runtime_discovery.clone();
    eager_request.validate()?;
    detached_snapshot.runtime_request = eager_request;
    detached_snapshot.runtime_target_outcomes.clear();
    drop(sdk_snapshot);
    let (runtime_capture, decision) = coordinate_eager_runtime_and_detached_selection(
        attached,
        captured_module,
        |attached, captured_module| {
            let runtime_phase = (|| -> anyhow::Result<_> {
                let capture = live_capture::LiveRuntimeCapture::new(
                    &attached.memory,
                    attached.module_base,
                    captured_module,
                    &pattern_catalog,
                    detached_snapshot,
                    &runtime_handoff,
                );
                let runtime_capture = capture.capture_for_publication()?;
                runtime_capture
                    .snapshot
                    .verify_eager_runtime_accounting()
                    .context("verify complete eager runtime target accounting")?;
                runtime_capture.snapshot.write_index(index_path).context(
                    "publish the enriched SDK index with complete eager runtime accounting",
                )?;
                Ok(runtime_capture)
            })();
            preserve_capture_failure(runtime_phase, failure_output, CapturePhase::EagerRuntime)
        },
        |runtime_capture| decide(&runtime_capture.snapshot),
    )?;
    let (continue_publication, recapture_requested) = match decision {
        DetachedRuntimeDecision::SaveOnly(selection) => {
            selection.validate()?;
            (false, false)
        }
        DetachedRuntimeDecision::Publish(selection) => {
            selection.validate()?;
            (true, false)
        }
        DetachedRuntimeDecision::Recapture => (false, true),
    };
    let runtime_snapshot = &runtime_capture.snapshot;
    tracing::info!(
        gnames_chunk_size = format!("0x{:X}", summary.configured_gnames_chunk_size),
        names_reported = summary.names_reported,
        names_accepted = summary.names_accepted,
        names_empty = summary.names_empty,
        names_invalid = summary.names_invalid,
        names_invalid_mapping = summary.names_invalid_mapping,
        names_non_resident = summary.names_non_resident,
        names_partial = summary.names_partial,
        names_mapping_changed = summary.names_mapping_changed,
        names_transport_failed = summary.names_transport_failed,
        names_unreadable = summary.names_unreadable,
        names_undecodable = summary.names_undecodable,
        objects_reported = summary.objects_reported,
        objects_accepted = summary.objects_accepted,
        objects_empty = summary.objects_empty,
        objects_invalid = summary.objects_invalid,
        objects_invalid_mapping = summary.objects_invalid_mapping,
        objects_non_resident = summary.objects_non_resident,
        objects_partial = summary.objects_partial,
        objects_mapping_changed = summary.objects_mapping_changed,
        objects_transport_failed = summary.objects_transport_failed,
        objects_unreadable = summary.objects_unreadable,
        objects_undecodable = summary.objects_undecodable,
        reflection_omissions = summary.reflection_omissions,
        sdk_packages = runtime_snapshot.packages.len(),
        output = %output.display(),
        eager_targets = runtime_snapshot.runtime_target_outcomes.len(),
        "Single-attachment SDK checkpoint and eager runtime capture completed before detached selection"
    );
    Ok(CaptureAndEmitResult {
        snapshot: runtime_capture.snapshot,
        debug_candidates: runtime_capture.debug_candidates,
        continued_after_selection: continue_publication,
        recapture_requested,
    })
}

#[derive(Debug)]
struct CaptureAndEmitResult {
    snapshot: SdkSnapshot,
    debug_candidates: Vec<crate::sdk_snapshot::DiscoveryDebugCandidate>,
    continued_after_selection: bool,
    recapture_requested: bool,
}

/// Highest-level acceptance seam for the safety-critical handoff: eager work
/// runs once on the sole attachment, both attachment-owned values are dropped,
/// and only then may detached publication selection execute.
fn coordinate_eager_runtime_and_detached_selection<A, M, E, D>(
    attachment: A,
    module_session: M,
    capture_eager: impl FnOnce(&A, &M) -> anyhow::Result<E>,
    select_detached: impl FnOnce(&E) -> anyhow::Result<D>,
) -> anyhow::Result<(E, D)> {
    let enriched = capture_eager(&attachment, &module_session)?;
    drop(module_session);
    drop(attachment);
    let decision = select_detached(&enriched)?;
    Ok((enriched, decision))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CaptureTarget {
    ProcessName,
    UnrealWindow,
}

struct ValidatedWindowTarget {
    attached: AttachedProcess,
    module: bootstrap::CapturedModule,
}

trait UnrealTargetAdapter {
    type Target;

    fn window_pid(&self) -> anyhow::Result<u32>;
    fn attach_and_validate(&self, pid: u32, expected_module: &str) -> anyhow::Result<Self::Target>;
    fn attached_pid(&self, target: &Self::Target) -> u32;
}

fn select_validated_unreal_target<A: UnrealTargetAdapter>(
    adapter: &A,
) -> anyhow::Result<A::Target> {
    let pid = adapter
        .window_pid()
        .context("select TslGame through the UnrealWindow class without fallback")?;
    if pid == 0 {
        anyhow::bail!("UnrealWindow did not yield a valid process ID");
    }
    let target = adapter
        .attach_and_validate(pid, TSLGAME_MODULE_NAME)
        .context(
            "validate the UnrealWindow PID against the readable TslGame module and PE identity",
        )?;
    let attached_pid = adapter.attached_pid(&target);
    if attached_pid != pid {
        anyhow::bail!(
            "UnrealWindow selected PID {pid}, but the validated module session attached PID {attached_pid}"
        );
    }
    Ok(target)
}

struct LiveUnrealTargetAdapter<'a> {
    args: &'a CaptureArgs,
    tuning: MemoryTuning,
}

impl UnrealTargetAdapter for LiveUnrealTargetAdapter<'_> {
    type Target = ValidatedWindowTarget;

    fn window_pid(&self) -> anyhow::Result<u32> {
        memory::unreal_window_pid()
    }

    fn attach_and_validate(&self, pid: u32, expected_module: &str) -> anyhow::Result<Self::Target> {
        let attached = AttachedProcess::attach_pid(
            self.args.memory_transport,
            pid,
            expected_module,
            &self.args.driver,
            self.tuning,
        )
        .context("attach the window-selected SDK/declaration capture phase")?;
        let module = bootstrap::capture_executable_sections_with_policy(
            &attached.memory,
            attached.module_base,
            self.args.section_capture_policy(),
        )
        .context("capture and validate target module PE headers and readable sections")?;
        Ok(ValidatedWindowTarget { attached, module })
    }

    fn attached_pid(&self, target: &Self::Target) -> u32 {
        target.attached.pid
    }
}

#[derive(Debug, Clone, Copy)]
enum CapturePublication<'a> {
    Direct,
    Staged { destination: &'a Path },
}

impl<'a> CapturePublication<'a> {
    fn destination(self) -> Option<&'a Path> {
        match self {
            Self::Direct => None,
            Self::Staged { destination } => Some(destination),
        }
    }
}

fn attach_capture_target(
    args: &CaptureArgs,
    tuning: MemoryTuning,
    pinned_pid: Option<u32>,
) -> anyhow::Result<AttachedProcess> {
    match pinned_pid {
        Some(pid) => AttachedProcess::attach_pid(
            args.memory_transport,
            pid,
            &args.process,
            &args.driver,
            tuning,
        ),
        None => AttachedProcess::attach(args.memory_transport, &args.process, &args.driver, tuning),
    }
}

#[derive(Debug, Clone, Copy)]
enum CapturePhase {
    SdkCapture,
    EagerRuntime,
}

impl CapturePhase {
    fn stage(self) -> &'static str {
        match self {
            Self::SdkCapture => "sdk_capture",
            Self::EagerRuntime => "eager_runtime_capture",
        }
    }

    fn sdk_preserved(self) -> bool {
        matches!(self, Self::EagerRuntime)
    }
}

fn preserve_capture_failure<T>(
    result: anyhow::Result<T>,
    output: &Path,
    phase: CapturePhase,
) -> anyhow::Result<T> {
    match result {
        Ok(value) => Ok(value),
        Err(error) => {
            match write_capture_failure(output, phase, &error) {
                Ok(path) => tracing::error!(
                    path = %path.display(),
                    stage = phase.stage(),
                    sdk_preserved = phase.sdk_preserved(),
                    "Capture phase failed; diagnostic bundle written"
                ),
                Err(bundle_error) => tracing::error!(
                    stage = phase.stage(),
                    sdk_preserved = phase.sdk_preserved(),
                    error = %bundle_error,
                    "Capture phase failed and its diagnostic bundle could not be written"
                ),
            }
            Err(error)
        }
    }
}

fn write_capture_failure(
    output: &Path,
    phase: CapturePhase,
    error: &anyhow::Error,
) -> anyhow::Result<PathBuf> {
    let diagnostics = output.join("diagnostics");
    std::fs::create_dir_all(&diagnostics).with_context(|| {
        format!(
            "create capture diagnostics directory {}",
            diagnostics.display()
        )
    })?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .context("capture diagnostic timestamp precedes Unix epoch")?
        .as_nanos();
    let path = diagnostics.join(format!("capture-failure-{nonce}.json"));
    let runtime_failure = error.downcast_ref::<live_capture::RuntimeCaptureFailure>();
    let reflection_failure = error
        .chain()
        .find_map(|cause| cause.downcast_ref::<reflection_layout::ReflectionRoleFailure>());
    let runtime_discoveries = runtime_failure
        .map(|failure| failure.snapshot().runtime_discoveries.as_slice())
        .unwrap_or_default();
    let mut candidate_accounting = runtime_discoveries
        .iter()
        .map(|record| {
            serde_json::json!({
                "id": record.id,
                "status": record.outcome.status(),
                "accounting": record.accounting,
            })
        })
        .collect::<Vec<_>>();
    if let Some(failure) = reflection_failure {
        candidate_accounting.push(serde_json::json!({
            "id": failure.role(),
            "status": "failed",
            "accounting": failure.accounting(),
        }));
    }
    let document = serde_json::json!({
        "schema_version": 1,
        "stage": phase.stage(),
        "sdk_preserved": phase.sdk_preserved(),
        "error": format!("{error:#}"),
        "candidate_accounting": candidate_accounting,
        "accounting_status": if runtime_failure.is_some() {
            "retained_runtime_outcomes"
        } else if reflection_failure.is_some() {
            "retained_reflection_role_outcome"
        } else {
            "unavailable_before_typed_failure_boundary"
        },
        "runtime_discoveries": runtime_discoveries,
    });
    std::fs::write(&path, serde_json::to_vec_pretty(&document)?)
        .with_context(|| format!("write capture diagnostic bundle {}", path.display()))?;
    Ok(path)
}

fn require_dumpable_snapshot(
    snapshot: &SdkSnapshot,
    summary: &sdk_runtime::TraversalSummary,
) -> anyhow::Result<()> {
    if snapshot.packages.is_empty() {
        anyhow::bail!(
            "unusable SDK Snapshot: reflection capture produced zero packages after accepting {}/{} GObjects and {}/{} GNames; artifact generation was not started",
            summary.objects_accepted,
            summary.objects_reported,
            summary.names_accepted,
            summary.names_reported,
        );
    }
    Ok(())
}

fn interactive_terminal() -> bool {
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
}

fn workspace_write_path(path: &Path) -> anyhow::Result<PathBuf> {
    let workspace = std::env::current_dir().context("resolve Dumper workspace")?;
    let candidate = if path.is_absolute() {
        path.to_path_buf()
    } else {
        workspace.join(path)
    };
    let normalized = lexical_normalize(&candidate)?;
    let workspace = lexical_normalize(&workspace)?;
    if !normalized.starts_with(&workspace) {
        anyhow::bail!(
            "write target {} is outside the Dumper workspace {}",
            normalized.display(),
            workspace.display()
        );
    }
    Ok(normalized)
}

fn lexical_normalize(path: &Path) -> anyhow::Result<PathBuf> {
    let mut output = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => {
                output.push(component.as_os_str())
            }
            Component::CurDir => {}
            Component::ParentDir => {
                if !output.pop() {
                    anyhow::bail!("path {} escapes its filesystem root", path.display());
                }
            }
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime_selection::RuntimeDiscoveryTargetId;
    use clap::CommandFactory;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    #[test]
    fn detached_recapture_repeats_full_capture_until_review_completes() {
        let attempts = RefCell::new(Vec::new());

        let result = capture_until_review_complete(|attempt| {
            attempts.borrow_mut().push(attempt);
            Ok(CaptureAndEmitResult {
                snapshot: SdkSnapshot::default(),
                debug_candidates: Vec::new(),
                continued_after_selection: false,
                recapture_requested: attempt < 2,
            })
        })
        .unwrap();

        assert_eq!(*attempts.borrow(), [0, 1, 2]);
        assert!(!result.recapture_requested);
    }

    #[test]
    fn eager_coordinator_fake_proves_single_attachment_counts_order_and_detached_selection() {
        struct AttachmentProbe(Rc<RefCell<Vec<String>>>);
        impl Drop for AttachmentProbe {
            fn drop(&mut self) {
                self.0.borrow_mut().push("detach".into());
            }
        }
        struct FakeCaptureAdapter {
            events: Rc<RefCell<Vec<String>>>,
            eager_calls: Cell<u32>,
            gworld_calls: Cell<u32>,
            attempts: RefCell<[u32; 9]>,
            reads: RefCell<[u32; 9]>,
        }
        impl FakeCaptureAdapter {
            fn capture_eager(&self) {
                self.eager_calls.set(self.eager_calls.get() + 1);
                self.gworld_calls.set(self.gworld_calls.get() + 1);
                self.events.borrow_mut().push("gworld".into());
                for (index, target) in RuntimeDiscoveryTargetId::ALL.into_iter().enumerate() {
                    self.attempts.borrow_mut()[index] += 1;
                    self.events.borrow_mut().push(format!("target::{target:?}"));
                    // ActorGcList models a dependency-blocked target: it is
                    // still accounted exactly once but performs no detector reads.
                    if target != RuntimeDiscoveryTargetId::ActorGcList {
                        self.reads.borrow_mut()[index] += 1;
                    }
                }
            }
        }

        let events = Rc::new(RefCell::new(vec![
            "attach".into(),
            "xedecrypt_init".into(),
            "gnames_walk".into(),
            "gobjects_walk".into(),
            "sdk_checkpoint".into(),
        ]));
        let adapter = FakeCaptureAdapter {
            events: events.clone(),
            eager_calls: Cell::new(0),
            gworld_calls: Cell::new(0),
            attempts: RefCell::new([0; 9]),
            reads: RefCell::new([0; 9]),
        };
        let attachment = AttachmentProbe(events.clone());
        let (_, decision) = coordinate_eager_runtime_and_detached_selection(
            attachment,
            (),
            |_, _| {
                adapter.capture_eager();
                Ok("enriched")
            },
            |enriched| {
                assert_eq!(*enriched, "enriched");
                assert_eq!(events.borrow().last().map(String::as_str), Some("detach"));
                events.borrow_mut().push("selection".into());
                Ok("publish")
            },
        )
        .unwrap();
        assert_eq!(decision, "publish");
        events.borrow_mut().push("publish".into());

        assert_eq!(adapter.eager_calls.get(), 1);
        assert_eq!(adapter.gworld_calls.get(), 1);
        assert_eq!(*adapter.attempts.borrow(), [1; 9]);
        assert_eq!(*adapter.reads.borrow(), [1, 0, 1, 1, 1, 1, 1, 1, 1]);
        assert_eq!(
            events.borrow().as_slice(),
            [
                "attach",
                "xedecrypt_init",
                "gnames_walk",
                "gobjects_walk",
                "sdk_checkpoint",
                "gworld",
                "target::ActorList",
                "target::ActorGcList",
                "target::PlayerController",
                "target::LocalPawn",
                "target::CameraManager",
                "target::RootComponent",
                "target::ComponentTransform",
                "target::ProjectileExplodeState",
                "target::ItemDefinition",
                "detach",
                "selection",
                "publish",
            ]
        );
    }

    #[test]
    fn help_exposes_product_and_research_commands() {
        let mut command = Cli::command();
        let help = command.render_long_help().to_string();
        assert!(help.contains("Offset Generator"));
        assert!(!help.to_ascii_lowercase().contains("sdk offset"));
        let names = command
            .get_subcommands()
            .map(|command| command.get_name())
            .collect::<Vec<_>>();
        assert_eq!(
            names,
            [
                "run",
                "sdk-dump",
                "pe-dump",
                "pattern-catalog",
                "offset-generator",
                "sdk-query"
            ]
        );
    }

    #[test]
    fn sdk_query_cli_is_stateless_json_first_and_supports_search_or_traverse() {
        let search = Cli::try_parse_from([
            "dumper",
            "sdk-query",
            "--index",
            "sdk-index.json",
            "search",
            "--query",
            "owner:PlayerCameraManager property:6335449dc4",
            "--limit",
            "5",
        ])
        .unwrap();
        let Commands::SdkQuery(search) = search.command else {
            panic!("expected sdk-query command");
        };
        assert_eq!(search.format, SdkQueryFormat::Json);
        assert!(matches!(
            search.command,
            SdkQueryCommand::Search(SdkQuerySearchArgs { limit: 5, .. })
        ));

        let traverse = Cli::try_parse_from([
            "dumper",
            "sdk-query",
            "--format",
            "text",
            "traverse",
            "--path",
            "Engine::PlayerCameraManager::*6335449dc4::*46fa0679ed::FOV",
        ])
        .unwrap();
        let Commands::SdkQuery(traverse) = traverse.command else {
            panic!("expected sdk-query command");
        };
        assert_eq!(traverse.format, SdkQueryFormat::Text);
        assert!(matches!(
            traverse.command,
            SdkQueryCommand::Traverse(SdkQueryTraverseArgs {
                path: Some(_),
                request: None,
            })
        ));
    }

    #[test]
    fn exact_sdk_query_request_accepts_the_utf8_bom_emitted_by_powershell_pipes() {
        let path = std::env::temp_dir().join(format!(
            "dumper-sdk-query-request-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(&path, "\u{feff}{\"steps\":[]}").unwrap();

        let request = read_exact_traversal_request(&path).unwrap();

        assert!(request.steps.is_empty());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn offset_generator_help_explains_schema_nineteen_pinned_companion_and_authority_gate() {
        let mut command = Cli::command();
        let offset_generator = command
            .find_subcommand_mut("offset-generator")
            .expect("offset-generator command");
        let help = offset_generator.render_long_help().to_string();
        assert!(help.contains("schema-19 semantic or pinned SDK indexes"));
        assert!(help.contains("pinned indexes require a sibling canonical overlay"));
        assert!(help.contains("selectors supported by the index authority"));
    }

    #[test]
    fn sdk_dump_data_skip_is_explicit_and_opt_in() {
        let strict =
            Cli::try_parse_from(["dumper", "sdk-dump", "--pattern-catalog", "reviewed.yaml"])
                .unwrap();
        let Commands::SdkDump(strict) = strict.command else {
            panic!("expected sdk-dump command");
        };
        assert!(!strict.capture.skip_data_sections);

        let skipped = Cli::try_parse_from([
            "dumper",
            "sdk-dump",
            "--pattern-catalog",
            "reviewed.yaml",
            "--skip-data-sections",
        ])
        .unwrap();
        let Commands::SdkDump(skipped) = skipped.command else {
            panic!("expected sdk-dump command");
        };
        assert!(skipped.capture.skip_data_sections);
    }

    #[test]
    fn implicit_and_explicit_run_select_the_pinned_mode_without_a_catalog() {
        for arguments in [vec!["dumper"], vec!["dumper", "run"]] {
            let cli = Cli::try_parse_from(normalized_args(arguments)).unwrap();
            let Commands::Run(args) = cli.command else {
                panic!("expected run command");
            };
            assert!(!args.semantic_discovery);
            assert!(args.pattern_catalog.is_none());
            assert_eq!(select_run_route(&args).unwrap(), RunRoute::BuildPinned);
        }
    }

    #[test]
    fn semantic_discovery_is_explicit_and_requires_its_catalog() {
        let cli = Cli::try_parse_from([
            "dumper",
            "run",
            "--semantic-discovery",
            "--pattern-catalog",
            "reviewed.yaml",
        ])
        .unwrap();
        let Commands::Run(args) = cli.command else {
            panic!("expected run command");
        };
        assert_eq!(
            select_run_route(&args).unwrap(),
            RunRoute::SemanticDiscovery
        );

        let cli = Cli::try_parse_from(["dumper", "run", "--semantic-discovery"]).unwrap();
        let Commands::Run(args) = cli.command else {
            panic!("expected run command");
        };
        assert!(
            select_run_route(&args)
                .unwrap_err()
                .to_string()
                .contains("--pattern-catalog")
        );
    }

    #[test]
    fn pinned_mode_rejects_semantic_and_post_sdk_options() {
        for arguments in [
            vec!["dumper", "run", "--pattern-catalog", "reviewed.yaml"],
            vec!["dumper", "run", "--runtime-sample-limit", "64"],
            vec!["dumper", "run", "--runtime-interval-ms", "5"],
            vec!["dumper", "run", "--selections", "custom.yaml"],
            vec!["dumper", "run", "--generate"],
        ] {
            let cli = Cli::try_parse_from(arguments.clone()).unwrap();
            let Commands::Run(args) = cli.command else {
                panic!("expected run command");
            };
            let error = select_run_route(&args).expect_err("pinned mode must reject the option");
            assert!(
                error.to_string().contains("--semantic-discovery"),
                "arguments {arguments:?} produced: {error:#}"
            );
        }
    }

    #[test]
    fn offset_generator_generate_mode_is_noninteractive() {
        let cli = Cli::try_parse_from(["dumper", "offset-generator", "--generate"]).unwrap();
        let Commands::OffsetGenerator(args) = cli.command else {
            panic!("expected offset-generator command");
        };
        assert!(args.generate);
        assert_eq!(args.selections, PathBuf::from("offset-selections.yaml"));
        assert_eq!(args.output, PathBuf::from("output/selected-offsets.rs"));
        assert!(args.kind.is_empty());
    }

    #[test]
    fn offset_generator_kind_is_repeatable_idempotent_and_defaults_to_all() {
        let omitted = Cli::try_parse_from(["dumper", "offset-generator"]).unwrap();
        let Commands::OffsetGenerator(omitted) = omitted.command else {
            panic!("expected offset-generator command");
        };
        assert!(omitted.kind.is_empty());

        let one = Cli::try_parse_from(["dumper", "offset-generator", "--kind", "struct"]).unwrap();
        let Commands::OffsetGenerator(one) = one.command else {
            panic!("expected offset-generator command");
        };
        assert_eq!(one.kind, [DeclarationKind::Struct]);

        let repeated = Cli::try_parse_from([
            "dumper",
            "offset-generator",
            "--kind",
            "property",
            "--kind",
            "function",
            "--kind",
            "property",
        ])
        .unwrap();
        let Commands::OffsetGenerator(repeated) = repeated.command else {
            panic!("expected offset-generator command");
        };
        assert_eq!(
            KindScope::from_kinds(repeated.kind.iter().copied())
                .iter()
                .collect::<Vec<_>>(),
            [DeclarationKind::Property, DeclarationKind::Function]
        );
    }

    #[test]
    fn offset_generator_kind_rejects_invalid_values_and_generate_mode() {
        let invalid = Cli::try_parse_from(["dumper", "offset-generator", "--kind", "interface"])
            .unwrap_err()
            .to_string();
        assert!(invalid.contains("invalid value 'interface'"), "{invalid}");

        let conflict =
            Cli::try_parse_from(["dumper", "offset-generator", "--kind", "enum", "--generate"])
                .unwrap_err()
                .to_string();
        assert!(
            conflict.contains("cannot be used with '--generate'"),
            "{conflict}"
        );
    }

    #[test]
    fn pe_dump_is_an_independent_explicit_command() {
        let cli = Cli::try_parse_from(["dumper", "pe-dump"]).unwrap();
        let Commands::PeDump(args) = cli.command else {
            panic!("expected pe-dump command");
        };
        assert_eq!(args.output, PathBuf::from(DEFAULT_PE_DUMP));
    }

    #[test]
    fn pattern_catalog_init_exposes_the_research_probe_without_implicit_attachment() {
        let cli = Cli::try_parse_from(["dumper", "pattern-catalog", "init"]).unwrap();
        let Commands::PatternCatalog(PatternCatalogArgs {
            command: PatternCatalogCommand::Init(args),
        }) = cli.command
        else {
            panic!("expected pattern-catalog init command");
        };
        assert_eq!(args.output, PathBuf::from("pattern-catalog.yaml"));
        assert!(!args.probe);

        let cli = Cli::try_parse_from([
            "dumper",
            "pattern-catalog",
            "init",
            "--probe",
            "--memory-transport",
            "process",
        ])
        .unwrap();
        let Commands::PatternCatalog(PatternCatalogArgs {
            command: PatternCatalogCommand::Init(args),
        }) = cli.command
        else {
            panic!("expected probed pattern-catalog init command");
        };
        assert!(args.probe);
        assert_eq!(args.memory_transport, MemoryTransport::Process);
    }

    #[test]
    fn retired_options_and_commands_are_rejected() {
        for option in [
            "--profile",
            "--version",
            "--read-workers",
            "--compute-workers",
            "--walk-batch-slots",
            "--dry-run",
        ] {
            assert!(Cli::try_parse_from(["dumper", "run", option, "value"]).is_err());
        }
        assert!(Cli::try_parse_from(["dumper", "sig-maker"]).is_err());
        assert!(Cli::try_parse_from(["dumper", "offset-workbench"]).is_err());
    }

    #[test]
    fn zero_package_snapshot_is_rejected_before_artifact_generation() {
        let snapshot = SdkSnapshot::default();
        let summary = sdk_runtime::TraversalSummary {
            names_reported: 1_145_997,
            names_accepted: 1_145_212,
            objects_reported: 224_040,
            objects_accepted: 224_040,
            ..Default::default()
        };

        let error = require_dumpable_snapshot(&snapshot, &summary)
            .expect_err("zero-package SDK Snapshot must fail closed")
            .to_string();

        assert!(error.contains("zero packages"));
        assert!(error.contains("224040/224040 GObjects"));
        assert!(error.contains("1145212/1145997 GNames"));
        assert!(error.contains("artifact generation was not started"));
    }

    #[test]
    fn capture_failure_bundle_preserves_the_original_error_and_phase_authority() {
        let root = std::env::temp_dir().join(format!(
            "dumper_failure_bundle_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let error = preserve_capture_failure::<()>(
            Err(anyhow::anyhow!("reflection layout did not close")),
            &root,
            CapturePhase::SdkCapture,
        )
        .expect_err("the primary capture error must remain the command error");
        assert!(
            error
                .to_string()
                .contains("reflection layout did not close")
        );

        let diagnostics = std::fs::read_dir(root.join("diagnostics"))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(diagnostics.len(), 1);
        let document: serde_json::Value =
            serde_json::from_slice(&std::fs::read(diagnostics[0].path()).unwrap()).unwrap();
        assert_eq!(document["stage"], "sdk_capture");
        assert_eq!(document["sdk_preserved"], false);
        assert!(
            document["error"]
                .as_str()
                .unwrap()
                .contains("reflection layout did not close")
        );
        assert_eq!(
            document["accounting_status"],
            "unavailable_before_typed_failure_boundary"
        );
        assert_eq!(
            document["candidate_accounting"].as_array().unwrap().len(),
            0
        );

        let mut snapshot = SdkSnapshot::default();
        snapshot
            .runtime_discoveries
            .push(capture_profile::unsupported_optional_record(
                sdk_snapshot::RuntimeOffsetId::GWorld,
                snapshot.provenance.build.clone(),
                snapshot.provenance.capture_id.clone(),
                "no unique live World",
            ));
        let runtime_error = live_capture::RuntimeCaptureFailure::new(
            snapshot,
            anyhow::anyhow!("runtime profile did not close"),
        );
        let path = write_capture_failure(
            &root,
            CapturePhase::EagerRuntime,
            &anyhow::Error::new(runtime_error),
        )
        .unwrap();
        let runtime_document: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(
            runtime_document["accounting_status"],
            "retained_runtime_outcomes"
        );
        assert_eq!(
            runtime_document["candidate_accounting"][0]["status"],
            "unsupported"
        );
        assert_eq!(
            runtime_document["runtime_discoveries"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn run_generate_and_selections_are_explicit_cli_modes() {
        let default = Cli::try_parse_from([
            "dumper",
            "run",
            "--semantic-discovery",
            "--pattern-catalog",
            "reviewed.yaml",
        ])
        .unwrap();
        let Commands::Run(default) = default.command else {
            panic!("expected run command");
        };
        assert!(!default.generate);
        assert_eq!(default.selections, None);

        let generate = Cli::try_parse_from([
            "dumper",
            "run",
            "--semantic-discovery",
            "--pattern-catalog",
            "reviewed.yaml",
            "--generate",
            "--selections",
            "custom.yaml",
        ])
        .unwrap();
        let Commands::Run(generate) = generate.command else {
            panic!("expected run command");
        };
        assert!(generate.generate);
        assert_eq!(generate.selections, Some(PathBuf::from("custom.yaml")));

        assert!(
            Cli::try_parse_from([
                "dumper",
                "sdk-dump",
                "--pattern-catalog",
                "reviewed.yaml",
                "--generate",
            ])
            .is_err()
        );
        assert!(
            Cli::try_parse_from([
                "dumper",
                "sdk-dump",
                "--pattern-catalog",
                "reviewed.yaml",
                "--selections",
                "ignored.yaml",
            ])
            .is_err()
        );
    }

    #[test]
    fn workspace_boundary_rejects_parent_escape() {
        assert!(workspace_write_path(Path::new("../reference/TslDumper")).is_err());
        assert!(workspace_write_path(Path::new("output/offsets.rs")).is_ok());
    }

    #[test]
    fn semantic_generation_rejects_nonempty_output_before_capture_without_force() {
        let root = std::env::temp_dir().join(format!(
            "dumper_semantic_output_gate_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let marker = root.join("operator-notes.txt");
        std::fs::write(&marker, "preserve").unwrap();

        let error = validate_full_output_destination(&root, false)
            .expect_err("nonempty destination must fail before attachment");
        assert!(format!("{error:#}").contains("--force-output"));
        assert_eq!(std::fs::read_to_string(marker).unwrap(), "preserve");
        validate_full_output_destination(&root, true).unwrap();

        let empty = root.join("empty");
        std::fs::create_dir(&empty).unwrap();
        validate_full_output_destination(&empty, false).unwrap();
        validate_full_output_destination(&root.join("new"), false).unwrap();
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn semantic_window_target_requires_the_tslgame_module_name() {
        validate_semantic_target_module("TslGame.exe").unwrap();
        validate_semantic_target_module("TSLGAME.EXE").unwrap();
        let error = validate_semantic_target_module("notepad.exe").unwrap_err();
        assert!(format!("{error:#}").contains("--process cannot name a different module"));
    }

    #[derive(Clone, Copy)]
    enum FakeTargetValidation {
        Accept { attached_pid: u32 },
        Reject(&'static str),
    }

    struct FakeUnrealTargetAdapter {
        window_pid: anyhow::Result<u32>,
        validation: FakeTargetValidation,
    }

    impl UnrealTargetAdapter for FakeUnrealTargetAdapter {
        type Target = u32;

        fn window_pid(&self) -> anyhow::Result<u32> {
            self.window_pid
                .as_ref()
                .copied()
                .map_err(|error| anyhow::anyhow!("{error:#}"))
        }

        fn attach_and_validate(
            &self,
            _pid: u32,
            expected_module: &str,
        ) -> anyhow::Result<Self::Target> {
            assert_eq!(expected_module, TSLGAME_MODULE_NAME);
            match self.validation {
                FakeTargetValidation::Accept { attached_pid } => Ok(attached_pid),
                FakeTargetValidation::Reject(reason) => anyhow::bail!("{reason}"),
            }
        }

        fn attached_pid(&self, target: &Self::Target) -> u32 {
            *target
        }
    }

    #[test]
    fn semantic_target_adapter_fails_closed_for_every_window_module_and_pe_boundary() {
        let missing = select_validated_unreal_target(&FakeUnrealTargetAdapter {
            window_pid: Err(anyhow::anyhow!("UnrealWindow is absent")),
            validation: FakeTargetValidation::Accept { attached_pid: 42 },
        })
        .unwrap_err();
        assert!(format!("{missing:#}").contains("UnrealWindow is absent"));

        let zero = select_validated_unreal_target(&FakeUnrealTargetAdapter {
            window_pid: Ok(0),
            validation: FakeTargetValidation::Accept { attached_pid: 0 },
        })
        .unwrap_err();
        assert!(format!("{zero:#}").contains("valid process ID"));

        for reason in [
            "wrong executable or expected module is absent",
            "target module section is unreadable",
            "target module has an invalid PE identity",
        ] {
            let error = select_validated_unreal_target(&FakeUnrealTargetAdapter {
                window_pid: Ok(42),
                validation: FakeTargetValidation::Reject(reason),
            })
            .unwrap_err();
            assert!(format!("{error:#}").contains(reason));
        }

        let substituted = select_validated_unreal_target(&FakeUnrealTargetAdapter {
            window_pid: Ok(42),
            validation: FakeTargetValidation::Accept { attached_pid: 43 },
        })
        .unwrap_err();
        assert!(format!("{substituted:#}").contains("attached PID 43"));

        assert_eq!(
            select_validated_unreal_target(&FakeUnrealTargetAdapter {
                window_pid: Ok(42),
                validation: FakeTargetValidation::Accept { attached_pid: 42 },
            })
            .unwrap(),
            42
        );

        let source = include_str!("main.rs");
        let boundary = source
            .split("fn select_validated_unreal_target")
            .nth(1)
            .and_then(|tail| tail.split("struct LiveUnrealTargetAdapter").next())
            .expect("validated Unreal target boundary");
        assert!(!boundary.contains("select_process("));
        assert!(!boundary.contains("working_set"));
    }

    #[test]
    fn semantic_capture_does_not_consume_embedded_bootstrap_authority() {
        let source = include_str!("main.rs");
        let capture = source
            .split("fn capture_and_emit(")
            .nth(1)
            .and_then(|tail| tail.split("fn require_dumpable_snapshot(").next())
            .expect("capture_and_emit source body");
        for forbidden in [
            "engine::current_engine",
            "bootstrap::resolve_current_bootstrap",
            "XeDecrypt::from_definition",
        ] {
            assert!(
                !capture.contains(forbidden),
                "semantic capture still consumes forbidden static authority: {forbidden}"
            );
        }
    }

    #[test]
    fn single_pass_runtime_consumes_preaccepted_bootstrap_records() {
        let source = include_str!("sdk_runtime.rs");
        let capture = source
            .split("pub fn capture_single_pass")
            .nth(1)
            .and_then(|tail| tail.split("#[cfg(test)]").next())
            .expect("capture_single_pass source body");
        for forbidden in [
            "initialize_from_definition",
            "records_from_completed_capture",
            "current_engine",
        ] {
            assert!(
                !capture.contains(forbidden),
                "single-pass production runtime still uses forbidden post-hoc authority: {forbidden}"
            );
        }
        assert!(capture.contains("bootstrap_records"));
        assert!(capture.contains("initialize_from_discovery"));
    }

    #[test]
    fn semantic_capture_routes_only_through_the_validated_catalog_and_livecapture() {
        let source = include_str!("main.rs");
        let capture = source
            .split("fn capture_and_emit(")
            .nth(1)
            .and_then(|tail| tail.split("fn require_dumpable_snapshot(").next())
            .expect("capture_and_emit source body");
        for forbidden in [
            "bootstrap::resolve_current_bootstrap",
            "sdk_runtime::capture_single_pass",
            "engine::current_engine",
        ] {
            assert!(
                !capture.contains(forbidden),
                "semantic capture still bypasses LiveCapture through {forbidden}"
            );
        }
        assert!(capture.contains("ValidatedPatternCatalog::load"));
        assert!(capture.contains("live_capture::LiveCapture::new"));
    }

    #[test]
    fn interactive_semantic_route_publishes_and_detaches_the_sdk_before_tui_input() {
        let source = include_str!("main.rs");
        let capture = source
            .split("fn capture_interactive_sdk_baseline(")
            .nth(1)
            .and_then(|tail| tail.split("#[allow(clippy::too_many_arguments)]").next())
            .expect("interactive SDK-first capture body");
        let publish = capture
            .find("managed_publication::promote_sdk")
            .expect("SDK baseline promotion");
        let close_module = capture
            .find("drop(target.module)")
            .expect("initial module-session drop");
        let close_process = capture
            .find("drop(target.attached)")
            .expect("initial attachment drop");
        let capability = capture
            .find("RuntimeRefreshCapability::new")
            .expect("opaque refresh capability construction");
        assert!(
            publish < close_module && close_module < close_process && close_process < capability
        );

        let workflow = source
            .split("fn run_selected_semantic_workflow(")
            .nth(1)
            .and_then(|tail| tail.split("struct InteractiveSemanticSession").next())
            .expect("interactive workflow body");
        assert!(
            workflow.find("capture_interactive_sdk_baseline").unwrap()
                < workflow
                    .find("tui::run_runtime_selection_with_refresh")
                    .unwrap()
        );
    }

    #[test]
    fn bounded_runtime_refresh_reuses_the_handoff_without_registry_or_sdk_work() {
        let source = include_str!("main.rs");
        let refresh = source
            .split("fn run_live_runtime_refresh_attempt(")
            .nth(1)
            .and_then(|tail| tail.split("fn capture_until_review_complete(").next())
            .expect("live Runtime Catalog Refresh adapter body");
        assert!(refresh.contains("process_creation_identity(pid)"));
        assert!(
            refresh.contains("attach_capture_target(args, MemoryTuning::default(), Some(pid))")
        );
        assert!(refresh.contains("LiveRuntimeCapture::new_with_refresh_id"));
        for forbidden in [
            "select_process(",
            "complete_gnames_stage",
            "complete_gobjects_stage",
            "emit_with_registries",
            "SdkGenerator::new",
            "LiveCapture::new",
        ] {
            assert!(
                !refresh.contains(forbidden),
                "runtime refresh crossed into forbidden SDK/registry work: {forbidden}"
            );
        }
    }

    #[test]
    fn stale_process_module_catalog_and_handoff_failures_require_complete_recapture() {
        for diagnostic in [
            "revalidate captured PID process-lifetime identity: process exited",
            "captured PID 42 now identifies a different process lifetime",
            "runtime refresh module base changed",
            "runtime refresh module identity changed",
            "module does not match SDK build",
            "decode the validated Pattern Catalog failed",
            "retained Object Snapshot failed bounded live identity revalidation",
            "runtime capture received an SDK index from a different root capture",
            "reattach the captured PID failed",
        ] {
            assert!(
                runtime_refresh_error_requires_recapture(diagnostic),
                "{diagnostic}"
            );
        }
        assert!(!runtime_refresh_error_requires_recapture(
            "optional Camera Manager discovery was missing"
        ));
    }

    #[test]
    fn pinned_capture_stops_after_sdk_publication_without_semantic_or_post_sdk_work() {
        let source = include_str!("main.rs");
        let capture = source
            .split("fn run_build_pinned(")
            .nth(1)
            .and_then(|tail| tail.split("fn run_semantic_full(").next())
            .expect("run_build_pinned source body");
        assert!(capture.contains("pinned_sdk::capture_live"));
        assert!(capture.contains("pinned_sdk::publish"));
        for forbidden in [
            "LiveCapture::new",
            "LiveRuntimeCapture::new",
            "offset_generator",
            "tui::run",
            "sdk-index.json",
        ] {
            assert!(
                !capture.contains(forbidden),
                "pinned capture unexpectedly invokes post-SDK/semantic work: {forbidden}"
            );
        }
    }

    #[test]
    fn malformed_pattern_catalog_creates_no_capture_output_before_attachment() {
        let root = std::env::temp_dir().join(format!(
            "dumper_malformed_catalog_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let catalog = root.join("malformed.yaml");
        let output = root.join("capture-output");
        std::fs::write(&catalog, "schema_version: 1\npatterns: []\n").unwrap();
        let args = CaptureArgs {
            memory_transport: MemoryTransport::Process,
            driver: "127.0.0.1:9095".into(),
            process: "must-not-attach.exe".into(),
            output: output.clone(),
            dump_pe: false,
            skip_data_sections: false,
            runtime_sample_limit: None,
            runtime_interval_ms: None,
        };

        let index = output.join("sdk-index.json");
        let error = capture_and_emit(
            &args,
            &catalog,
            &output,
            &index,
            CaptureTarget::ProcessName,
            CapturePublication::Direct,
        )
        .expect_err("a malformed catalog must stop before attachment/output promotion");
        assert!(format!("{error:#}").contains("Pattern Catalog"));
        assert!(
            !output.exists(),
            "catalog validation created an artifact destination before failing"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn incomplete_pattern_catalog_fails_before_output_or_process_attachment() {
        let root = std::env::temp_dir().join(format!(
            "dumper_incomplete_catalog_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let catalog = root.join("incomplete.yaml");
        let output = root.join("capture-output");
        std::fs::write(
            &catalog,
            r#"schema_version: 1
patterns:
  - id: xe-only
    target: xe_decrypt
    aob: "48 8B 05 ?? ?? ?? ??"
    decoder: xe_decrypt_storage_v1
    max_matches: 4
"#,
        )
        .unwrap();
        let args = CaptureArgs {
            memory_transport: MemoryTransport::Process,
            driver: "127.0.0.1:9095".into(),
            process: "must-not-attach.exe".into(),
            output: output.clone(),
            dump_pe: false,
            skip_data_sections: false,
            runtime_sample_limit: None,
            runtime_interval_ms: None,
        };

        let index = output.join("sdk-index.json");
        let error = capture_and_emit(
            &args,
            &catalog,
            &output,
            &index,
            CaptureTarget::ProcessName,
            CapturePublication::Direct,
        )
        .expect_err("incomplete catalog coverage must fail before attachment");
        let error = format!("{error:#}");
        assert!(error.contains("complete Pattern Catalog coverage before attachment"));
        assert!(error.contains("g_names"));
        assert!(!error.contains("target process"));
        assert!(!output.exists());
        let _ = std::fs::remove_dir_all(root);
    }
}
