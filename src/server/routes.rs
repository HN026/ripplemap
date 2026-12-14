use super::{
    State,
    error::{Error, Result},
    model::*,
};
use axum::{
    Json, Router,
    extract::{
        DefaultBodyLimit, Path, Query, State as ExtractState,
        rejection::{JsonRejection, PathRejection, QueryRejection},
    },
    http::{StatusCode, header},
    response::IntoResponse,
    routing::{get, post},
};
use serde_json::Value;
use std::sync::Arc;

/**
 * Assemble local API routes and fixed embedded assets with one security boundary.
 */
pub(super) fn router(state: Arc<State>) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/assets/app.js", get(javascript))
        .route("/assets/app.css", get(stylesheet))
        .route("/api/catalog", get(catalog))
        .route("/api/index/jobs", get(index_jobs).post(index_submit))
        .route("/api/index/jobs/{id}/cancel", post(index_cancel))
        .route("/api/index/status", post(index_status))
        .route("/api/index/import", post(index_import))
        .route("/api/graph", post(graph))
        .route("/api/upgrade-check", post(upgrade))
        .route("/api/upgrade-check/cancel", post(cancel_upgrade))
        .route("/api/inspect", post(inspect))
        .route("/api/analyze", post(analyze))
        .route("/api/health", post(health))
        .route("/api/runs", get(runs))
        .route("/api/runs/{id}", get(run))
        .route("/api/source", get(source))
        .fallback(|| async {
            Error(
                StatusCode::NOT_FOUND,
                "Unknown local application route".into(),
            )
        })
        .method_not_allowed_fallback(|| async {
            Error(
                StatusCode::METHOD_NOT_ALLOWED,
                "Method is not supported for this route".into(),
            )
        })
        .layer(DefaultBodyLimit::max(8 * 1024 * 1024))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            super::security::guard,
        ))
        .with_state(state)
}

/**
 * Keep synchronous engine work outside the async network worker, with no unbounded job queue.
 */
async fn blocking(
    state: Arc<State>,
    write: bool,
    task: impl FnOnce(&State) -> Result<Value> + Send + 'static,
) -> Result<Json<Value>> {
    let mutation = if write {
        Some(state.mutation.clone().try_acquire_owned().map_err(|_| {
            Error(
                StatusCode::CONFLICT,
                "Another analysis, health or upgrade request is running; retry after it completes"
                    .into(),
            )
        })?)
    } else {
        None
    };
    let permit = state.engine.clone().try_acquire_owned().map_err(|_| {
        Error(
            StatusCode::CONFLICT,
            "Engine busy; wait for the current request and retry".into(),
        )
    })?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let _mutation = mutation;
        task(&state).map(Json)
    })
    .await
    .map_err(|e| {
        Error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Request worker failed: {e}"),
        )
    })?
}

/**
 * Describe startup-allowlisted API artifacts and registered indexed roots.
 */
async fn catalog(ExtractState(state): ExtractState<Arc<State>>) -> Result<Json<Value>> {
    blocking(state, false, |s| {
        super::catalog::catalog(s).map_err(Into::into)
    })
    .await
}
/**
 * Inspect exact selected root evidence without authorizing tool execution.
 */
async fn inspect(
    ExtractState(state): ExtractState<Arc<State>>,
    payload: std::result::Result<Json<SelectionRequest>, JsonRejection>,
) -> Result<Json<Value>> {
    let Json(request) = body(payload)?;
    blocking(state, false, move |s| {
        super::operations::inspect(s, request)
    })
    .await
}
/**
 * Compare explicitly catalogued APIs with the synchronous shared impact engine.
 */
async fn analyze(
    ExtractState(state): ExtractState<Arc<State>>,
    payload: std::result::Result<Json<AnalysisRequest>, JsonRejection>,
) -> Result<Json<Value>> {
    let Json(request) = body(payload)?;
    blocking(state, true, move |s| super::operations::analyze(s, request)).await
}
/**
 * Evaluate selected profiles through the existing mixed-collection health engine.
 */
async fn health(
    ExtractState(state): ExtractState<Arc<State>>,
    payload: std::result::Result<Json<SelectionRequest>, JsonRejection>,
) -> Result<Json<Value>> {
    let Json(request) = body(payload)?;
    blocking(state, true, move |s| super::operations::health(s, request)).await
}
/**
 * Search saved run pages without deriving totals from displayed rows.
 */
