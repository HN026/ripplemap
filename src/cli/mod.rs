mod adapters;
mod analyze;
mod api;
mod args;
mod dependencies;
mod health;
mod indexing;
mod ingest;
mod repositories;
mod serve;
mod snapshots;
mod upgrade;
mod usages;

use anyhow::Result;
use clap::Parser;
use ripplemap::store::SnapshotInput;

use args::{Cli, Command};

/**
 * Parse CLI arguments and dispatch the selected command with its exit semantics.
 */
pub fn run() -> Result<std::process::ExitCode> {
    let cli = Cli::parse();
    match cli.command {
        Command::Index { command } => return indexing::run(&cli.database, command),
        Command::Serve(args) => serve::run(&cli.database, args),
        Command::Adapters { command } => adapters::run(command),
        Command::UpgradeCheck(args) => return upgrade::run(&cli.database, args),
        Command::Health(args) => return health::run(&cli.database, args),
        Command::Analyze(args) => return analyze::run(&cli.database, args),
        Command::Runs { command } => analyze::runs(&cli.database, command),
        Command::Api { command } => api::run(&cli.database, command),
        Command::Repositories { command } => repositories::run(&cli.database, command),
        Command::Dependencies { command } => dependencies::run(&cli.database, command),
        Command::Ingest {
            scip,
            repository,
            commit,
            indexed_at,
        } => ingest::run(
            &cli.database,
            &scip,
            SnapshotInput {
                repository,
                commit,
                indexed_at,
            },
        ),
        Command::Usages {
            symbol,
            json,
            limit,
        } => usages::run(&cli.database, &symbol, json, limit),
        Command::Snapshots { json } => snapshots::run(&cli.database, json),
    }?;
    Ok(std::process::ExitCode::SUCCESS)
}
mod go;
