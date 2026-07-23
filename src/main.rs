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
mod pipeline_debug;
mod reflection_layout;
mod runtime_offsets;
mod sdk_dump;
#[cfg(test)]
mod sdk_dump_replay;
mod sdk_runtime;
mod sdk_snapshot;
mod tui;

use anyhow::Context;
use clap::{Args, Parser, Subcommand};
use memory::{AttachedProcess, MemoryTransport, MemoryTuning};
use offset_generator::SelectionManifest;
use pe_dumper::PeDumper;
use sdk_snapshot::{RequestedOutputs, SdkSnapshot};
use std::io::IsTerminal;
use std::path::{Component, Path, PathBuf};
use tracing_subscriber::prelude::*;

const DEFAULT_SELECTIONS: &str = "offset-selections.toml";
const DEFAULT_PE_DUMP: &str = "output/TslGame_dump.exe";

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
    /// Generate the SDK and index, then generate or review selected offsets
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
struct LiveArgs {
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
    /// Closed, validated current-invocation Pattern Catalog
    #[arg(long)]
    pattern_catalog: PathBuf,
    /// Also reconstruct TslGame_dump.exe in the output directory
    #[arg(long)]
    dump_pe: bool,
}

#[derive(Args, Debug, Clone)]
struct SdkDumpArgs {
    #[command(flatten)]
    live: LiveArgs,
    /// Also write the machine-readable SDK index to this path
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
enum ReviewDecision {
    Generate,
    Review,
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
    let output = workspace_write_path(&args.live.output)?;
    let index = args
        .sdk_index
        .as_deref()
        .map(workspace_write_path)
        .transpose()?;
    capture_and_emit(&args.live, &output, index.as_deref())?;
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
    let output = workspace_write_path(&args.output)?;
    let index_path = workspace_write_path(&output.join("sdk-index.json"))?;
    let rust_path = workspace_write_path(&output.join("offsets.rs"))?;
    let selections_path = workspace_write_path(Path::new(DEFAULT_SELECTIONS))?;

