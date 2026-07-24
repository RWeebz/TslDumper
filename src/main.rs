mod bootstrap;
mod bootstrap_discovery;
mod capture_profile;
mod decrypt;
mod driver;
mod engine;
mod game_version;
#[cfg(test)]
mod gnames_replay;
mod gworld;
mod live_capture;
mod memory;
mod names;
mod objects;
mod offset_generator;
mod pattern_catalog;
mod pe_dumper;
mod pinned_sdk;
mod pipeline_debug;
mod reflection_layout;
mod runtime_offsets;
mod sdk_dump;
#[cfg(test)]
mod sdk_dump_replay;
mod sdk_runtime;
mod sdk_snapshot;
mod sha256;
mod tui;

use anyhow::Context;
use clap::{Args, Parser, Subcommand};
use memory::{AttachedProcess, MemoryTransport, MemoryTuning};
use pe_dumper::PeDumper;
use sdk_snapshot::{RequestedOutputs, SdkSnapshot};
use std::io::IsTerminal;
use std::path::{Component, Path, PathBuf};
use tracing_subscriber::prelude::*;

const DEFAULT_SELECTIONS: &str = "offset-selections.toml";
const DEFAULT_PE_DUMP: &str = "output/TslGame_dump.exe";
const DEFAULT_RUNTIME_SAMPLE_LIMIT: usize = 4_096;
const DEFAULT_RUNTIME_INTERVAL_MS: u64 = 50;

#[derive(Parser, Debug)]
#[command(
    name = "dumper",
    about = "Current-build TslGame SDK dumper and SDK offset generator",
    disable_help_subcommand = true
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Generate the exact-build pinned SDK/dumps, or opt into semantic discovery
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
    /// Curate exact SDK-visible offsets in the full-screen browser
    #[command(name = "offset-generator")]
    OffsetGenerator(OffsetGeneratorArgs),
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
    /// Semantic mode: maximum identities used by each bounded runtime detector
    #[arg(long)]
    runtime_sample_limit: Option<usize>,
    /// Semantic mode: delay between temporal runtime samples in milliseconds
    #[arg(long)]
    runtime_interval_ms: Option<u64>,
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
    /// Semantic mode: rolling offset selection manifest
    #[arg(long)]
    selections: Option<PathBuf>,
    /// Semantic mode: generate after capture without opening the TUI
    #[arg(long)]
    generate: bool,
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
    /// Existing machine-readable SDK index
    #[arg(long, default_value = "output/sdk-index.json")]
    index: PathBuf,
    /// Rolling offset selection manifest
    #[arg(long, default_value = DEFAULT_SELECTIONS)]
    selections: PathBuf,
    /// Generated standalone Rust constants file
    #[arg(long, default_value = "output/offsets.rs")]
    output: PathBuf,
    /// Generate immediately from exact semantic selectors without opening the TUI
    #[arg(long)]
    generate: bool,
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
        args.selections.as_ref().map(|_| "--selections"),
        args.generate.then_some("--generate"),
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
        Some("run" | "sdk-dump" | "pe-dump" | "pattern-catalog" | "offset-generator")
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
    capture_and_emit(&args.capture, &args.pattern_catalog, &output, &index)?;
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
        .context("capture the complete reconstructed image for pinned identity verification")?;
    let captured_module = bootstrap::captured_module_from_image(&pe_image)
        .context("parse the identity-gated pinned module image")?;
    let description = pinned_sdk::CapturedModuleDescription {
        module: &captured_module,
        image_sha256: sha256::digest(&pe_image),
    };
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
    let output = workspace_write_path(&args.capture.output)?;
    let index_path = workspace_write_path(&output.join("sdk-index.json"))?;
    let rust_path = workspace_write_path(&output.join("offsets.rs"))?;
    let selections_path = workspace_write_path(
        args.selections
            .as_deref()
            .unwrap_or_else(|| Path::new(DEFAULT_SELECTIONS)),
    )?;

    let pattern_catalog = args
        .pattern_catalog
        .as_deref()
        .expect("semantic route validation requires the Pattern Catalog");
    let snapshot = capture_and_emit(&args.capture, pattern_catalog, &output, &index_path)?;
    let manifest = offset_generator::load_or_new_manifest(&selections_path)
        .context("load the semantic offset selector manifest after preserving SDK outputs")?;
    if args.generate {
        let provenance_path =
            offset_generator::generate_artifacts(&snapshot, &manifest, &rust_path)?;
        tracing::info!(
            path = %rust_path.display(),
            provenance = %provenance_path.display(),
            "Generated semantic SDK offsets"
        );
        return Ok(());
    }
    if !interactive_terminal() {
        anyhow::bail!(
            "SDK offset review requires an interactive terminal; SDK and index were preserved. Run: dumper offset-generator --index \"{}\" --selections \"{}\" --output \"{}\"",
            index_path.display(),
            selections_path.display(),
            rust_path.display()
        );
    }
    tui::run(snapshot, manifest, selections_path, rust_path)
}

