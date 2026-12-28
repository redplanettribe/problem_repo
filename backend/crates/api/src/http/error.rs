//! Every API error is an RFC 9457 Problem Details response (`application/problem+json`).

use axum::Json;
use axum::extract::rejection::{FormRejection, QueryRejection};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use domain::problems::PostKind;
use serde::Serialize;
use utoipa::ToSchema;

use crate::randomness::NoRandomness;

/// The `target` of this module's events, kept from before it moved into `http` so log queries
/// and `RUST_LOG` directives naming `api::error` keep matching.
const TARGET: &str = "api::error";

/// What a client is told about a failure that is the server's: nothing of its cause.
const SERVER_ERROR_DETAIL: &str = "The server could not complete the request.";

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// The request is malformed; the message is shown to the client.
    #[error("{0}")]
    BadRequest(String),
    /// A state-changing request that did not come from the site itself (ADR 0011).
    #[error("the request did not come from this site")]
    CrossSite,
    /// The route needs a **Member** and nobody is logged in: the request carries no session
    /// cookie, or one whose session has ended (ADR 0011).
    #[error("nobody is logged in")]
    Unauthorized,
    /// The request's `__Host-login` cookie names no login attempt: there is none, or it names
    /// one this browser has since replaced (ADR 0012).
    #[error("this browser has no login attempt")]
    NoLoginAttempt,
    #[error("no route matches the request")]
    NotFound,
    /// No visible **Problem** has the number asked for, or what was asked for is not a number
    /// one could have (ADR 0018). Said the same way for every case, so a **Hidden** Problem
    /// looks as if it never existed.
    #[error("no Problem has this number")]
    NoProblem,
    /// No visible **Solution** has the number asked for, said as [`AppError::NoProblem`] is.
    #[error("no Solution has this number")]
    NoSolution,
    /// No **Comment** the reader sees has the number asked for, or what was asked for is not a
    /// number one could have. Said the same way for every case, one under a **Hidden** **Post**
    /// included, so what is not visible looks as if it was never written (ADR 0029).
    #[error("no Comment has this number")]
    NoComment,
    /// No **Member** has the **Username** asked for, whether nobody ever picked it, its Member
    /// left the site, or it could not be one. Said the same way for every case, so a Member who
    /// left looks as if they never existed (ADR 0021).
    #[error("no Member has this Username")]
    NoMember,
    /// No **Category** has the slug a list was narrowed by.
    #[error("no Category has this slug")]
    NoCategory,
    /// No visible post of a list's kind carries the **Tag** the list was narrowed by, or what was
    /// asked for could not be one. Said the same way for a Tag never used, refused, merged away
    /// or carried only by **Hidden** posts, so a Tag taken down looks as if it never existed.
    #[error("no {} carries this Tag", .0.term())]
    NoTag(PostKind),
    #[error("the method is not allowed on this route")]
    MethodNotAllowed,
    /// Logged in detail, answered generically.
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    /// A use case's port failed. The adapter logged the detail; it is answered generically.
    #[error("the repository failed")]
    Repository,
    /// The store of pictures failed, or lacks an object a row names (ADR 0024). Logged with
    /// the key where it was found; answered generically, as a failure that a repair of the
    /// store, not the request, ends.
    #[error("the store of pictures failed")]
    StoreUnavailable,
    /// The operating system supplied no random bytes for a token or a **Login code**. Logged
    /// where it failed; answered generically.
    #[error("the system could not supply random bytes")]
    NoRandomness,
}

impl From<NoRandomness> for AppError {
    fn from(_: NoRandomness) -> Self {
        Self::NoRandomness
    }
}

impl From<QueryRejection> for AppError {
    fn from(rejection: QueryRejection) -> Self {
        Self::BadRequest(rejection.body_text())
    }
}

/// A form that cannot be read is a malformed request: 400, where axum's own answer would be
/// 415 or 422 in plain text.
impl From<FormRejection> for AppError {
    fn from(rejection: FormRejection) -> Self {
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
                    SERVER_ERROR_DETAIL.to_owned(),
                )
            }
            Self::Repository | Self::NoRandomness => (
                StatusCode::INTERNAL_SERVER_ERROR,
                SERVER_ERROR_DETAIL.to_owned(),
            ),
            Self::StoreUnavailable => (
                StatusCode::SERVICE_UNAVAILABLE,
                SERVER_ERROR_DETAIL.to_owned(),
            ),
            Self::BadRequest(detail) => (StatusCode::BAD_REQUEST, detail),
            other @ Self::Unauthorized => (StatusCode::UNAUTHORIZED, other.to_string()),
            other @ Self::CrossSite => (StatusCode::FORBIDDEN, other.to_string()),
            other @ (Self::NotFound
            | Self::NoLoginAttempt
            | Self::NoProblem
            | Self::NoSolution
            | Self::NoComment
            | Self::NoMember
            | Self::NoCategory
            | Self::NoTag(_)) => (StatusCode::NOT_FOUND, other.to_string()),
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
