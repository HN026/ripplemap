mod extract;
use std::{
    io,
    path::{Path, PathBuf},
};

use anyhow::Result;
use clap::Subcommand;
use ripplemap::{api, impact, report, store::Store};

#[derive(Subcommand)]
pub(super) enum Command {
    /// Extract explicitly selected public API compiler evidence.
    Extract(Box<extract::Extract>),
    /// Map an exact consumer declaration symbol through an API artifact.
    Resolve {
        #[arg(long)]
        api: PathBuf,
        #[arg(long)]
        consumer_repository: String,
        #[arg(long)]
        consumer_commit: String,
        #[arg(long)]
        symbol: String,
        #[arg(long)]
        json: bool,
        #[arg(long, default_value_t = impact::DEFAULT_LIMIT, value_parser = clap::value_parser!(u32).range(1..=i64::from(impact::MAX_LIMIT)))]
        limit: u32,
    },
    /// Check one public contract identity across two explicitly supplied API artifacts.
    Bridge {
        #[arg(long)]
        base: PathBuf,
        #[arg(long)]
        head: PathBuf,
        #[arg(long)]
        export: String,
        #[arg(long)]
        json: bool,
    },
}

/**
 * Dispatch explicit API extraction, consumer resolution, or cross-version binding.
 */
pub(super) fn run(database: &Path, command: Command) -> Result<()> {
    let store = Store::open_read_only(database)?;
    match command {
        Command::Extract(args) => extract::run(&store, *args)?,
        Command::Resolve {
            api: path,
            consumer_repository,
            consumer_commit,
            symbol,
            json,
            limit,
        } => {
            let value: serde_json::Value = api::files::read(&path)?;
            if value.get("format").is_some() {
                let consumer = store.snapshot(&consumer_repository, &consumer_commit)?;
                let resolved = api::resolve_common(
                    &store,
                    &serde_json::from_value(value)?,
                    &consumer,
                    &symbol,
                    limit,
                )?;
                if json {
                    serde_json::to_writer_pretty(&mut io::stdout().lock(), &resolved)?;
                    println!();
                } else {
                    println!("{:?}: {}", resolved.status, resolved.explanation);
                    if let Some(usages) = resolved.usages {
                        report::usages(&mut io::stdout().lock(), &usages, false)?;
                    }
                }
                return Ok(());
            }
            let snapshot: api::ApiSnapshot = serde_json::from_value(value)?;
            let consumer = store.snapshot(&consumer_repository, &consumer_commit)?;
            let resolution = api::resolve(&store, &snapshot, &consumer, &symbol, limit)?;
            report::api::resolution(&mut io::stdout().lock(), &resolution, json)?;
        }
        Command::Bridge {
            base,
            head,
            export,
            json,
        } => {
            let before: serde_json::Value = api::files::read(&base)?;
            let after: serde_json::Value = api::files::read(&head)?;
            if before.get("format").is_some() || after.get("format").is_some() {
                let bridged = api::bridge_common(
                    &store,
                    &serde_json::from_value(before)?,
                    &serde_json::from_value(after)?,
                    &export,
                )?;
                if json {
                    serde_json::to_writer_pretty(&mut io::stdout().lock(), &bridged)?;
                    println!();
                } else {
                    println!("{}: {}", bridged["status"], bridged["explanation"]);
                }
                return Ok(());
            }
            let base = serde_json::from_value(before)?;
            let head = serde_json::from_value(after)?;
            let bridge = api::bridge(&store, &base, &head, &export)?;
            report::api::bridge(&mut io::stdout().lock(), &bridge, json)?;
        }
    }
    Ok(())
}
