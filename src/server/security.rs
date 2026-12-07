use super::{State, error::Error};
use axum::{
    extract::{Request, State as ExtractState},
    http::{HeaderValue, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use std::sync::Arc;

/**
 * Restrict requests to configured loopback hosts and same-origin JSON mutation requests.
 */
pub(super) async fn guard(
    ExtractState(state): ExtractState<Arc<State>>,
    request: Request,
    next: Next,
) -> Response {
    let host = request
        .headers()
        .get("host")
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default();
    let allowed = state.authorities.iter().any(|a| a == host);
    let origin_ok = request.headers().get("origin").is_none_or(|o| {
        o.to_str()
            .is_ok_and(|o| state.authorities.iter().any(|a| o == format!("http://{a}")))
    });
    let mutation_ok = request.method() == Method::GET
        || request.method() == Method::HEAD
        || (request.method() == Method::POST
            && request
                .headers()
                .get("x-ripplemap-request")
                .is_some_and(|v| v == "1")
            && request.headers().get("content-type").is_some_and(|v| {
                v.to_str()
                    .is_ok_and(|v| v.split(';').next() == Some("application/json"))
            }));
    let mut response = if !allowed || !origin_ok || !mutation_ok {
        Error(
            StatusCode::FORBIDDEN,
            "Only same-origin local application requests are allowed".into(),
        )
        .into_response()
    } else {
        next.run(request).await
    };
    for (name, value) in [
        (
            "content-security-policy",
            "default-src 'self'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
        ),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        ("cache-control", "no-store"),
    ] {
        response
            .headers_mut()
            .insert(name, HeaderValue::from_static(value));
    }
    response
}