async fn runs(
    ExtractState(state): ExtractState<Arc<State>>,
    query: std::result::Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Value>> {
    let Query(q) = query.map_err(|e| Error(StatusCode::BAD_REQUEST, e.body_text()))?;
    blocking(state, false, move |s| {
        crate::store::Store::open_read_only(&s.options.database)?
            .application_runs(q.page, q.per_page, &q.search)
            .map_err(Into::into)
    })
    .await
}
/**
 * Replay a saved run without requiring original working-tree files.
 */
async fn run(
    ExtractState(state): ExtractState<Arc<State>>,
    path: std::result::Result<Path<i64>, PathRejection>,
) -> Result<Json<Value>> {
    let Path(id) = path.map_err(|e| Error(StatusCode::BAD_REQUEST, e.body_text()))?;
    if id <= 0 {
        return Err(Error(
            StatusCode::BAD_REQUEST,
            "Run ID must be positive".into(),
        ));
    }
    blocking(state, false, move |s| super::operations::run(s, id)).await
}
/**
 * Read an exact committed source window subject to registration and indexed-document checks.
 */
async fn source(
    ExtractState(state): ExtractState<Arc<State>>,
    query: std::result::Result<Query<SourceQuery>, QueryRejection>,
) -> Result<Json<Value>> {
    let Query(q) = query.map_err(|e| Error(StatusCode::BAD_REQUEST, e.body_text()))?;
    blocking(state, false, move |s| super::source::source(s, q)).await
}
/**
 * Normalize JSON parser and body-limit errors to the local API error envelope.
 */
fn body<T>(payload: std::result::Result<Json<T>, JsonRejection>) -> Result<Json<T>> {
    payload.map_err(|e| Error(e.status(), e.body_text()))
}
/**
 * Serve the committed frontend shell without exposing the local filesystem.
 */
async fn index() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        include_bytes!("../../frontend/dist/index.html").as_slice(),
    )
}
/**
 * Serve the bundled React application as one fixed asset.
 */
async fn javascript() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        include_bytes!("../../frontend/dist/assets/app.js").as_slice(),
    )
}
/**
 * Serve the bundled stylesheet as one fixed asset.
 */
async fn stylesheet() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        include_bytes!("../../frontend/dist/assets/app.css").as_slice(),
    )
}

/**
 * Expand bounded graph neighbors using the same local origin, JSON and engine-slot guards.
 */
async fn graph(
    ExtractState(state): ExtractState<Arc<State>>,
    payload: std::result::Result<Json<GraphRequest>, JsonRejection>,
) -> Result<Json<Value>> {
    let Json(request) = body(payload)?;
    blocking(state, false, move |s| super::operations::graph(s, request)).await
}

/**
 * Execute an authorized preview through the existing single-mutator engine guard.
 */
async fn upgrade(
    ExtractState(state): ExtractState<Arc<State>>,
    payload: std::result::Result<Json<super::upgrade::Request>, JsonRejection>,
) -> Result<Json<Value>> {
    let Json(request) = body(payload)?;
    blocking(state, true, move |s| super::upgrade::check(s, request)).await
}
/**
 * Deliver cancellation immediately while the preview occupies a blocking worker.
 */
async fn cancel_upgrade(
    ExtractState(state): ExtractState<Arc<State>>,
    payload: std::result::Result<Json<super::upgrade::Cancel>, JsonRejection>,
) -> Result<Json<Value>> {
    let Json(request) = body(payload)?;
    super::upgrade::cancel(&state, request).map(Json)
}

/**
 * Read bounded indexing progress without waiting for an analysis worker.
 */
async fn index_jobs(ExtractState(state): ExtractState<Arc<State>>) -> Result<Json<Value>> {
    super::indexing::list(&state).map(Json)
}
/**
 * Enqueue an authorized request immediately while external generation runs on its single worker.
 */
async fn index_submit(
    ExtractState(state): ExtractState<Arc<State>>,
    payload: std::result::Result<Json<crate::indexing::Request>, JsonRejection>,
) -> Result<impl IntoResponse> {
    let Json(request) = body(payload)?;
    Ok((
        StatusCode::ACCEPTED,
        Json(super::indexing::submit(&state, request)?),
    ))
}
/**
 * Cancel one opaque job without waiting for the occupied indexing worker.
 */
async fn index_cancel(
    ExtractState(state): ExtractState<Arc<State>>,
    path: std::result::Result<Path<String>, PathRejection>,
    payload: std::result::Result<Json<super::indexing::Empty>, JsonRejection>,
) -> Result<Json<Value>> {
    let _ = body(payload)?;
    let Path(id) = path.map_err(|e| Error(StatusCode::BAD_REQUEST, e.body_text()))?;
    super::indexing::cancel(&state, &id).map(Json)
}
/**
 * Verify working input freshness in a bounded read slot without running external tools.
 */
async fn index_status(
    ExtractState(state): ExtractState<Arc<State>>,
    payload: std::result::Result<Json<super::indexing::Selection>, JsonRejection>,
) -> Result<Json<Value>> {
    let Json(request) = body(payload)?;
    blocking(state, false, move |s| super::indexing::status(s, request)).await
}
/**
 * Transactionally import an explicit completed bundle under the existing single-mutator guard.
 */
async fn index_import(
    ExtractState(state): ExtractState<Arc<State>>,
    payload: std::result::Result<Json<super::indexing::Import>, JsonRejection>,
) -> Result<Json<Value>> {
    let Json(request) = body(payload)?;
    blocking(state, true, move |s| super::indexing::import(s, request)).await
}