fn run_offset_generator(args: OffsetGeneratorArgs) -> anyhow::Result<()> {
    let selections = workspace_write_path(&args.selections)?;
    let output = workspace_write_path(&args.output)?;
    let index = SdkSnapshot::load(&args.index)?;
    let manifest = offset_generator::load_or_new_manifest(&selections)?;
    if args.generate {
        let provenance_path = offset_generator::generate_artifacts(&index, &manifest, &output)?;
        tracing::info!(
            path = %output.display(),
            provenance = %provenance_path.display(),
            "Generated semantic SDK offsets"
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
    tui::run(index, manifest, selections, output)
}

fn capture_and_emit(
    args: &CaptureArgs,
    pattern_catalog_path: &Path,
    output: &Path,
    index_path: &Path,
) -> anyhow::Result<SdkSnapshot> {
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
    let capture_request =
        capture_profile::CaptureRequest::first_milestone().with_runtime_sampling(runtime_sampling);
    memory::configure_compute_workers(tuning.compute_workers)?;
    let sdk_phase = (|| -> anyhow::Result<_> {
        let attached =
            AttachedProcess::attach(args.memory_transport, &args.process, &args.driver, tuning)
                .context("attach SDK/declaration capture phase")?;
        let module_base = attached.module_base;
        let game_version = game_version::detect_from_memory(&attached.memory, module_base)
            .context("detect live TslGame version metadata")?;
        let captured_module =
            bootstrap::capture_executable_sections(&attached.memory, module_base)?;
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
            let path = output.join("TslGame_dump.exe");
            PeDumper::new(&attached.memory, module_base)
                .dump_to_file(&path)
                .with_context(|| format!("write optional PE dump {}", path.display()))?;
        }
        result.capture.snapshot.emit_with_registries(
            RequestedOutputs {
                cpp_directory: Some(output.to_path_buf()),
                index_path: Some(index_path.to_path_buf()),
            },
            Some(&result.capture.registries),
        )?;
        tracing::info!(
            pid = attached.pid,
            output = %output.display(),
            "SDK and detached JSON emitted; closing the first attachment before runtime discovery"
        );
        Ok((
            result.capture.snapshot,
            result.runtime_handoff,
            result.summary,
            attached.pid,
        ))
    })();
    let (sdk_snapshot, runtime_handoff, summary, first_pid) =
        preserve_capture_failure(sdk_phase, output, CapturePhase::SdkCapture)?;

    drop(sdk_snapshot);
    let runtime_phase = (|| -> anyhow::Result<_> {
        let detached_snapshot = SdkSnapshot::load(index_path)
            .context("reload the emitted SDK JSON before runtime reattachment")?;
        let attached =
            AttachedProcess::attach(args.memory_transport, &args.process, &args.driver, tuning)
                .context("reattach runtime/GWorld discovery phase")?;
        require_same_runtime_process(first_pid, attached.pid)?;
        let captured_module =
            bootstrap::capture_executable_sections(&attached.memory, attached.module_base)?;
        let runtime_snapshot = live_capture::LiveRuntimeCapture::new(
            &attached.memory,
            attached.module_base,
            &captured_module,
            &pattern_catalog,
            detached_snapshot,
            runtime_handoff,
        )
        .capture()?;
        runtime_snapshot
            .write_index(index_path)
            .context("replace the base SDK JSON with completed runtime evidence")?;
        Ok(runtime_snapshot)
    })();
    let runtime_snapshot =
        preserve_capture_failure(runtime_phase, output, CapturePhase::RuntimeReattach)?;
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
        "Two-attachment SDK and runtime capture completed"
    );
    Ok(runtime_snapshot)
}

#[derive(Debug, Clone, Copy)]
enum CapturePhase {
    SdkCapture,
    RuntimeReattach,
}

impl CapturePhase {
    fn stage(self) -> &'static str {
        match self {
            Self::SdkCapture => "sdk_capture",
            Self::RuntimeReattach => "runtime_reattach",
        }
    }

    fn sdk_preserved(self) -> bool {
        matches!(self, Self::RuntimeReattach)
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

fn require_same_runtime_process(sdk_pid: u32, runtime_pid: u32) -> anyhow::Result<()> {
    if sdk_pid != runtime_pid {
        anyhow::bail!(
            "runtime reattachment selected PID {runtime_pid}, but SDK capture used PID {sdk_pid}; refusing stale retained addresses"
        );
    }
    Ok(())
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
    use clap::CommandFactory;

    #[test]
    fn help_exposes_product_and_research_commands() {
        let command = Cli::command();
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
                "offset-generator"
            ]
        );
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
            vec!["dumper", "run", "--selections", "custom.toml"],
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
    fn runtime_reattach_requires_the_sdk_capture_pid() {
        require_same_runtime_process(36544, 36544).unwrap();
        let error = require_same_runtime_process(36544, 40000)
            .expect_err("a different runtime PID would make retained addresses stale")
            .to_string();
        assert!(error.contains("refusing stale retained addresses"));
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
            CapturePhase::RuntimeReattach,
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
            "custom.toml",
        ])
        .unwrap();
        let Commands::Run(generate) = generate.command else {
            panic!("expected run command");
        };
        assert!(generate.generate);
        assert_eq!(generate.selections, Some(PathBuf::from("custom.toml")));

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
                "ignored.toml",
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
            runtime_sample_limit: None,
            runtime_interval_ms: None,
        };

        let index = output.join("sdk-index.json");
        let error = capture_and_emit(&args, &catalog, &output, &index)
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
            runtime_sample_limit: None,
            runtime_interval_ms: None,
        };

        let index = output.join("sdk-index.json");
        let error = capture_and_emit(&args, &catalog, &output, &index)
            .expect_err("incomplete catalog coverage must fail before attachment");
        let error = format!("{error:#}");
        assert!(error.contains("complete Pattern Catalog coverage before attachment"));
        assert!(error.contains("g_names"));
        assert!(!error.contains("target process"));
        assert!(!output.exists());
        let _ = std::fs::remove_dir_all(root);
    }
}
