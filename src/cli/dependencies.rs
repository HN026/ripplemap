use std::{
    io,
    path::{Path, PathBuf},
};

use anyhow::Result;
use clap::Subcommand;
use ripplemap::{dependencies, report, repository::RepositoryManifest, store::Store};

#[derive(Subcommand)]
pub(super) enum Command {
    /// Inspect committed npm evidence and attach it to an imported snapshot.
    Scan {
        #[arg(long, default_value = "ripplemap.json")]
        manifest: PathBuf,
        #[arg(long)]
        repository: String,
        #[arg(long)]
        commit: String,
        #[arg(long,default_value="typescript-npm",value_parser=["typescript-npm","go-modules"])]
        adapter: String,
        #[command(flatten)]
        go: super::go::Tools,
        #[arg(long)]
        json: bool,
    },
    /// List recorded dependencies without rereading the checkout.
    List {
        #[arg(long)]
        repository: String,
        #[arg(long)]
        commit: String,
        #[arg(long)]
        json: bool,
    },
}

/**
 * Dispatch committed dependency inspection or read already saved evidence.
 */
pub(super) fn run(database: &Path, command: Command) -> Result<()> {
    let (result, json) = match command {
        Command::Scan {
            manifest,
            repository,
            commit,
            adapter,
            go,
            json,
        } => {
            let manifest = RepositoryManifest::load(&manifest)?;
            let repository = manifest.repository(&repository)?;
            let mut store = Store::open(database)?;
            let value = if adapter == "go-modules" {
                let evidence = go.read(repository, &commit, None)?;
                serde_json::to_value(ripplemap::adapters::gomod::scan(
                    &mut store, repository, &commit, evidence,
                )?)?
            } else {
                serde_json::to_value(dependencies::scan(&mut store, repository, &commit)?)?
            };
            (value, json)
        }
        Command::List {
            repository,
            commit,
            json,
        } => (
            Store::open_read_only(database)?.dependency_record(&repository, &commit)?,
            json,
        ),
    };
    if result.get("format").is_some() {
        let report: ripplemap::adapters::gomod::Dependencies = serde_json::from_value(result)?;
        anyhow::ensure!(
            report.format == "ripplemap.dependencies" && report.format_version == 2,
            "unsupported dependency format"
        );
        report::common::dependencies(&mut io::stdout().lock(), &report, json)
    } else {
        report::dependencies::write(
            &mut io::stdout().lock(),
            &serde_json::from_value(result)?,
            json,
        )
    }
}
