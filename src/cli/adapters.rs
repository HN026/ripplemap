use anyhow::Result;
use clap::Subcommand;
use ripplemap::{
    adapters,
    repository::{RepositoryManifest, Revision},
};
use std::{
    io::{self, Write},
    path::PathBuf,
};

#[derive(Subcommand)]
pub(super) enum Command {
    /// Report construct-level support without executing a helper or indexer.
    List {
        #[arg(long)]
        json: bool,
    },
    /// Select an adapter from committed package markers or explicit configuration.
    Detect {
        #[arg(long, default_value = "ripplemap.json")]
        manifest: PathBuf,
        #[arg(long)]
        repository: String,
        #[arg(long)]
        commit: String,
        #[arg(long)]
        adapter: Option<String>,
        #[arg(long)]
        json: bool,
    },
}

/**
 * Explain available support or exact-revision detection without opening the database.
 */
pub(super) fn run(command: Command) -> Result<()> {
    let mut output = io::stdout().lock();
    match command {
        Command::List { json } => {
            let reports = adapters::capabilities();
            if json {
                serde_json::to_writer_pretty(&mut output, &reports)?;
                writeln!(output)?;
            } else {
                for report in reports {
                    writeln!(output, "{}", report.adapter.id())?;
                    for capability in report.capabilities {
                        writeln!(
                            output,
                            "  {} [{:?}]: {}",
                            capability.operation, capability.support, capability.construct
                        )?;
                        if let Some(reason) = capability.reason {
                            writeln!(output, "    {reason}")?;
                        }
                    }
                }
            }
        }
        Command::Detect {
            manifest,
            repository,
            commit,
            adapter,
            json,
        } => {
            let manifest = RepositoryManifest::load(&manifest)?;
            let repository = manifest.repository(&repository)?;
            let revision = Revision::open(&repository.path, &commit)?;
            let selected = adapters::select(&revision, adapter.as_deref())?;
            if json {
                serde_json::to_writer_pretty(&mut output, &selected)?;
                writeln!(output)?;
            } else {
                writeln!(
                    output,
                    "{} at {:?} commit {}: {}",
                    selected.adapter.id(),
                    selected.package_root,
                    selected.commit,
                    selected.reason
                )?;
            }
        }
    }
    Ok(())
}
