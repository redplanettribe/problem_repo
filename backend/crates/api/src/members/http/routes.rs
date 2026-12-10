use std::net::SocketAddr;

use axum::extract::rejection::FormRejection;
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Form, Json};
use domain::members::EmailAddress;
use domain::members::application::{self, LoginCodeRequest, LoginCodeSent, SendLoginCodeError};
use time::OffsetDateTime;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::login_cookie::login_token;
use super::login_outcome;
use super::requests::LoginCodeForm;
use super::responses::{CurrentMemberResponse, LoginAttemptResponse};
use super::session_cookie::{cleared_session_cookie, session_token};
use crate::app::AppState;
use crate::http::client::Client;
use crate::http::error::{AppError, ProblemDetails};
// Through the feature's surface, as a handler of any other feature asks for it.
use crate::members::CurrentMember;
use crate::members::infrastructure::{
    self, LoginToken, PgLoginAttemptRepository, PgSessionRepository, issue_login_code,
};

/// The feature's routes, relative to where `app` nests them, with their OpenAPI paths.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(me))
        .routes(routes!(log_out))
        .routes(routes!(send_login_code))
        .routes(routes!(login_attempt))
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

/// Sends a Login code to an email address, then sends the browser to the page that asks for
/// it.
///
/// A plain HTML form posts here, so every answer but a malformed or cross-site request is a
/// `303`. The answer is the same whether or not the address belongs to a Member. When no code
/// is sent, `Location` is `/entrar` with why in the query string: `error=correo` (not an email
/// address), `error=limite&minutos=N` (too many codes for the address or the client; another
/// may be asked for in N minutes) or `error=cerrado` (no code can be sent to anyone right
/// now).
#[utoipa::path(
    post,
    path = "/login/codes",
    tag = "members",
    operation_id = "sendLoginCode",
    request_body(content = LoginCodeForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "A Login code was sent and `Location` is `/entrar/codigo`, with \
                           `aviso=reenviado` when it replaces the code this browser already \
                           had for the address; or none was sent and `Location` is `/entrar` \
                           with an `error`.",
            headers(
                ("Location" = String, description = "The page of the site to show next"),
                (
                    "Set-Cookie" = String,
                    description = "Only when a code was sent: the login cookie, which names \
                                   this browser's login attempt"
                ),
            ),
        ),
        (
            status = BAD_REQUEST,
            description = "The body is not a form",
            body = ProblemDetails,
            content_type = "application/problem+json",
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
async fn send_login_code(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    form: Result<Form<LoginCodeForm>, FormRejection>,
) -> Result<Response, AppError> {
    let Form(form) = form?;
    let Ok(address) = EmailAddress::new(&form.email) else {
        return Ok(login_outcome::invalid_address());
    };
    let client = Client::resolve(peer.ip(), &headers).to_string();
    let token = LoginToken::generate()?;
    let code = issue_login_code()?;
    let request = LoginCodeRequest {
        address,
        client: &client,
        token_hash: token.hash(),
        code,
        code_hash: token.code_hash(code),
        voids: login_token(&headers).map(|earlier| earlier.hash()),
    };
    let attempts = PgLoginAttemptRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let sent =
        application::send_login_code(&attempts, &state.login_code_sender, request, now).await;
    match sent {
        Ok(LoginCodeSent::First) => Ok(login_outcome::code_sent(&token)),
        Ok(LoginCodeSent::Replacement) => Ok(login_outcome::code_sent_again(&token)),
        Err(SendLoginCodeError::TooMany { wait }) => Ok(login_outcome::too_many(wait)),
        Err(SendLoginCodeError::SiteCapReached) => {
            tracing::warn!(
                "the site-wide cap on Login codes is reached: nobody can log in until its \
                 window rolls over"
            );
            Ok(login_outcome::sending_is_closed())
        }
        // The sender logged why. The person is told what they are told at the site-wide cap:
        // try later.
        Err(SendLoginCodeError::NotSent) => Ok(login_outcome::sending_is_closed()),
        Err(SendLoginCodeError::Repository(error)) => Err(error.into()),
    }
}

/// The login attempt of the browser that asks, named by its login cookie.
#[utoipa::path(
    get,
    path = "/login/attempt",
    tag = "members",
    operation_id = "getLoginAttempt",
    security(("loginCookie" = [])),
    responses(
        (status = OK, description = "This browser's login attempt", body = LoginAttemptResponse),
        (
            status = NOT_FOUND,
            description = "This browser has no login attempt",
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
async fn login_attempt(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<LoginAttemptResponse>, AppError> {
    let token = login_token(&headers).ok_or(AppError::NoLoginAttempt)?;
    let email = infrastructure::login_attempt_address(&state.pool, token.hash())
        .await?
        .ok_or(AppError::NoLoginAttempt)?;
    Ok(Json(LoginAttemptResponse { email }))
}
