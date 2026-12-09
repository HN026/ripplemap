use super::{
    State,
    error::{Error, Result},
    model::{AnalysisRequest, SelectionRequest},
};
use crate::{analysis, collection, store::Store};
use axum::http::StatusCode;
use serde_json::{Value, json};

/**
 * Compare catalogued exact API artifacts through the same analysis functions as the CLI.
 */
pub(super) fn analyze(state: &State, request: AnalysisRequest) -> Result<Value> {
    let get = |id: &str| {
        state
            .artifacts
            .get(id)
            .map(|a| a.value.clone())
            .ok_or_else(|| {
                Error(
                    StatusCode::BAD_REQUEST,
                    format!("Unknown API snapshot {id:?}; select an explicitly loaded artifact"),
                )
            })
    };
    let base = get(&request.base)?;
    let head = get(&request.head)?;
    let mut store = Store::open(&state.options.database)?;
    let options = analysis::Options {
        limit: request.limit,
        max_index_age_days: request.max_index_age_days,
    };
    let result = if base.get("format").is_some() || head.get("format").is_some() {
        serde_json::to_value(analysis::common::analyze(
            &mut store,
            serde_json::from_value(base).map_err(anyhow::Error::from)?,
            serde_json::from_value(head).map_err(anyhow::Error::from)?,
            request.consumers,
            options,
        )?)
    } else {
        serde_json::to_value(analysis::analyze(
            &mut store,
            serde_json::from_value(base).map_err(anyhow::Error::from)?,
            serde_json::from_value(head).map_err(anyhow::Error::from)?,
            request.consumers,
            options,
        )?)
    }
    .map_err(anyhow::Error::from)?;
    Ok(result)
}

/**
 * Run only explicitly enabled, startup-configured compiler profiles through collection health.
 */
pub(super) fn health(state: &State, request: SelectionRequest) -> Result<Value> {
    let manifest = super::model::manifest(&state.options.manifest)?;
    let typescript_compiler = if request.typescript_compiler {
        Some(state.options.typescript_compiler.clone().ok_or_else(|| {
            Error(
                StatusCode::BAD_REQUEST,
                "TypeScript compiler was not configured at server startup".into(),
            )
        })?)
    } else {
        None
    };
    let go_compiler = if request.go_compiler {
        Some(state.options.go_compiler.clone().ok_or_else(|| {
            Error(
                StatusCode::BAD_REQUEST,
                "Go compiler was not configured at server startup".into(),
            )
        })?)
    } else {
        None
    };
    let mut store = Store::open(&state.options.database)?;
    Ok(serde_json::to_value(collection::check(
        &mut store,
        &manifest,
        &request.selection,
        &collection::HealthOptions {
            max_index_age_days: request.max_index_age_days,
            limit: request.limit,
            typescript_compiler,
            go_compiler,
        },
        None,
    )?)
    .map_err(anyhow::Error::from)?)
}

/**
 * Inspect committed mixed-root evidence without executing any compiler or helper.
 */
pub(super) fn inspect(state: &State, request: SelectionRequest) -> Result<Value> {
    super::error::require(
        !request.typescript_compiler && !request.go_compiler,
        "Inspection cannot enable compiler checks",
    )?;
    let manifest = super::model::manifest(&state.options.manifest)?;
    let store = Store::open_read_only(&state.options.database)?;
    Ok(serde_json::to_value(collection::inspect(
        &store,
        &manifest,
        &request.selection,
        request.max_index_age_days,
        request.limit,
        None,
    )?)
    .map_err(anyhow::Error::from)?)
}

/**
 * Return a saved report without executing its old checks or requiring its old checkout.
 */
pub(super) fn run(state: &State, id: i64) -> Result<Value> {
    let store = Store::open_read_only(&state.options.database)?;
    let report = store
        .run_record(id)
        .map_err(|e| Error(StatusCode::NOT_FOUND, format!("{e:#}")))?;
    Ok(json!({"id":id,"report":report}))
}

/**
 * Page a shared evidence graph without rerunning saved analyses, compilers or indexers.
 */
pub(super) fn graph(state: &State, request: super::model::GraphRequest) -> Result<Value> {
    let store = Store::open_read_only(&state.options.database)?;
    let view = match request.source {
        super::model::GraphSource::Collection {
            selection,
            max_index_age_days,
        } => {
            super::error::require(
                request.query.mode == crate::graph::Mode::Dependency,
                "Collection inventory supports dependency mode; impact and health require an exact saved run",
            )?;
            let manifest = super::model::manifest(&state.options.manifest)?;
            let report = collection::inspect(
                &store,
                &manifest,
                &selection,
                max_index_age_days,
                1000,
                None,
            )?;
            crate::graph::from_collection(&report, request.query.mode)?
        }
        super::model::GraphSource::Run { id } => {
            let report = store
                .run_record(id)
                .map_err(|e| Error(StatusCode::NOT_FOUND, format!("{e:#}")))?;
            crate::graph::from_saved(report, request.query.mode)?
        }
    };
    let page = view.page(&request.query)?;
    if request
        .dataset
        .as_ref()
        .is_some_and(|expected| expected != &page.dataset)
    {
        return Err(Error(
            StatusCode::CONFLICT,
            "Evidence changed during expansion. Reload the graph to use one consistent dataset."
                .into(),
        ));
    }
    Ok(serde_json::to_value(page).map_err(anyhow::Error::from)?)
}
