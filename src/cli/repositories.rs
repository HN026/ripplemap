use std::{
    io::{self, Write},
    path::PathBuf,
};

use anyhow::Result;
use clap::{Args, Subcommand};
use ripplemap::repository::RepositoryManifest;

#[derive(Subcommand)]
pub(super) enum Command {
    /// Register an explicit local Git checkout or workspace path. Does not index it.
    Register {
        #[arg(long, default_value = "ripplemap.json")]
        manifest: PathBuf,
        #[arg(long)]
        repository: String,
        #[arg(long)]
        path: PathBuf,
    },
    /// Inspect exact selected package roots and their recorded evidence relationships.
    Inspect(Inspect),
    /// List repositories included in a repository manifest.
    List {
        #[arg(long, default_value = "ripplemap.json")]
        manifest: PathBuf,
        #[arg(long)]
        json: bool,
    },
}

#[derive(Args)]
pub(super) struct Inspect {
    #[arg(long, default_value = "ripplemap.json")]
    manifest: PathBuf,
    /// Exact registered-root selections, using the analyze consumer manifest format.
    #[arg(long)]
    selection: PathBuf,
    /// Include exact static-reference edges for this raw SCIP identity.
    #[arg(long)]
    symbol: Option<String>,
    #[arg(long, default_value_t = 100, value_parser = clap::value_parser!(u32).range(1..=1000))]
    limit: u32,
    #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u32).range(0..=36500))]
    max_index_age_days: u32,
    #[arg(long)]
    json: bool,
}

/**
 * Dispatch repository registration or display the validated local collection.
 */
pub(super) fn run(database: &std::path::Path, command: Command) -> Result<()> {
    match command {
        Command::Inspect(args) => {
            let manifest = RepositoryManifest::load(&args.manifest)?;
            let selected = ripplemap::api::files::read(&args.selection)?;
            let store = ripplemap::store::Store::open_read_only(database)?;
            let report = ripplemap::collection::inspect(
                &store,
                &manifest,
                &selected,
                args.max_index_age_days,
                args.limit,
                args.symbol.as_deref(),
            )?;
            ripplemap::report::collection::write(&mut io::stdout().lock(), &report, args.json)?;
        }
        Command::Register {
            manifest,
            repository,
            path,
        } => {
            RepositoryManifest::register(&manifest, &repository, &path)?;
            eprintln!(
                "Registered {repository:?} in {}. No index was generated.",
                manifest.display()
            );
        }
        Command::List { manifest, json } => {
            let manifest = RepositoryManifest::load(&manifest)?;
            let mut out = io::stdout().lock();
            if json {
                serde_json::to_writer_pretty(&mut out, &manifest)?;
                writeln!(out)?;
            } else {
                for repository in manifest.repositories {
                    writeln!(
                        out,
                        "{} | {}",
                        serde_json::to_string(&repository.id)?,
                        serde_json::to_string(&repository.path)?
                    )?;
                }
            }
        }
    }
    Ok(())
}
