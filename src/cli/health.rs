use anyhow::{Result, ensure};
use clap::{ArgGroup, Args};
use ripplemap::{
    analysis::{Consumer, ConsumerManifest},
    api,
    health::{self, Compiler, Options},
    report,
    repository::RepositoryManifest,
    store::Store,
};
use std::{
    io,
    path::{Path, PathBuf},
    process::ExitCode,
};

#[derive(Args)]
#[command(group(ArgGroup::new("target").required(true).args(["repository", "selection"])))]
pub(super) struct Health {
    #[arg(long, default_value = "ripplemap.json")]
    manifest: PathBuf,
    #[arg(long, requires = "commit", conflicts_with = "selection")]
    repository: Option<String>,
    #[arg(long, requires = "repository", conflicts_with = "selection")]
    commit: Option<String>,
    /// Check an explicit selection of registered repositories and commits (same format as analyze consumers).
    #[arg(long, conflicts_with_all = ["repository", "commit"])]
    selection: Option<PathBuf>,
    #[arg(long)]
    json: bool,
    #[arg(long,default_value="typescript-npm",value_parser=["typescript-npm","go-modules","auto"])]
    adapter: String,
    /// Explicitly enable an offline Go build; requires --go and cached dependencies.
    #[arg(long, requires = "go")]
    go_compiler: bool,
    /// Include exact-symbol reference edges in an automatic collection report.
    #[arg(long)]
    symbol: Option<String>,
    #[command(flatten)]
    go: super::go::Tools,
    #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u32).range(0..=36500))]
    max_index_age_days: u32,
    #[arg(long, default_value_t = 100, value_parser = clap::value_parser!(u32).range(1..=1000))]
    limit: u32,
    /// Explicitly authorize running this trusted TypeScript helper, with no install or project scripts.
    #[arg(long)]
    compiler_helper: Option<PathBuf>,
    #[arg(long, requires = "compiler_helper")]
    node: Option<PathBuf>,
    #[arg(long, requires = "compiler_helper", value_parser = clap::value_parser!(u32).range(1..=300))]
    compiler_timeout_seconds: Option<u32>,
}

/**
 * Validate the explicit repository selection and run the selected health profile.
 */
pub(super) fn run(database: &Path, args: Health) -> Result<ExitCode> {
    let manifest = RepositoryManifest::load(&args.manifest)?;
    let selected = selection(&manifest, &args)?;
    match args.adapter.as_str() {
        "auto" => automatic(database, &manifest, selected, args),
        "go-modules" => go(database, &manifest, selected, args),
        _ => typescript(database, &manifest, selected, args),
    }
}

/**
 * Validate exact registered targets consistently before any ecosystem check executes.
 */
fn selection(manifest: &RepositoryManifest, args: &Health) -> Result<Vec<Consumer>> {
    let selected = if let Some(path) = &args.selection {
        api::files::read(path)?
    } else {
        ConsumerManifest {
            schema_version: 1,
            consumers: vec![Consumer {
                repository: args.repository.clone().unwrap(),
                commit: args.commit.clone().unwrap(),
            }],
        }
    };
    Ok(ripplemap::collection::validate_selection(manifest, &selected)?.consumers)
}

/**
 * Run mixed collection health with explicit independent compiler authorization.
 */
fn automatic(
    database: &Path,
    manifest: &RepositoryManifest,
    selected: Vec<Consumer>,
    args: Health,
) -> Result<ExitCode> {
    ensure!(
        args.go.evidence.is_none() && args.go.write_evidence.is_none(),
        "Collection health uses stored dependency evidence; import Go evidence with dependencies scan first"
    );
    ensure!(
        args.go.go.is_none() || args.go_compiler,
        "Collection health --go requires explicit --go-compiler"
    );
    let options = ripplemap::collection::HealthOptions {
        max_index_age_days: args.max_index_age_days,
        limit: args.limit,
        typescript_compiler: args.compiler_helper.map(|helper| Compiler {
            node: args.node.unwrap_or_else(|| "node".into()),
            helper,
            timeout_seconds: args.compiler_timeout_seconds.unwrap_or(60),
        }),
        go_compiler: if args.go_compiler {
            Some(args.go.options(None)?)
        } else {
            None
        },
    };
    let mut store = Store::open(database)?;
    let run = ripplemap::collection::check(
        &mut store,
        manifest,
        &ConsumerManifest {
            schema_version: 1,
            consumers: selected,
        },
        &options,
        args.symbol.as_deref(),
    )?;
    report::collection::saved(&mut io::stdout().lock(), &run, args.json)?;
    Ok(ExitCode::from(run.report.status.unwrap().exit_code()))
}

/**
 * Preserve the explicit single-root Go profile and version-two output.
 */
fn go(
    database: &Path,
    manifest: &RepositoryManifest,
    selected: Vec<Consumer>,
    args: Health,
) -> Result<ExitCode> {
    ensure!(args.symbol.is_none(), "--symbol requires --adapter auto");

    anyhow::ensure!(
        selected.len() == 1,
        "This Go health workflow currently selects one registered package root"
    );
    anyhow::ensure!(
        args.compiler_helper.is_none() && args.node.is_none(),
        "Go health does not accept TypeScript helper options"
    );
    let target = &selected[0];
    let mut store = Store::open(database)?;
    let run = ripplemap::adapters::gomod::check(
        &mut store,
        manifest.repository(&target.repository)?,
        &target.commit,
        &ripplemap::adapters::gomod::HealthOptions {
            max_index_age_days: args.max_index_age_days,
            limit: args.limit,
            compiler: if args.go_compiler {
                Some(args.go.options(None)?)
            } else {
                None
            },
        },
    )?;
    report::common::health(&mut io::stdout().lock(), &run, args.json)?;
    Ok(ExitCode::from(run.report.status.exit_code()))
}

/**
 * Preserve default TypeScript health profiles and their version-one collection output.
 */
fn typescript(
    database: &Path,
    manifest: &RepositoryManifest,
    selected: Vec<Consumer>,
    args: Health,
) -> Result<ExitCode> {
    ensure!(args.symbol.is_none(), "--symbol requires --adapter auto");
    ensure!(
        !args.go_compiler
            && args.go.go.is_none()
            && args.go.evidence.is_none()
            && args.go.write_evidence.is_none()
            && args.go.go_module_cache.is_none()
            && args.go.go_timeout_seconds == 60,
        "Go options require --adapter go-modules or auto and an explicitly enabled Go compiler"
    );
    let options = Options {
        max_index_age_days: args.max_index_age_days,
        limit: args.limit,
        compiler: args.compiler_helper.map(|helper| Compiler {
            node: args.node.unwrap_or_else(|| PathBuf::from("node")),
            helper,
            timeout_seconds: args.compiler_timeout_seconds.unwrap_or(60),
        }),
    };
    let store = Store::open_read_only(database)?;
    let mut reports = Vec::new();
    for selection in selected {
        reports.push(health::check(
            &store,
            manifest.repository(&selection.repository)?,
            &selection.commit,
            &options,
        )?);
    }
    let status = reports
        .iter()
        .map(|r| r.status)
        .max()
        .unwrap_or(health::Status::Unknown);
    report::health::write(&mut io::stdout().lock(), status, &reports, args.json)?;
    Ok(ExitCode::from(status.exit_code()))
}
