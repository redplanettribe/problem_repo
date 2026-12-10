use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use domain::members::application;
use time::OffsetDateTime;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::responses::CurrentMemberResponse;
use super::session_cookie::{cleared_session_cookie, session_token};
use crate::app::AppState;
use crate::http::error::{AppError, ProblemDetails};
// Through the feature's surface, as a handler of any other feature asks for it.
use crate::members::CurrentMember;
use crate::members::infrastructure::{self, PgSessionRepository};

/// The feature's routes, relative to where `app` nests them, with their OpenAPI paths.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(me))
        .routes(routes!(log_out))
}

/// The Member who is logged in.
#[utoipa::path(
    get,
    path = "/me",
    tag = "members",
    operation_id = "getCurrentMember",
    security(("sessionCookie" = [])),
    responses(
        (status = OK, description = "The current Member", body = CurrentMemberResponse),
        (
            status = UNAUTHORIZED,
            description = "Nobody is logged in",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn me(
    State(state): State<AppState>,
    CurrentMember(member): CurrentMember,
) -> Result<Json<CurrentMemberResponse>, AppError> {
    let email = infrastructure::login_email(&state.pool, member.id()).await?;
    Ok(Json(CurrentMemberResponse::new(&member, email)))
}

/// Logs the Member out of this device only, then sends the browser to the home page.
///
/// A plain HTML form posts here. It answers the same when nobody is logged in, so "Salir"
/// pressed on a page rendered before the session ended still lands on the home page.
#[utoipa::path(
    post,
    path = "/session/logout",
    tag = "members",
    operation_id = "logOut",
    security((), ("sessionCookie" = [])),
    responses(
        (
            status = SEE_OTHER,
            description = "Logged out. The session cookie is cleared and `Location` is `/`.",
            headers(
                ("Location" = String, description = "Always `/`"),
                ("Set-Cookie" = String, description = "Clears the session cookie"),
            ),
        ),
        (
            status = FORBIDDEN,
            description = "The request did not come from the site itself",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn log_out(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, AppError> {
    if let Some(token) = session_token(&headers) {
        let sessions = PgSessionRepository::new(&state.pool);
        let now = OffsetDateTime::now_utc();
        if let Some(member_id) = application::log_out(&sessions, token.hash(), now).await? {
            tracing::info!(%member_id, "a Member logged out");
        }
    }
    let logged_out = (
        StatusCode::SEE_OTHER,
        [
            (header::LOCATION, "/".to_owned()),
            (header::SET_COOKIE, cleared_session_cookie()),
        ],
    );
    Ok(logged_out.into_response())
}
