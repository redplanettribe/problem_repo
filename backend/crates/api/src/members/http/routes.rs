use std::net::SocketAddr;

use axum::extract::rejection::FormRejection;
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, header};
use axum::response::{IntoResponse, Response};
use axum::{Form, Json};
use domain::members::application::{
    self, AcceptPrivacyNoticeError, BecameMember, BecomeMemberError, CodeCheck, CodeChecked,
    ConsentRequest, LoginAttemptRepository, LoginCodeRequest, LoginCodeSent, MembershipRequest,
    PrivacyNoticeAccepted, SendLoginCodeError,
};
use domain::members::{EmailAddress, LoginCode, LoginDestination, MemberId};
use time::OffsetDateTime;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use super::login_cookie::login_token;
use super::login_outcome;
use super::requests::{ConsentForm, LoginCodeForm, MembershipForm, TypedLoginCodeForm};
use super::responses::{CurrentMemberResponse, LoginAttemptResponse};
use super::session_cookie::{cleared_session_cookie, session_token};
use crate::app::AppState;
use crate::http::client::Client;
use crate::http::error::{AppError, ProblemDetails};
use crate::http::redirect::see_other;
use crate::members::infrastructure::{
    self, LoginToken, PgLoginAttemptRepository, PgMemberRepository, PgSessionRepository,
    SessionToken, issue_login_code,
};
// Through the feature's surface, as a handler of any other feature asks for it.
use crate::members::{CONSENT_VERSION, CurrentMember};

/// The feature's routes, relative to where `app` nests them, with their OpenAPI paths.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(me))
        .routes(routes!(log_out))
        .routes(routes!(send_login_code))
        .routes(routes!(login_attempt))
        .routes(routes!(check_login_code))
        .routes(routes!(become_member))
        .routes(routes!(cancel_pending_login))
        .routes(routes!(accept_privacy_notice))
        .routes(routes!(leave_the_site))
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
    let cookie = [(header::SET_COOKIE, cleared_session_cookie())];
    Ok((cookie, see_other("/".to_owned())).into_response())
}

/// Sends a Login code to an email address, then sends the browser to the page that asks for
/// it.
///
/// A plain HTML form posts here, so every answer but a malformed or cross-site request is a
/// `303`. The answer is the same whether or not the address belongs to a Member. When no code
/// is sent, `Location` is `/entrar` with why in the query string: `error=correo` (not an email
/// address), `error=limite&minutos=N` (too many codes for the address or the client; another
/// may be asked for in N minutes) or `error=cerrado` (no code can be sent to anyone right
/// now), then `&destino=` and the destination when the form gave one on the list, so the form
/// passes it on again. A destination on the list is kept with the login attempt, and the
/// person is returned to it once logged in; any other is ignored.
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
    // Off the list is ignored, never refused: the person still logs in, and lands home.
    let destination = form
        .destination
        .as_deref()
        .and_then(LoginDestination::from_code);
    let Ok(address) = EmailAddress::new(&form.email) else {
        return Ok(login_outcome::invalid_address(destination));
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
        destination,
    };
    let attempts = PgLoginAttemptRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let sent = application::send_login_code(&attempts, &state.email_sender, request, now).await;
    match sent {
        Ok(LoginCodeSent::First) => Ok(login_outcome::code_sent(&token)),
        Ok(LoginCodeSent::Replacement) => Ok(login_outcome::code_sent_again(&token)),
        Err(SendLoginCodeError::TooMany { wait }) => Ok(login_outcome::too_many(wait, destination)),
        Err(SendLoginCodeError::SiteCapReached) => {
            tracing::warn!(
                "the site-wide cap on Login codes is reached: nobody can log in until its \
                 window rolls over"
            );
            Ok(login_outcome::sending_is_closed(destination))
        }
        // The sender logged why. The person is told what they are told at the site-wide cap:
        // try later.
        Err(SendLoginCodeError::NotSent) => Ok(login_outcome::sending_is_closed(destination)),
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
    let attempt = PgLoginAttemptRepository::new(&state.pool)
        .find(token.hash())
        .await?
        .ok_or(AppError::NoLoginAttempt)?;
    let now = OffsetDateTime::now_utc();
    Ok(Json(LoginAttemptResponse::new(&attempt, now)))
}

