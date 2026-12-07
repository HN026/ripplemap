use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

pub struct Error(pub StatusCode, pub String);
pub type Result<T> = std::result::Result<T, Error>;

impl From<anyhow::Error> for Error {
    /**
     * Return contextual engine validation failures without mixing diagnostics into successful JSON.
     */
    fn from(error: anyhow::Error) -> Self {
        Self(StatusCode::UNPROCESSABLE_ENTITY, format!("{error:#}"))
    }
}

impl IntoResponse for Error {
    /**
     * Keep all API failure responses in one documented JSON envelope.
     */
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error":{"message":self.1}}))).into_response()
    }
}

/**
 * Reject invalid application inputs using the same structured validation envelope.
 */
pub(super) fn require(condition: bool, message: &str) -> Result<()> {
    if !condition {
        return Err(Error(StatusCode::UNPROCESSABLE_ENTITY, message.into()));
    }
    Ok(())
}
