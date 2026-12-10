use anyhow::Result;
use clap::Args;
use ripplemap::{repository::RepositoryManifest, store::Store, upgrade};
use std::{
    path::{Path, PathBuf},
    process::ExitCode,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Args)]
pub(super) struct Upgrade {
    #[arg(long, default_value = "ripplemap.json")]
    manifest: PathBuf,
    #[arg(long)]
    repository: String,
    #[arg(long)]
    commit: String,
    #[arg(long)]
    dependency: String,
    #[arg(long)]
    version: String,
    /// Explicitly authorize package installation in disposable workspaces; lifecycle scripts remain disabled.
    #[arg(long)]
    allow_install: bool,
    /// Explicitly authorize the trusted no-emit TypeScript helper.
    #[arg(long)]
    allow_compiler: bool,
    #[arg(long)]
    compiler_helper: PathBuf,
    #[arg(long, default_value = "node")]
    node: PathBuf,
    #[arg(long, default_value = "npm")]
    npm: PathBuf,
    /// Optional explicitly supplied local candidate tarball, still checked against the requested version.
    #[arg(long)]
    candidate_archive: Option<PathBuf>,
    #[arg(long)]
    offline: bool,
    #[arg(long)]
    analysis_run: Option<i64>,
    #[arg(long,default_value_t=120,value_parser=clap::value_parser!(u32).range(1..=300))]
    timeout_seconds: u32,
    #[arg(long)]
    json: bool,
}

/**
 * Run the shared synchronous preview while Ctrl-C requests process cleanup and a saved cancellation outcome.
 */
pub(super) fn run(database: &Path, args: Upgrade) -> Result<ExitCode> {
    let database = database.to_owned();
    let cancelled = Arc::new(AtomicBool::new(false));
    let signal = cancelled.clone();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(1)
        .enable_all()
        .build()?;
    let json = args.json;
    let result = runtime.block_on(async move {
        let listener = tokio::spawn(async move {
            if tokio::signal::ctrl_c().await.is_ok() {
                signal.store(true, Ordering::Relaxed);
            }
        });
        let task = tokio::task::spawn_blocking(move || -> Result<upgrade::SavedRun> {
            let manifest = RepositoryManifest::load(&args.manifest)?;
            let repository = manifest.repository(&args.repository)?;
            upgrade::check(
                &mut Store::open(&database)?,
                repository,
                upgrade::Request {
                    repository: args.repository,
                    commit: args.commit,
                    dependency: args.dependency,
                    version: args.version,
                    allow_install: args.allow_install,
                    allow_compiler: args.allow_compiler,
                    analysis_run: args.analysis_run,
                },
                &upgrade::Tools {
                    npm: args.npm,
                    node: args.node,
                    helper: args.compiler_helper,
                    candidate_archive: args.candidate_archive,
                    timeout_seconds: args.timeout_seconds,
                    offline: args.offline,
                },
                &cancelled,
            )
        })
        .await;
        listener.abort();
        task?
    })?;
    upgrade::write(&mut std::io::stdout().lock(), &result, json)?;
    Ok(ExitCode::from(result.report.exit_code()))
}
