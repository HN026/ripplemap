use super::{
    State,
    error::{Error, Result},
};
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub(super) struct Active {
    id: String,
    cancelled: Arc<AtomicBool>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Request {
    id: String,
    input: crate::upgrade::Request,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Cancel {
    id: String,
}
struct Guard<'a>(&'a State);
impl Drop for Guard<'_> {
    /**
     * Release the active cancellation handle after success, failure or unwinding.
     */
    fn drop(&mut self) {
        if let Ok(mut active) = self.0.upgrade.lock() {
            active.take();
        }
    }
}

/**
 * Dispatch through startup-allowlisted tools; requests cannot supply filesystem or executable paths.
 */
pub(super) fn check(state: &State, request: Request) -> Result<Value> {
    super::error::require(
        !request.id.is_empty()
            && request.id.len() <= 64
            && request
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-'),
        "invalid preview cancellation ID",
    )?;
    let tools = state.options.upgrade_tools.as_ref().ok_or_else(|| {
        Error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Upgrade tools were not configured at server startup".into(),
        )
    })?;
    let cancelled = Arc::new(AtomicBool::new(false));
    {
        let mut active = state.upgrade.lock().map_err(|_| {
            Error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "Upgrade state unavailable".into(),
            )
        })?;
        if active.is_some() {
            return Err(Error(
                StatusCode::CONFLICT,
                "Another upgrade preview is active".into(),
            ));
        }
        *active = Some(Active {
            id: request.id,
            cancelled: cancelled.clone(),
        });
    }
    let _guard = Guard(state);
    let manifest = super::model::manifest(&state.options.manifest)?;
    let repository = manifest.repository(&request.input.repository)?;
    let run = crate::upgrade::check(
        &mut crate::store::Store::open(&state.options.database)?,
        repository,
        request.input,
        tools,
        &cancelled,
    )?;
    Ok(serde_json::to_value(run).map_err(anyhow::Error::from)?)
}

/**
 * Cancel only the matching active preview without waiting for a blocking engine slot.
 */
pub(super) fn cancel(state: &State, request: Cancel) -> Result<Value> {
    let active = state.upgrade.lock().map_err(|_| {
        Error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Upgrade state unavailable".into(),
        )
    })?;
    let active = active
        .as_ref()
        .filter(|a| a.id == request.id)
        .ok_or_else(|| {
            Error(
                StatusCode::NOT_FOUND,
                "No active upgrade with this ID".into(),
            )
        })?;
    active.cancelled.store(true, Ordering::Relaxed);
    Ok(json!({"id":request.id,"cancellation_requested":true}))
}
