use anyhow::Result;
use clap::{Args, Subcommand};
use ripplemap::{indexing, repository::RepositoryManifest, store::Store};
use std::{
    path::{Path, PathBuf},
    process::ExitCode,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Subcommand)]
pub(super) enum Command {
    /// Generate an artifact without importing it; dependencies must already be installed.
    Generate(Generate),
    /// Validate and transactionally import an existing artifact, without executing tools.
    Import {
        #[arg(long)]
        artifact: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Verify live inputs against an imported generation receipt, without executing tools.
    Status(Selection),
}
#[derive(Args)]
pub(super) struct Selection {
    #[arg(long, default_value = "ripplemap.json")]
    manifest: PathBuf,
    #[arg(long)]
    repository: String,
    #[arg(long)]
    commit: String,
    #[arg(long)]
    json: bool,
}
#[derive(Args)]
pub(super) struct Generate {
    #[command(flatten)]
    selection: Selection,
    /// Existing output directory outside the indexed Git checkout.
    #[arg(long)]
    artifacts: PathBuf,
    /// Explicit trusted scip-typescript 0.6.2 JavaScript entry point.
    #[arg(long)]
    indexer: PathBuf,
    #[arg(long, default_value = "node")]
    node: PathBuf,
    /// Authorize this external indexer invocation; no dependency installation is performed.
    #[arg(long)]
    allow_indexer: bool,
    #[arg(long)]
    force: bool,
    #[arg(long, default_value_t=120, value_parser=clap::value_parser!(u32).range(1..=300))]
    timeout_seconds: u32,
}

/**
 * Dispatch explicit artifact generation, transactional import or read-only freshness verification.
 */
pub(super) fn run(database: &Path, command: Command) -> Result<ExitCode> {
    match command {
        Command::Generate(args) => generate(database, args),
        Command::Import { artifact, json } => {
            let run = indexing::import(&mut Store::open(database)?, &artifact)?;
            indexing::write(&mut std::io::stdout().lock(), &run, json)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Status(args) => {
            let manifest = RepositoryManifest::load(&args.manifest)?;
            let status = indexing::status(
                database,
                manifest.repository(&args.repository)?,
                &args.commit,
            )?;
            if args.json {
                println!("{}", serde_json::to_string_pretty(&status)?);
            } else {
                println!(
                    "{} @ {}: {}\n{}",
                    serde_json::to_string(&status.repository)?,
                    status.commit,
                    status.status,
                    status.reason
                );
            }
            Ok(ExitCode::from(if status.status == "current" {
                0
            } else {
                4
            }))
        }
    }
}

/**
 * Keep engine execution synchronous while forwarding Ctrl-C to its bounded process runner.
 */
fn generate(database: &Path, args: Generate) -> Result<ExitCode> {
    let database = database.to_owned();
    let json = args.selection.json;
    let cancelled = Arc::new(AtomicBool::new(false));
    let signal = cancelled.clone();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(1)
        .enable_all()
        .build()?;
    let run = runtime.block_on(async move {
        let listener = tokio::spawn(async move {
            if tokio::signal::ctrl_c().await.is_ok() {
                signal.store(true, Ordering::Relaxed);
            }
        });
        let task = tokio::task::spawn_blocking(move || -> Result<indexing::SavedRun> {
            let manifest = RepositoryManifest::load(&args.selection.manifest)?;
            let repository = manifest.repository(&args.selection.repository)?;
            indexing::generate(
                &database,
                repository,
                indexing::Request {
                    repository: args.selection.repository,
                    commit: args.selection.commit,
                    allow_indexer: args.allow_indexer,
                    force: args.force,
                },
                &indexing::Tools {
                    node: args.node,
                    indexer: args.indexer,
                    artifacts: args.artifacts,
                    timeout_seconds: args.timeout_seconds,
                },
                &cancelled,
                &|stage| eprintln!("Index generation: {stage}"),
            )
        })
        .await;
        listener.abort();
        task?
    })?;
    indexing::write(&mut std::io::stdout().lock(), &run, json)?;
    Ok(ExitCode::from(run.report.exit_code()))
}
