mod catalog;
mod error;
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
pub fn application(options: Options) -> Result<axum::Router> {
    ensure!(
        options.listen.ip().is_loopback(),
        "serve supports loopback addresses only"
    );
    crate::store::Store::open(&options.database)?;
    model::manifest(&options.manifest)?;
    let artifacts = catalog::artifacts(options.api_directory.as_deref())?;
    let authorities = vec![
        options.listen.to_string(),
        format!("localhost:{}", options.listen.port()),
    ];
    Ok(routes::router(Arc::new(State {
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
