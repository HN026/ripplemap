use super::{
    State,
    error::{Error, Result},
};
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Selection {
    repository: String,
    commit: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Import {
    artifact_id: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Empty {}

/**
 * Require startup-configured generation tools before accepting or cancelling work.
 */
fn runner(state: &State) -> Result<&crate::indexing::jobs::Runner> {
    state.indexing.as_ref().ok_or_else(|| {
        Error(
            StatusCode::CONFLICT,
            "Index generation tools were not configured at server startup".into(),
        )
    })
}
/**
 * Return only bounded summaries; saved run inspection owns full command output and provenance.
 */
pub(super) fn list(state: &State) -> Result<Value> {
    Ok(
        json!({"jobs":state.indexing.as_ref().map(|r|r.list()).transpose()?.unwrap_or_default(),"capacity":4,"active_limit":1}),
    )
}
/**
 * Validate registration and explicit authorization before allocating a waiting slot.
 */
pub(super) fn submit(state: &State, request: crate::indexing::Request) -> Result<Value> {
    let worker = runner(state)?;
    super::error::require(
        request.allow_indexer,
        "Explicit indexer authorization is required",
    )?;
    super::model::manifest(&state.options.manifest)?.repository(&request.repository)?;
    crate::repository::validate_commit(&request.commit)?;
    let job = worker
        .submit(request)
        .map_err(|e| Error(StatusCode::CONFLICT, format!("{e:#}")))?;
    Ok(serde_json::to_value(job).map_err(anyhow::Error::from)?)
}
/**
 * Cancel an exact job ID without accepting a filesystem path or process identifier.
 */
pub(super) fn cancel(state: &State, id: &str) -> Result<Value> {
    crate::indexing::artifact::validate_id(id)?;
    runner(state)?.cancel(id)?;
    Ok(json!({"id":id,"cancellation_requested":true}))
}
/**
 * Compare an exact registered snapshot with its live working inputs without invoking an indexer.
 */
pub(super) fn status(state: &State, request: Selection) -> Result<Value> {
    let manifest = super::model::manifest(&state.options.manifest)?;
    let repository = manifest.repository(&request.repository)?;
    Ok(serde_json::to_value(crate::indexing::status(
        &state.options.database,
        repository,
        &request.commit,
    )?)
    .map_err(anyhow::Error::from)?)
}
/**
 * Resolve an opaque artifact beneath the configured root and explicitly import it atomically.
 */
pub(super) fn import(state: &State, request: Import) -> Result<Value> {
    let tools = state.options.indexing_tools.as_ref().ok_or_else(|| {
        Error(
            StatusCode::CONFLICT,
            "Index artifact directory was not configured at server startup".into(),
        )
    })?;
    let root = tools
        .artifacts
        .canonicalize()
        .map_err(anyhow::Error::from)?;
    let directory = crate::indexing::artifact::directory(&root, &request.artifact_id)?;
    let artifact =
        crate::indexing::artifact::read(&directory, &std::sync::atomic::AtomicBool::new(false))?;
    super::model::manifest(&state.options.manifest)?.repository(&artifact.repository)?;
    Ok(serde_json::to_value(crate::indexing::import(
        &mut crate::store::Store::open(&state.options.database)?,
        &directory,
    )?)
    .map_err(anyhow::Error::from)?)
}
