use clap::Args;
use std::{
    net::SocketAddr,
    path::{Path, PathBuf},
};

#[derive(Args)]
pub(super) struct Serve {
    #[arg(long, default_value = "ripplemap.json")]
    manifest: PathBuf,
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
