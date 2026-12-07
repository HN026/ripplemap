use super::{
    State,
    error::{Error, Result},
    model::SourceQuery,
};
use crate::{repository::Revision, store::Store};
use axum::http::StatusCode;
use serde_json::{Value, json};

/**
 * Read a small committed source window from a registered, indexed document only.
 */
pub(super) fn source(state: &State, request: SourceQuery) -> Result<Value> {
    crate::scip::validate_path(&request.path)?;
    super::error::require(request.line > 0, "source line must be one-based")?;
    let manifest = super::model::manifest(&state.options.manifest)?;
    let repository = manifest.repository(&request.repository)?;
    let store = Store::open_read_only(&state.options.database)?;
    let snapshot = store.snapshot(&request.repository, &request.commit)?;
    let encoding = store
        .application_document(&snapshot, &request.path)
        .map_err(|_| {
            Error(
                StatusCode::NOT_FOUND,
                "This path is not an indexed document in the selected snapshot".into(),
            )
        })?;
    let revision = Revision::open(&repository.path, &snapshot.commit)?;
    let path = if revision.prefix.is_empty() {
        request.path.clone()
    } else {
        format!("{}/{}", revision.prefix, request.path)
    };
    let bytes = revision.read(&path)?.ok_or_else(|| {
        Error(
            StatusCode::NOT_FOUND,
            "Committed source is unavailable; no working-tree fallback was used".into(),
        )
    })?;
    super::error::require(bytes.len() <= 1024 * 1024, "source view exceeds 1 MiB")?;
    let text = String::from_utf8(bytes).map_err(|_| {
        Error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "Source is not UTF-8 text".into(),
        )
    })?;
    let start = request.line.saturating_sub(5).max(1);
    let end = request.line.saturating_add(5);
    let lines = text
        .split('\n')
        .enumerate()
        .skip((start - 1) as usize)
        .take((end - start + 1) as usize)
        .map(|(i, text)| json!({"number":i+1,"text":text}))
        .collect::<Vec<_>>();
    super::error::require(
        lines.iter().any(|l| l["number"] == request.line),
        "source line is outside the committed file",
    )?;
    Ok(
        json!({"repository":request.repository,"commit":snapshot.commit,"path":request.path,"line":request.line,"position_encoding":match encoding {1=>"utf-8",2=>"utf-16",3=>"utf-32",_=>"unknown"},"lines":lines}),
    )
}
