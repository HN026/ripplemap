use std::path::PathBuf;

use clap::{Parser, Subcommand};
use ripplemap::impact;

use super::{adapters, analyze, api, dependencies, health, repositories, serve};

#[derive(Parser)]
#[command(
    version,
    about = "Inspect library impact and repository compatibility from recorded evidence"
)]
pub(super) struct Cli {
    #[arg(long, global = true, default_value = "ripplemap.sqlite3")]
    pub(super) database: PathBuf,
    #[command(subcommand)]
    pub(super) command: Command,
}

#[derive(Subcommand)]
pub(super) enum Command {
    /// Explicitly generate, import or verify semantic index artifacts.
    Index {
        #[command(subcommand)]
        command: super::indexing::Command,
    },
    /// Compare a dependency upgrade in disposable TypeScript/npm workspaces.
    UpgradeCheck(super::upgrade::Upgrade),
    /// Launch the loopback application with bundled investigation screens.
    Serve(serve::Serve),
    /// Explain adapter selection and supported checks without running external tools.
    Adapters {
        #[command(subcommand)]
        command: adapters::Command,
    },
    /// Check compatibility within an explicit dependency or TypeScript profile.
    Health(health::Health),
    /// Compare explicit library APIs and save observed consumer impact.
    Analyze(analyze::Analyze),
    /// Inspect saved analysis evidence.
    Runs {
        #[command(subcommand)]
        command: analyze::Runs,
    },
    /// Extract and resolve supported public API identities.
    Api {
        #[command(subcommand)]
        command: api::Command,
    },
    /// Manage the manifest of registered local repositories.
    Repositories {
        #[command(subcommand)]
        command: repositories::Command,
    },
    /// Inspect and list recorded npm dependency evidence.
    Dependencies {
        #[command(subcommand)]
        command: dependencies::Command,
    },
    /// Atomically import or replace a repository/commit snapshot.
    Ingest {
        #[arg(long)]
        scip: PathBuf,
        #[arg(long)]
        repository: String,
        /// Full Git object ID (40 or 64 hex characters).
        #[arg(long)]
        commit: String,
        /// Successful index-generation time, RFC 3339 with time zone.
        #[arg(long)]
        indexed_at: String,
    },
    /// Look up non-definition occurrences of an exact global SCIP symbol.
    Usages {
        #[arg(long)]
        symbol: String,
        #[arg(long)]
        json: bool,
        /// Maximum displayed references; totals always include every match.
        #[arg(long, default_value_t = impact::DEFAULT_LIMIT, value_parser = clap::value_parser!(u32).range(1..=i64::from(impact::MAX_LIMIT)))]
        limit: u32,
    },
    /// List stored repository/commit snapshots.
    Snapshots {
        #[arg(long)]
        json: bool,
    },
}