/// Checks the Login code a person typed and, when it is right and its address is a Member's
/// Login, logs that Member in and sends the browser to the home page, or to the destination
/// the login attempt keeps.
///
/// A plain HTML form posts here, so every answer but a malformed or cross-site request is a
/// `303`. A code works once, from the browser that asked for it, for 10 minutes and 5 tries.
/// When nobody is logged in, `Location` is `/entrar/codigo` with why in the query string:
/// `error=formato` (not 6 digits; no try is taken), `error=incorrecto` (not the code that was
/// sent; the login attempt says how many tries are left), `error=caducado` (the code no longer
/// works, so a new one must be asked for: its 10 minutes passed, its tries ran out, or the
/// browser's login cookie names a login attempt that is gone, because it was used or cleaned
/// up) or `error=navegador` (the browser carries no login cookie: the code was asked for from
/// another one). A right code for an address that is no Member's Login starts no session: the
/// login attempt becomes a Pending login, held for an hour, and `Location` is
/// `/entrar/nombre`.
#[utoipa::path(
    post,
    path = "/login/attempt/code",
    tag = "members",
    operation_id = "checkLoginCode",
    security((), ("loginCookie" = [])),
    request_body(
        content = TypedLoginCodeForm,
        content_type = "application/x-www-form-urlencoded",
    ),
    responses(
        (
            status = SEE_OTHER,
            description = "The Member is logged in and `Location` is `/`, or the page of the \
                           destination the login attempt keeps (`/publicar`, `/?orden=votos` \
                           or `/problemas/<number>`); or nobody is, and \
                           `Location` is `/entrar/codigo` with an `error`, or `/entrar/nombre` \
                           when the address is no Member's Login.",
            headers(
                ("Location" = String, description = "The page of the site to show next"),
                (
                    "Set-Cookie" = String,
                    description = "When the Member is logged in: the session cookie, and a \
                                   second header that clears the login cookie. When the \
                                   attempt becomes a Pending login: the login cookie again, \
                                   to outlast the hour the Pending login is held."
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
async fn check_login_code(
    State(state): State<AppState>,
    headers: HeaderMap,
    form: Result<Form<TypedLoginCodeForm>, FormRejection>,
) -> Result<Response, AppError> {
    let Form(form) = form?;
    let Some(login) = login_token(&headers) else {
        return Ok(login_outcome::other_browser());
    };
    let Some(code) = LoginCode::parse(&form.code) else {
        return Ok(login_outcome::not_a_code());
    };
    let session = SessionToken::generate()?;
    let check = CodeCheck {
        attempt_token_hash: login.hash(),
        typed_code: login.code_hash(code),
        session_token_hash: session.hash(),
    };
    let attempts = PgLoginAttemptRepository::new(&state.pool);
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let sessions = PgSessionRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let checked = application::log_in_with_code(&attempts, &members, &sessions, check, now).await?;
    Ok(match checked {
        CodeChecked::LoggedIn {
            member_id,
            destination,
        } => {
            tracing::info!(%member_id, "a Member logged in");
            login_outcome::logged_in(&session, destination)
        }
        CodeChecked::PendingLogin => login_outcome::pending_login(&login),
        // The page reads the tries left from the attempt; the URL only chooses the copy.
        CodeChecked::Wrong { .. } => login_outcome::wrong_code(),
        CodeChecked::Void => login_outcome::void_code(),
        CodeChecked::NoAttempt => login_outcome::attempt_is_gone(),
    })
}

/// Turns this browser's Pending login into a Member, with the Username the person picked,
/// logs them in and sends the browser to the home page, or to the destination the Pending
/// login keeps.
///
/// A plain HTML form posts here, so every answer but a malformed or cross-site request is a
/// `303`. The Member, their Login, their consent to the Privacy notice in force and their
/// session are stored together, and the Pending login is deleted with them. When nobody
/// becomes a Member, `Location` is `/entrar/nombre` with why in `error` and what was typed in
/// `nombre`: `corto`, `largo`, `espacios`, `caracteres`, `inicio` or `final` (the rule the
/// Username breaks), `ocupado` (it is not available) or `casillas` (a box is not ticked). With
/// no live Pending login, `Location` is `/entrar?error=caducado`. When the address became a
/// Member's Login meanwhile, from another browser, what was typed is ignored: the browser is
/// logged in as that Member and `Location` is `/?aviso=existente`. When the Pending login
/// keeps a destination, either one is logged in and `Location` is that destination instead.
#[utoipa::path(
    post,
    path = "/members",
    tag = "members",
    operation_id = "becomeMember",
    security((), ("loginCookie" = [])),
    request_body(content = MembershipForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The person is a Member, logged in, and `Location` is \
                           `/?aviso=bienvenida`, or `/?aviso=existente` when they already were \
                           one, or the page of the destination the Pending login keeps \
                           (`/publicar`, `/?orden=votos` or `/problemas/<number>`); \
                           or nobody became a Member, and `Location` is `/entrar/nombre` or \
                           `/entrar` with an `error`.",
            headers(
                ("Location" = String, description = "The page of the site to show next"),
                (
                    "Set-Cookie" = String,
                    description = "Only when the person is logged in: the session cookie, and \
                                   a second header that clears the login cookie"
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
async fn become_member(
    State(state): State<AppState>,
    headers: HeaderMap,
    form: Result<Form<MembershipForm>, FormRejection>,
) -> Result<Response, AppError> {
    let Form(form) = form?;
    let Some(login) = login_token(&headers) else {
        return Ok(login_outcome::no_pending_login());
    };
    let session = SessionToken::generate()?;
    let request = MembershipRequest {
        pending_login: login.hash(),
        typed_username: &form.username,
        is_15_or_older: form.is_15_or_older.is_some(),
        accepts_privacy_notice: form.accepts_privacy_notice.is_some(),
        consent_version: CONSENT_VERSION,
        member_id: MemberId::new(Uuid::now_v7()),
        session_token_hash: session.hash(),
    };
    let attempts = PgLoginAttemptRepository::new(&state.pool);
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let sessions = PgSessionRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let became = application::become_member(&attempts, &members, &sessions, request, now).await;
    match became {
        Ok(BecameMember::New {
            member_id,
            destination,
        }) => {
            tracing::info!(%member_id, "a person became a Member");
            Ok(login_outcome::became_member(&session, destination))
        }
        Ok(BecameMember::Existing {
            member_id,
            destination,
        }) => {
            tracing::info!(%member_id, "a Member logged in from a second Pending login");
            Ok(login_outcome::already_a_member(&session, destination))
        }
        Err(BecomeMemberError::NoPendingLogin) => Ok(login_outcome::no_pending_login()),
        Err(BecomeMemberError::Username(error)) => {
            Ok(login_outcome::username_refused(error, &form.username))
        }
        Err(BecomeMemberError::BoxesNotTicked) => {
            Ok(login_outcome::boxes_not_ticked(&form.username))
        }
        Err(BecomeMemberError::Repository(error)) => Err(error.into()),
    }
}

/// Deletes this browser's Pending login, so nothing is kept about a person who did not become
/// a Member, then sends the browser to the home page.
///
/// A plain HTML form posts here, the "Cancelar" of `/entrar/nombre`. It answers the same when
/// the browser has no Pending login.
#[utoipa::path(
    post,
    path = "/login/attempt/cancel",
    tag = "members",
    operation_id = "cancelPendingLogin",
    security((), ("loginCookie" = [])),
    responses(
        (
            status = SEE_OTHER,
            description = "The Pending login is deleted, the login cookie is cleared and \
                           `Location` is `/`.",
            headers(
                ("Location" = String, description = "Always `/`"),
                ("Set-Cookie" = String, description = "Clears the login cookie"),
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
async fn cancel_pending_login(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    if let Some(login) = login_token(&headers) {
        let attempts = PgLoginAttemptRepository::new(&state.pool);
        application::cancel_pending_login(&attempts, login.hash()).await?;
    }
    Ok(login_outcome::cancelled())
}

/// The Member who is logged in accepts the Privacy notice in force, after a material change
/// to it made their consent an older one, then the browser is sent to the home page.
///
/// A plain HTML form posts here, the "Aceptar y seguir" of `/privacidad/aceptar`, so every
/// answer but a malformed or cross-site request is a `303`. The version in force and the
/// moment are recorded in place of the consent the Member gave before, and `GET /me` then
/// answers `consentIsCurrent: true`. A Member whose consent already is to the version in force
/// keeps the date they consented. When the box is not ticked nothing is recorded and
/// `Location` is `/privacidad/aceptar?error=casilla`. When nobody is logged in nothing changes
/// and `Location` is `/entrar`.
#[utoipa::path(
    post,
    path = "/me/consent",
    tag = "members",
    operation_id = "acceptPrivacyNotice",
    security((), ("sessionCookie" = [])),
    request_body(content = ConsentForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Member's consent is to the Privacy notice in force and \
                           `Location` is `/`; or the box is not ticked, and `Location` is \
                           `/privacidad/aceptar?error=casilla`; or nobody is logged in, and \
                           `Location` is `/entrar`.",
            headers(("Location" = String, description = "The page of the site to show next")),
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
async fn accept_privacy_notice(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    form: Result<Form<ConsentForm>, FormRejection>,
) -> Result<Response, AppError> {
    let Form(form) = form?;
    let Some(CurrentMember(member)) = member else {
        return Ok(login_outcome::nobody_to_accept());
    };
    let request = ConsentRequest {
        member: &member,
        accepts_privacy_notice: form.accepts_privacy_notice.is_some(),
        consent_version: CONSENT_VERSION,
    };
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let now = OffsetDateTime::now_utc();
    let accepted = application::accept_privacy_notice(&members, request, now).await;
    match accepted {
        Ok(PrivacyNoticeAccepted::ConsentRecorded) => {
            tracing::info!(member_id = %member.id(), "a Member accepted the Privacy notice in force");
            Ok(login_outcome::privacy_notice_accepted())
        }
        Ok(PrivacyNoticeAccepted::NothingToAccept) => Ok(login_outcome::privacy_notice_accepted()),
        Err(AcceptPrivacyNoticeError::BoxNotTicked) => Ok(login_outcome::consent_box_not_ticked()),
        Err(AcceptPrivacyNoticeError::Repository(error)) => Err(error.into()),
    }
}

/// The Member who is logged in leaves the site and is erased at once, then the browser is
/// sent to the home page, logged out.
///
/// A plain HTML form posts here, the "Sí, dejar el sitio" of `/perfil/dejar`; no Login code
/// is asked for. In one transaction the Member, their Logins, their consent, every session
/// on every device, and every login attempt, Pending login and record of a sent Login code
/// for their address are deleted; their Username is retired, so nobody can take it again,
/// and the departure is recorded. `Location` is then `/?aviso=despedida`. When nobody is
/// logged in nothing changes and `Location` is `/entrar`.
#[utoipa::path(
    post,
    path = "/me/leave",
    tag = "members",
    operation_id = "leaveTheSite",
    security((), ("sessionCookie" = [])),
    responses(
        (
            status = SEE_OTHER,
            description = "The Member left the site, both cookies are cleared and `Location` \
                           is `/?aviso=despedida`; or nobody is logged in, and `Location` is \
                           `/entrar`.",
            headers(
                ("Location" = String, description = "The page of the site to show next"),
                (
                    "Set-Cookie" = String,
                    description = "Only when the Member left: clears the session cookie, and \
                                   a second header clears the login cookie"
                ),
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
async fn leave_the_site(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
) -> Result<Response, AppError> {
    let Some(CurrentMember(member)) = member else {
        return Ok(login_outcome::nobody_to_leave());
    };
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let now = OffsetDateTime::now_utc();
    // `false` when the Member left from another device a moment ago: this browser is told
    // the same, since they are gone either way. The log line names nobody: the id is kept
    // in the departure alone, which forgets it after 8 days (ADR 0017).
    if application::leave_the_site(&members, member.id(), now).await? {
        tracing::info!("a Member left the site");
    }
    Ok(login_outcome::left_the_site())
}
