use clap::Args;
use std::{
    net::SocketAddr,
    path::{Path, PathBuf},
};

#[derive(Args)]
pub(super) struct Serve {
    #[arg(long, default_value = "ripplemap.json")]
    manifest: PathBuf,
    /// Enable explicitly authorized generation through this trusted scip-typescript entry point.
    #[arg(long, requires = "index_artifacts")]
    indexer: Option<PathBuf>,
    #[arg(long, requires = "indexer")]
    index_artifacts: Option<PathBuf>,
    #[arg(long, default_value = "node")]
    index_node: PathBuf,
    #[arg(long, default_value_t=120, value_parser=clap::value_parser!(u32).range(1..=300))]
    index_timeout_seconds: u32,
    /// Allow this trusted npm binary for explicitly authorized disposable upgrade checks.
    #[arg(long, requires = "upgrade_helper")]
    upgrade_npm: Option<PathBuf>,
    #[arg(long, requires = "upgrade_npm")]
    upgrade_helper: Option<PathBuf>,
    #[arg(long, default_value = "node")]
    upgrade_node: PathBuf,
    #[arg(long, requires = "upgrade_npm")]
    upgrade_offline: bool,
    /// Explicit trusted local candidate tarball for offline previews; the requested package/version is still validated.
    #[arg(long, requires = "upgrade_npm")]
    upgrade_candidate_archive: Option<PathBuf>,
    /// Explicit directory of pre-extracted public API JSON artifacts, loaded at startup.
    #[arg(long)]
    api_directory: Option<PathBuf>,
    #[arg(long, default_value = "127.0.0.1:7837")]
    listen: SocketAddr,
    /// Make this trusted helper available for explicit TypeScript compiler opt-in in the UI.
    #[arg(long)]
    compiler_helper: Option<PathBuf>,
    #[arg(long, requires = "compiler_helper")]
    node: Option<PathBuf>,
    /// Make this trusted Go binary available for explicit offline compiler opt-in in the UI.
    #[arg(long)]
    go: Option<PathBuf>,
    #[arg(long, requires = "go")]
    go_module_cache: Option<PathBuf>,
}

/**
 * Pass explicit local resources and trusted tools to the reusable application server.
 */
pub(super) fn run(database: &Path, args: Serve) -> anyhow::Result<()> {
    ripplemap::server::serve(ripplemap::server::Options {
        database: database.into(),
        indexing_tools: args.indexer.map(|indexer| ripplemap::indexing::Tools {
            indexer,
            node: args.index_node,
            artifacts: args.index_artifacts.unwrap(),
            timeout_seconds: args.index_timeout_seconds,
        }),
        upgrade_tools: args.upgrade_npm.map(|npm| ripplemap::upgrade::Tools {
            npm,
            node: args.upgrade_node,
            helper: args.upgrade_helper.unwrap(),
            candidate_archive: args.upgrade_candidate_archive,
            timeout_seconds: 120,
            offline: args.upgrade_offline,
        }),
        manifest: args.manifest,
        api_directory: args.api_directory,
        listen: args.listen,
        typescript_compiler: args
            .compiler_helper
            .map(|helper| ripplemap::health::Compiler {
                node: args.node.unwrap_or_else(|| "node".into()),
                helper,
                timeout_seconds: 60,
            }),
        go_compiler: args.go.map(|go| ripplemap::adapters::gomod::Options {
            go,
            helper: None,
            module_cache: args.go_module_cache,
            timeout_seconds: 60,
        }),
    })
}