    let snapshot = capture_and_emit(&args, &output, Some(&index_path))?;
    let manifest = offset_generator::load_or_new_manifest(&selections_path)
        .context("load the semantic offset selector manifest after preserving SDK outputs")?;
    match review_decision(&snapshot, &manifest) {
        ReviewDecision::Generate => {
            let provenance_path = offset_generator::save_and_generate(
                &snapshot,
                &manifest,
                &selections_path,
                &rust_path,
            )?;
            tracing::info!(
                path = %rust_path.display(),
                provenance = %provenance_path.display(),
                "Generated semantic SDK offsets"
            );
            Ok(())
        }
        ReviewDecision::Review if interactive_terminal() => {
            tui::run(snapshot, manifest, selections_path, rust_path)
        }
        ReviewDecision::Review => anyhow::bail!(
            "SDK offset review requires an interactive terminal; SDK and index were preserved. Run: dumper offset-generator --index \"{}\" --selections \"{}\" --output \"{}\"",
            index_path.display(),
            selections_path.display(),
            rust_path.display()
        ),
    }
}

fn run_offset_generator(args: OffsetGeneratorArgs) -> anyhow::Result<()> {
    let selections = workspace_write_path(&args.selections)?;
    let output = workspace_write_path(&args.output)?;
    let index = SdkSnapshot::load(&args.index)?;
    let manifest = offset_generator::load_or_new_manifest(&selections)?;
    if args.generate {
        let provenance_path =
            offset_generator::save_and_generate(&index, &manifest, &selections, &output)?;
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
    args: &LiveArgs,
    output: &Path,
    index_path: Option<&Path>,
) -> anyhow::Result<SdkSnapshot> {
    let pattern_catalog = pattern_catalog::ValidatedPatternCatalog::load(&args.pattern_catalog)
        .with_context(|| {
            format!(
                "load and validate Pattern Catalog before attachment: {}",
                args.pattern_catalog.display()
            )
        })?;
    pattern_catalog
        .require_capture_coverage()
        .context("require complete Pattern Catalog coverage before attachment")?;
    std::fs::create_dir_all(output)
        .with_context(|| format!("create SDK output directory {}", output.display()))?;
    let tuning = MemoryTuning::default();
    tuning.validate()?;
    memory::configure_compute_workers(tuning.compute_workers)?;
    let attached =
        AttachedProcess::attach(args.memory_transport, &args.process, &args.driver, tuning)?;
    let module_base = attached.module_base;
    let game_version = game_version::detect_from_memory(&attached.memory, module_base)
        .context("detect live TslGame version metadata")?;
    let captured_module = bootstrap::capture_executable_sections(&attached.memory, module_base)?;
    let result = live_capture::LiveCapture::new(
        &attached.memory,
        module_base,
        &captured_module,
        &pattern_catalog,
        capture_profile::CaptureRequest::first_milestone(),
        game_version,
        attached.tuning,
    )
    .capture()?;
    for diagnostic in &result.capture.diagnostics {
        tracing::debug!(diagnostic, "Reflection metadata omission");
    }
    require_dumpable_snapshot(&result.capture.snapshot, &result.summary)?;

    result.capture.snapshot.emit_with_registries(
        RequestedOutputs {
            cpp_directory: Some(output.to_path_buf()),
            index_path: index_path.map(Path::to_path_buf),
        },
        Some(&result.capture.registries),
    )?;
    if args.dump_pe {
        let path = output.join("TslGame_dump.exe");
        PeDumper::new(&attached.memory, module_base)
            .dump_to_file(&path)
            .with_context(|| format!("write optional PE dump {}", path.display()))?;
    }
    tracing::info!(
        gnames_chunk_size = format!("0x{:X}", result.summary.configured_gnames_chunk_size),
        names_reported = result.summary.names_reported,
        names_accepted = result.summary.names_accepted,
        names_empty = result.summary.names_empty,
        names_invalid = result.summary.names_invalid,
        names_invalid_mapping = result.summary.names_invalid_mapping,
        names_non_resident = result.summary.names_non_resident,
        names_partial = result.summary.names_partial,
        names_mapping_changed = result.summary.names_mapping_changed,
        names_transport_failed = result.summary.names_transport_failed,
        names_unreadable = result.summary.names_unreadable,
        names_undecodable = result.summary.names_undecodable,
        objects_reported = result.summary.objects_reported,
        objects_accepted = result.summary.objects_accepted,
        objects_empty = result.summary.objects_empty,
        objects_invalid = result.summary.objects_invalid,
        objects_invalid_mapping = result.summary.objects_invalid_mapping,
        objects_non_resident = result.summary.objects_non_resident,
        objects_partial = result.summary.objects_partial,
        objects_mapping_changed = result.summary.objects_mapping_changed,
        objects_transport_failed = result.summary.objects_transport_failed,
        objects_unreadable = result.summary.objects_unreadable,
        objects_undecodable = result.summary.objects_undecodable,
        reflection_omissions = result.summary.reflection_omissions,
        sdk_packages = result.capture.snapshot.packages.len(),
        output = %output.display(),
        "SDK dump completed"
    );
    Ok(result.capture.snapshot)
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

fn review_decision(index: &SdkSnapshot, manifest: &SelectionManifest) -> ReviewDecision {
    if manifest.reflection.is_empty() {
        return ReviewDecision::Review;
    }
    if offset_generator::classify_manifest(index, manifest)
        .iter()
        .all(offset_generator::SelectionResolution::can_generate)
    {
        ReviewDecision::Generate
    } else {
        ReviewDecision::Review
    }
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
    use crate::sdk_snapshot::{
        AggregateKind, BoundaryKind, NormalizedType, SDK_INDEX_SCHEMA_VERSION, SdkAggregate,
        SdkPackage, SdkProperty, SdkSelector,
    };
    use clap::CommandFactory;
    use std::collections::BTreeMap;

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
    fn catalog_is_explicit_and_flat_live_options_select_run() {
        let default = Cli::try_parse_from(normalized_args([
            "dumper",
            "--pattern-catalog",
            "reviewed.yaml",
        ]))
        .unwrap();
        assert!(matches!(default.command, Commands::Run(_)));
        let flat = Cli::try_parse_from(normalized_args([
            "dumper",
            "--memory-transport",
            "driver",
            "--dump-pe",
            "--pattern-catalog",
            "reviewed.yaml",
        ]))
        .unwrap();
        assert!(matches!(flat.command, Commands::Run(_)));
        assert!(Cli::try_parse_from(normalized_args(["dumper"])).is_err());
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
    fn empty_or_non_unchanged_selections_require_review() {
        let index = SdkSnapshot::default();
        assert_eq!(
            review_decision(&index, &SelectionManifest::default()),
            ReviewDecision::Review
        );
    }

    #[test]
    fn exact_selectors_generate_without_numeric_acceptance_but_missing_selectors_require_review() {
        let index = SdkSnapshot {
            schema_version: SDK_INDEX_SCHEMA_VERSION,
            provenance: sdk_snapshot::test_provenance("v1", 1, 2),
            packages: BTreeMap::from([(
                "Engine".into(),
                SdkPackage {
                    classes: vec![SdkAggregate {
                        kind: AggregateKind::Class,
                        package: "Engine".into(),
                        name: "Actor".into(),
                        cpp_name: "AActor".into(),
                        super_cpp_name: None,
                        super_size: 0,
                        size: 0x100,
                        alignment: 8,
                        properties: vec![SdkProperty {
                            name: "RootComponent".into(),
                            cpp_type: "USceneComponent*".into(),
                            offset: 0x20,
                            element_size: 8,
                            array_dim: 1,
                            size: 8,
                            flags: 0,
                            bool_mask: None,
                            normalized_type: NormalizedType {
                                boundary: BoundaryKind::UObjectReference,
                                target: None,
                            },
                        }],
                        functions: vec![],
                    }],
                    ..SdkPackage::default()
                },
            )]),
            bootstrap_discoveries: vec![],
            runtime_discoveries: vec![],
        };
        let mut manifest = SelectionManifest {
            schema_version: offset_generator::SELECTION_SCHEMA_VERSION,
            profile: crate::capture_profile::OutputProfile::FirstMilestone,
            reflection: vec![offset_generator::ReflectionSelection {
                name: "ROOT_COMPONENT".into(),
                selector: offset_generator::ReflectionSelector::ExactPath {
                    path: vec![SdkSelector {
                        package: "Engine".into(),
                        owner_kind: AggregateKind::Class,
                        owner: "Actor".into(),
                        property: "RootComponent".into(),
                    }],
                },
            }],
        };

        assert_eq!(review_decision(&index, &manifest), ReviewDecision::Generate);
        let offset_generator::ReflectionSelector::ExactPath { path } =
            &mut manifest.reflection[0].selector
        else {
            unreachable!()
        };
        path[0].property = "Missing".into();
        assert_eq!(review_decision(&index, &manifest), ReviewDecision::Review);
    }

    #[test]
    fn workspace_boundary_rejects_parent_escape() {
        assert!(workspace_write_path(Path::new("../reference/TslDumper")).is_err());
        assert!(workspace_write_path(Path::new("output/offsets.rs")).is_ok());
    }

    #[test]
    fn production_capture_does_not_consume_embedded_bootstrap_authority() {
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
                "production capture still consumes forbidden static authority: {forbidden}"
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
    fn production_capture_routes_only_through_the_validated_catalog_and_livecapture() {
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
                "production capture still bypasses LiveCapture through {forbidden}"
            );
        }
        assert!(capture.contains("ValidatedPatternCatalog::load"));
        assert!(capture.contains("live_capture::LiveCapture::new"));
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
        let args = LiveArgs {
            memory_transport: MemoryTransport::Process,
            driver: "127.0.0.1:9095".into(),
            process: "must-not-attach.exe".into(),
            output: output.clone(),
            pattern_catalog: catalog,
            dump_pe: false,
        };

        let error = capture_and_emit(&args, &output, None)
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
        let args = LiveArgs {
            memory_transport: MemoryTransport::Process,
            driver: "127.0.0.1:9095".into(),
            process: "must-not-attach.exe".into(),
            output: output.clone(),
            pattern_catalog: catalog,
            dump_pe: false,
        };

        let error = capture_and_emit(&args, &output, None)
            .expect_err("incomplete catalog coverage must fail before attachment");
        let error = format!("{error:#}");
        assert!(error.contains("complete Pattern Catalog coverage before attachment"));
        assert!(error.contains("g_names"));
        assert!(!error.contains("target process"));
        assert!(!output.exists());
        let _ = std::fs::remove_dir_all(root);
    }
}
