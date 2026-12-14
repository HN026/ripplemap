mod catalog;
mod error;
mod indexing;
mod model;
mod operations;
mod routes;
mod security;
mod source;
mod upgrade;

use anyhow::{Result, ensure};
pub use model::Options;
use std::{collections::BTreeMap, sync::Arc};

pub(super) struct State {
    indexing: Option<crate::indexing::jobs::Runner>,
    options: Options,
    upgrade: std::sync::Mutex<Option<upgrade::Active>>,
    artifacts: BTreeMap<String, catalog::Artifact>,
    authorities: Vec<String>,
    engine: Arc<tokio::sync::Semaphore>,
    mutation: Arc<tokio::sync::Semaphore>,
}

/**
 * Build the reusable local application router with the same guards used by the CLI server.
 */
pub fn application(mut options: Options) -> Result<axum::Router> {
    ensure!(
        options.listen.ip().is_loopback(),
        "serve supports loopback addresses only"
    );
    if let Some(tools) = options.indexing_tools.as_mut() {
        tools.artifacts = tools.artifacts.canonicalize()?;
        ensure!(
            tools.artifacts.is_dir(),
            "index artifacts root must be an existing directory"
        );
        tools.indexer = tools.indexer.canonicalize()?;
        if tools.node.components().count() > 1 {
            tools.node = tools.node.canonicalize()?;
        }
    }
    crate::store::Store::open(&options.database)?;
    model::manifest(&options.manifest)?;
    let artifacts = catalog::artifacts(options.api_directory.as_deref())?;
    let authorities = vec![
        options.listen.to_string(),
        format!("localhost:{}", options.listen.port()),
    ];
    let indexing = options
        .indexing_tools
        .as_ref()
        .map(|tools| {
            crate::indexing::jobs::Runner::new(
                options.database.clone(),
                options.manifest.clone(),
                tools.clone(),
            )
        })
        .transpose()?;
    Ok(routes::router(Arc::new(State {
        indexing,
        options,
        upgrade: std::sync::Mutex::new(None),
        artifacts,
        authorities,
        engine: Arc::new(tokio::sync::Semaphore::new(4)),
        mutation: Arc::new(tokio::sync::Semaphore::new(1)),
    })))
}

/**
 * Launch the local application with a small runtime while leaving all analysis engines synchronous.
 */
pub fn serve(mut options: Options) -> Result<()> {
    ensure!(
        options.listen.ip().is_loopback(),
        "serve supports loopback addresses only"
    );
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(4)
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        let listener = tokio::net::TcpListener::bind(options.listen).await?;
        let address = listener.local_addr()?;
        options.listen = address;
        let app = application(options)?;
        eprintln!("Ripplemap is available at http://{address} (local only)");
        axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = tokio::signal::ctrl_c().await;
            })
            .await?;
        Ok(())
    })
}
