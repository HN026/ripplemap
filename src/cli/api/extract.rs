use anyhow::{Context, Result};
use clap::Args;
use ripplemap::{api, repository::RepositoryManifest, store::Store};
use std::path::PathBuf;

#[derive(Args)]
pub(crate) struct Extract {
    #[arg(long, default_value = "ripplemap.json")]
    manifest: PathBuf,
    #[arg(long)]
    repository: String,
    #[arg(long)]
    commit: String,
    #[arg(long, required_if_eq("adapter", "typescript-npm"))]
    declarations_repository: Option<String>,
    #[arg(long, required_if_eq("adapter", "typescript-npm"))]
    source_entry: Option<String>,
    /// Trusted compiler-helper file; runs explicitly, never an indexer or project script.
    #[arg(long, required_if_eq("adapter", "typescript-npm"))]
    helper: Option<PathBuf>,
    #[arg(long, default_value="typescript-npm", value_parser=["typescript-npm","go-modules"])]
    adapter: String,
    #[arg(long)]
    package_version: Option<String>,
    #[command(flatten)]
    go: super::super::go::Tools,
    #[arg(long, default_value = "node")]
    node: PathBuf,
    /// Atomically written only after extraction and validation succeed.
    #[arg(long)]
    output: PathBuf,
}

/**
 * Extract explicitly selected compiler evidence and atomically publish a validated API.
 */
pub(super) fn run(store: &Store, args: Extract) -> Result<()> {
    let Extract {
        manifest,
        repository,
        commit,
        declarations_repository,
        source_entry,
        helper,
        adapter,
        package_version,
        go,
        node,
        output,
    } = args;
    let manifest = RepositoryManifest::load(&manifest)?;
    let repository = manifest.repository(&repository)?;
    if adapter == "go-modules" {
        anyhow::ensure!(
            declarations_repository.is_none() && source_entry.is_none(),
            "Go extraction supports the root package and does not accept TypeScript entry/declaration options"
        );
        let tool = go.read(repository, &commit, helper.as_deref())?;
        let snapshot = ripplemap::adapters::gomod::bind(
            store,
            repository,
            &commit,
            package_version
                .as_deref()
                .context("Go API extraction requires --package-version")?,
            tool,
        )?;
        api::files::write(&output, &snapshot)?;
        eprintln!("Wrote version-two Go API evidence to {}", output.display());
        return Ok(());
    }
    anyhow::ensure!(
        go.go.is_none()
            && go.evidence.is_none()
            && go.write_evidence.is_none()
            && package_version.is_none(),
        "Go tool options require --adapter go-modules"
    );
    let snapshot = api::extract(
        store,
        repository,
        &commit,
        declarations_repository
            .as_deref()
            .context("missing declaration repository")?,
        source_entry.as_deref().context("missing source entry")?,
        &node,
        helper
            .as_deref()
            .context("missing trusted TypeScript helper")?,
    )?;
    api::files::write(&output, &snapshot)?;
    eprintln!(
        "Wrote API evidence to {} ({} public export records).",
        output.display(),
        snapshot.mappings.len()
    );
    Ok(())
}
