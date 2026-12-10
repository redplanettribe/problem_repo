//! Every API error is an RFC 9457 Problem Details response (`application/problem+json`).

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use utoipa::ToSchema;

/// The `target` of this module's events, kept from before it moved into `http` so log queries
/// and `RUST_LOG` directives naming `api::error` keep matching.
const TARGET: &str = "api::error";

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// The request is malformed; the message is shown to the client.
    #[error("{0}")]
    BadRequest(String),
    /// A state-changing request that did not come from the site itself (ADR 0011).
    #[error("the request did not come from this site")]
    CrossSite,
    #[error("no route matches the request")]
    NotFound,
    #[error("the method is not allowed on this route")]
    MethodNotAllowed,
    /// Logged in detail, answered generically.
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

impl From<QueryRejection> for AppError {
    fn from(rejection: QueryRejection) -> Self {
        Self::BadRequest(rejection.body_text())
    }
}

/// An RFC 9457 problem with the `about:blank` type, so `title` is the HTTP status phrase.
#[derive(Serialize, ToSchema)]
pub struct ProblemDetails {
    /// Always `about:blank`.
    #[serde(rename = "type")]
    kind: &'static str,
    /// The HTTP status phrase.
    title: &'static str,
    status: u16,
    /// What went wrong, for the client.
    detail: String,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, detail) = match self {
            Self::Database(error) => {
                tracing::error!(target: TARGET, %error, "database error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "The server could not complete the request.".to_owned(),
                )
            }
            Self::BadRequest(detail) => (StatusCode::BAD_REQUEST, detail),
            other @ Self::CrossSite => (StatusCode::FORBIDDEN, other.to_string()),
            other @ Self::NotFound => (StatusCode::NOT_FOUND, other.to_string()),
            other @ Self::MethodNotAllowed => (StatusCode::METHOD_NOT_ALLOWED, other.to_string()),
        };
        let body = ProblemDetails {
            kind: "about:blank",
            title: status.canonical_reason().unwrap_or_default(),
            status: status.as_u16(),
            detail,
        };
        let mut response = (status, Json(body)).into_response();
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );
        response
    }
}

/// The router's fallback for paths no route matches.
pub async fn not_found() -> AppError {
    AppError::NotFound
}

/// The router's fallback for a matched path with an unsupported method.
pub async fn method_not_allowed() -> AppError {
    AppError::MethodNotAllowed
}
