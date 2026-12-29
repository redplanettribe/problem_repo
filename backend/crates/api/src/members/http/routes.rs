use std::net::SocketAddr;

use axum::extract::multipart::MultipartRejection;
use axum::extract::rejection::{FormRejection, PathRejection};
use axum::extract::{ConnectInfo, DefaultBodyLimit, Multipart, Path, State};
use axum::http::{HeaderMap, header};
use axum::response::{IntoResponse, Response};
use axum::{Form, Json};
use domain::images::AVATAR_SIDE;
use domain::images::application::CleaningRefusal;
use domain::members::application::{
    self, AcceptPrivacyNoticeError, AvatarSet, BecameMember, BecomeMemberError, CodeCheck,
    CodeChecked, ConsentRequest, LoginAttemptRepository, LoginCodeRequest, LoginCodeSent,
    MembershipRequest, PrivacyNoticeAccepted, SendLoginCodeError, SetAvatarError, SetAvatarRequest,
};
use domain::members::{
    AvatarKey, CommentsOnLeaving, EmailAddress, LoginCode, LoginDestination, Member, MemberId,
};
use domain::problems::CapReached;
use time::OffsetDateTime;
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use super::avatar_outcome;
use super::login_cookie::login_token;
use super::login_outcome;
use super::outcome_codes::{
    ConsentPageError, LoginCodePageError, LoginCodePageNotice, LoginPageError, ProfilePageError,
    ProfilePageNotice, UsernamePageError,
};
use super::requests::{ConsentForm, LeaveForm, LoginCodeForm, MembershipForm, TypedLoginCodeForm};
use super::responses::{AvatarSettingResponse, CurrentMemberResponse, LoginAttemptResponse};
use super::session_cookie::{cleared_session_cookie, session_token};
use crate::app::AppState;
use crate::http::client::Client;
use crate::http::error::{AppError, ProblemDetails};
use crate::http::picture::StoredPicture;
use crate::http::redirect::see_other;
use crate::http::site_pages;
use crate::http::upload_form::{UPLOAD_BODY_MAX, UploadForm, read_upload};
// Through the Images feature's surface: the cleaner and the cap's read are pictures' business.
use crate::images::{Cleaning, MeasuredCleaner, avatar_change_cap_reached};
use crate::members::infrastructure::{
    self, LoginToken, PgLoginAttemptRepository, PgMemberRepository, PgSessionRepository,
    SessionToken, avatar_is_held, issue_login_code, new_avatar_key,
};
// Through the feature's surface, as a handler of any other feature asks for it.
use crate::members::{CONSENT_VERSION, CurrentMember};
use crate::{comments, solutions};

/// The outcome codes of the feature's pages, which no route returns: a `303` carries one in its
/// `Location`, and the site types its copy with them (ADR 0028).
#[derive(OpenApi)]
#[openapi(components(schemas(
    ConsentPageError,
    LoginCodePageError,
    LoginCodePageNotice,
    LoginPageError,
    ProfilePageError,
    ProfilePageNotice,
    UsernamePageError
)))]
struct OutcomeCodes;

/// The feature's routes, relative to where `app` nests them, with their OpenAPI paths.
///
/// The upload's own body limit sits above the 10 MiB Next.js forwards, as the Image's does, so
/// that Rust decides what is too heavy, not axum's 2 MB default.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::with_openapi(OutcomeCodes::openapi())
        .routes(routes!(set_avatar))
        .layer(DefaultBodyLimit::max(UPLOAD_BODY_MAX))
        .routes(routes!(remove_avatar))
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

/// The Member who is logged in, with their Avatar, whether they may set one now, how many Solutions
/// they posted and how many Comments they wrote.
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
    let avatar = infrastructure::avatar_of(&state.pool, member.id()).await?;
    let setting = avatar_setting(&state, &member).await?;
    let solutions =
        solutions::count_posted_by_member(&state.pool, member.id(), Some(member.id())).await?;
    let comments = comments::count_posted_by_member(&state.pool, member.id()).await?;
    Ok(Json(CurrentMemberResponse::new(
        &member,
        email,
        avatar.as_ref(),
        setting,
        solutions.total,
        comments,
    )))
}

/// Whether `member` may set an **Avatar** now, judged in the order the change judges it: the
/// block first, then the caps.
async fn avatar_setting(
    state: &AppState,
    member: &Member,
) -> Result<AvatarSettingResponse, AppError> {
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let now = OffsetDateTime::now_utc();
    if !application::may_write(&members, member.id(), now).await? {
        return Ok(AvatarSettingResponse::blocked());
    }
    let cap = avatar_change_cap_reached(&state.pool, member, now).await?;
    Ok(AvatarSettingResponse::capped(cap))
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
/// `303`. The answer is the same whether or not the address belongs to a Member. The checks run in
/// this order, and the first that fails answers: what was typed is an email address; the site-wide
/// cap; the caps on the address and on the client; and the sending itself. When no code is sent,
/// `Location` is `/entrar` with a code of `LoginPageError` as `error`, the wait as `minutos=<n>`
/// when the address's or the client's cap refused, and `destino=<code>` when the form gave a
/// destination on the list, so the form passes it on again. A destination on the list is kept with
/// the login attempt, and the person is returned to it once logged in; any other is ignored.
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
                           a code of `LoginCodePageNotice` as `aviso` when it replaces the \
                           code this browser already had for the address; or none was sent and \
                           `Location` is `/entrar` with an `error`.",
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
/// The checks run in this order, and the first that fails answers: the browser carries a login
/// cookie; what was typed is 6 digits; the login attempt the cookie names is there; its code still
/// works; and the code is the one that was sent. When one fails, nobody is logged in and `Location`
/// is `/entrar/codigo` with a code of `LoginCodePageError` as `error`. An attempt that already is a
/// live Pending login leads to `/entrar/nombre` before its code is judged. A right code for
/// an address that is no Member's Login starts no session: the login attempt becomes a Pending
/// login, held for an hour, and `Location` is `/entrar/nombre`.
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
                           destination the login attempt keeps (`/publicar`, `/publicar/solucion`, \
                           `/problemas?orden=votos`, `/problemas/<number>`, \
                           `/problemas/<number>#proponer`, `/soluciones/<number>`, \
                           `/soluciones/<number>#otro-problema`, or, under `/problemas/<number>` \
                           or `/soluciones/<number>`, `#comentar` or \
                           `/comentarios/<number>`); or nobody is, and \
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
/// session are stored together, and the Pending login is deleted with them. The checks run in this
/// order, and the first that fails answers. The browser has no live Pending login: `Location` is
/// `/entrar` with a code of `LoginPageError` as `error`. The address became a Member's Login
/// meanwhile, from another browser: what was typed is ignored, and the browser is logged in as that
/// Member. The rest lead to `/entrar/nombre`, with a code of `UsernamePageError` as `error` and the
/// start of what was typed in `nombre`: the Username breaks a rule, of its characters, of its
/// length, then of its first and last character; it is reserved or offensive; a box is not ticked;
/// it is taken or retired. Whoever is logged in, a new Member or that one, is sent to the home
/// page, `/`, with an `aviso` of `HomePageNotice`, or to the destination the Pending login keeps,
/// with none.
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
                           the home page with an `aviso`, whether they became one now or already \
                           were, or the page of the destination the Pending login keeps \
                           (`/publicar`, `/publicar/solucion`, `/problemas?orden=votos`, \
                           `/problemas/<number>`, `/problemas/<number>#proponer`, \
                           `/soluciones/<number>`, `/soluciones/<number>#otro-problema`, or, \
                           under `/problemas/<number>` or `/soluciones/<number>`, `#comentar` or \
                           `/comentarios/<number>`); or nobody became a Member, and \
                           `Location` is `/entrar/nombre` or `/entrar` with an `error`.",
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
/// keeps the date they consented. The checks run in this order, and nothing is recorded when one
/// fails: nobody is logged in, and `Location` is `/entrar`; the box is not ticked, and it is
/// `/privacidad/aceptar` with a code of `ConsentPageError` as `error`.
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
                           `/privacidad/aceptar` with an `error`; or nobody is logged in, and \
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
/// and the departure is recorded. Their Avatar goes with them: its address answers `404` and
/// its object is deleted from the store. Their Comments stay, posted by nobody, or, with the box
/// `remove_comments` ticked, every one is Removed in the same transaction, those under a Hidden
/// Post included, as if they had removed each; the departure records the choice. `Location`
/// is then the home page, `/`, with an `aviso` of `HomePageNotice`. When nobody is logged in nothing changes and `Location` is `/entrar`.
#[utoipa::path(
    post,
    path = "/me/leave",
    tag = "members",
    operation_id = "leaveTheSite",
    security((), ("sessionCookie" = [])),
    request_body(content = LeaveForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Member left the site, both cookies are cleared and `Location` \
                           is the home page with an `aviso`; or nobody is logged in, and `Location` is \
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
async fn leave_the_site(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    form: Result<Form<LeaveForm>, FormRejection>,
) -> Result<Response, AppError> {
    let Some(CurrentMember(member)) = member else {
        return Ok(login_outcome::nobody_to_leave());
    };
    let Form(form) = form?;
    let comments = CommentsOnLeaving::removed_if(form.remove_comments.is_some());
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let now = OffsetDateTime::now_utc();
    // `false` when the Member left from another device a moment ago: this browser is told
    // the same, since they are gone either way. The log line names nobody: the id is kept
    // in the departure alone, which forgets it after 8 days (ADR 0017).
    let left =
        application::leave_the_site(&members, &state.image_store, member.id(), comments, now);
    if left.await? {
        tracing::info!(
            comments_removed = comments.are_removed(),
            "a Member left the site"
        );
    }
    Ok(login_outcome::left_the_site())
}

/// The logged-in Member sets their Avatar, in place of the one they had, then the browser is
/// sent to `/perfil`.
///
/// The form on `/perfil` posts here, as a plain HTML multipart form, so every answer but a
/// malformed or cross-site request is a `303`. The whole body is read before anything is
/// judged. The file is told from its bytes, never from its name or declared type: a JPEG, a PNG
/// or a WebP of at most 8 MB and 50 megapixels, kept only as the 256 pixel square taken from its
/// centre, re-drawn as a JPEG with no metadata, under a new key. The checks run in this order,
/// and the first that fails answers; nothing changes on any refusal. Nobody is logged in:
/// `Location` is `/entrar`. The Member's consent is to an older Privacy notice:
/// `/privacidad/aceptar`. The rest lead to `/perfil`, with a code of `ProfilePageError` as
/// `error`: the Member is Blocked; the file is refused; the whole site's cap on uploads is
/// reached; the Member's own cap on changes is, with the wait rounded up as `minutos=<n>` or
/// `horas=<n>`. A refused file counts toward no cap. Set, the old Avatar's address answers `404`
/// and its object is deleted, and `Location` is `/perfil` with a code of `ProfilePageNotice` as
/// `aviso`. The log line of an upload holds its outcome, the sizes in and out and the time the
/// decode took, never the file's name.
#[utoipa::path(
    post,
    path = "/me/avatar",
    tag = "members",
    operation_id = "setAvatar",
    security((), ("sessionCookie" = [])),
    request_body(content = super::requests::AvatarForm, content_type = "multipart/form-data"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Avatar was set, and `Location` is `/perfil` with an `aviso` of \
                           `ProfilePageNotice`; or it was refused and `Location` is the login \
                           page, the page that asks to accept the Privacy notice, or `/perfil` \
                           with an `error` of `ProfilePageError`.",
            headers(("Location" = String, description = "The page of the site to show next")),
        ),
        (
            status = BAD_REQUEST,
            description = "The body is not a multipart form, breaks before its file, or has no \
                           file",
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
async fn set_avatar(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    multipart: Result<Multipart, MultipartRejection>,
) -> Result<Response, AppError> {
    let multipart = multipart.map_err(|rejection| AppError::BadRequest(rejection.body_text()))?;
    // Read before anything is refused, the visitor who is logged out included.
    let UploadForm {
        file, file_bytes, ..
    } = read_upload(multipart).await?;
    let Some(CurrentMember(member)) = member else {
        log_avatar_upload(None, "logged-out", file_bytes, None);
        return Ok(site_pages::log_in_first(None));
    };
    let request = SetAvatarRequest {
        member: &member,
        consent_version: CONSENT_VERSION,
        key: new_avatar_key()?,
        file,
    };
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let cleaner = MeasuredCleaner::new(&state.image_cleaner);
    let now = OffsetDateTime::now_utc();
    let set = application::set_avatar(
        &members,
        &members,
        &cleaner,
        &state.image_store,
        &state.email_sender,
        request,
        now,
    )
    .await;
    let member_id = member.id();
    log_avatar_upload(
        Some(member_id),
        avatar_upload_outcome(&set),
        file_bytes,
        cleaner.cleaning(),
    );
    match set {
        Ok(set) => {
            if let Some(cap) = set.fills_site_cap {
                tracing::warn!(
                    %member_id,
                    limit = cap.limit(),
                    window_hours = cap.window().whole_hours(),
                    "an upload filled the site-wide upload cap; uploading is closed until the window rolls over"
                );
            }
            Ok(avatar_outcome::saved())
        }
        Err(SetAvatarError::ConsentNotCurrent) => Ok(site_pages::accept_privacy_notice_first()),
        Err(SetAvatarError::Blocked) => Ok(avatar_outcome::blocked()),
        Err(SetAvatarError::NoMember) => Ok(site_pages::log_in_first(None)),
        Err(SetAvatarError::CapReached(reached)) => Ok(avatar_outcome::cap_reached(reached)),
        Err(SetAvatarError::Refused(refusal)) => Ok(avatar_outcome::refused(refusal)),
        // The store logged why; to the browser it is the site's failure, as storage's is.
        Err(SetAvatarError::Store(_)) => Err(AppError::Repository),
        Err(SetAvatarError::Repository(error)) => Err(error.into()),
    }
}

/// The outcome of an upload of an **Avatar**, as its log line names it.
const fn avatar_upload_outcome(set: &Result<AvatarSet, SetAvatarError>) -> &'static str {
    match set {
        Ok(_) => "set",
        Err(SetAvatarError::ConsentNotCurrent) => "consent-not-current",
        Err(SetAvatarError::Blocked) => "blocked",
        Err(SetAvatarError::NoMember) => "no-member",
        Err(SetAvatarError::CapReached(CapReached::SiteWide(_))) => "cap-site-wide",
        // AVATAR_CHANGE_CAPS allows 3 a day, the first day too, and none by the minute.
        Err(SetAvatarError::CapReached(_)) => "cap-per-day",
        Err(SetAvatarError::Refused(CleaningRefusal::TooHeavy)) => "too-heavy",
        Err(SetAvatarError::Refused(CleaningRefusal::Unreadable)) => "unreadable",
        Err(SetAvatarError::Refused(CleaningRefusal::Busy)) => "busy",
        Err(SetAvatarError::Store(_)) => "store-failed",
        Err(SetAvatarError::Repository(_)) => "repository-failed",
    }
}

/// The one line an upload of an **Avatar** leaves: who sent it, its outcome, the bytes that
/// arrived and that were kept, and how long the decode took. Never the file's name, which may
/// name a person.
fn log_avatar_upload(
    member_id: Option<MemberId>,
    outcome: &'static str,
    bytes_in: usize,
    cleaning: Option<Cleaning>,
) {
    let bytes_out = cleaning.map_or(0, |cleaning| cleaning.bytes_out);
    let decode_ms = cleaning
        .and_then(|cleaning| cleaning.decode_time)
        .map(|took| u64::try_from(took.as_millis()).unwrap_or(u64::MAX));
    tracing::info!(
        member_id = member_id.map(tracing::field::display),
        outcome,
        bytes_in,
        bytes_out,
        decode_ms,
        "an Avatar upload was answered"
    );
}

/// The logged-in Member removes their Avatar, then the browser is sent to `/perfil`.
///
/// The "Quitar la foto" button of `/perfil` posts here, as a plain HTML form, with no body and
/// no confirmation. Any Member may, a Blocked one too. The Avatar's address answers `404` at
/// once and its object is deleted from the store; the change it was still counts toward the
/// day's. `Location` is `/perfil`, whether there was an Avatar to remove or not, as when the
/// button is pressed twice. When nobody is logged in nothing changes and `Location` is
/// `/entrar`.
#[utoipa::path(
    post,
    path = "/me/avatar/remove",
    tag = "members",
    operation_id = "removeAvatar",
    security((), ("sessionCookie" = [])),
    responses(
        (
            status = SEE_OTHER,
            description = "The Member has no Avatar and `Location` is `/perfil`; or nobody is \
                           logged in, and `Location` is `/entrar`.",
            headers(("Location" = String, description = "The page of the site to show next")),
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
async fn remove_avatar(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
) -> Result<Response, AppError> {
    let Some(CurrentMember(member)) = member else {
        return Ok(site_pages::log_in_first(None));
    };
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let member_id = member.id();
    if application::remove_avatar(&members, &state.image_store, member_id).await? {
        tracing::info!(%member_id, "a Member removed their Avatar");
    }
    Ok(avatar_outcome::removed())
}

/// The address of an **Avatar**, relative to where `app` nests it, with its OpenAPI path. It is
/// a read, so it goes straight to a read query (rule 3 of `AGENTS.md`).
pub fn avatar_serving_routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(avatar))
}

/// A Member's Avatar, the 256 pixel square their Public page shows, at
/// `/api/v1/avatars/<key>.jpg`.
///
/// An Avatar has no hidden state: anyone may fetch it while a Member holds it, logged in or
/// not. A key no Member holds (it never was one, or its Member changed or removed it, or left
/// the site) answers the same `404` as an address the API does not have. It is answered as
/// `image/jpeg`, `nosniff`, sandboxed and `private, no-cache` with an `ETag`: a browser keeps a
/// copy and asks again on each use, so an Avatar changed or removed stops showing at once, and
/// a copy it still holds is answered `304` once the key is found held. A store that fails, or
/// lacks the object the row names, is the site's failure, `503`.
#[utoipa::path(
    get,
    path = "/{file}",
    tag = "members",
    operation_id = "getAvatar",
    params(
        (
            "file" = String, Path,
            description = "The Avatar's key, 32 lowercase hexadecimal digits, then `.jpg`"
        ),
        (
            "If-None-Match" = Option<String>, Header,
            description = "The `ETag` of a copy the browser holds"
        ),
    ),
    responses(
        (
            status = OK,
            description = "The Avatar, as a JPEG with no metadata",
            body = String,
            content_type = "image/jpeg",
            headers(
                ("ETag" = String, description = "The Avatar's key and size, quoted"),
                ("Cache-Control" = String, description = "`private, no-cache`"),
                ("X-Content-Type-Options" = String, description = "`nosniff`"),
                ("Content-Security-Policy" = String, description = "`default-src 'none'; sandbox`"),
            ),
        ),
        (
            status = NOT_MODIFIED,
            description = "The copy the browser holds is the Avatar",
            headers(
                ("ETag" = String, description = "The Avatar's key and size, quoted"),
                ("Cache-Control" = String, description = "`private, no-cache`"),
                ("X-Content-Type-Options" = String, description = "`nosniff`"),
                ("Content-Security-Policy" = String, description = "`default-src 'none'; sandbox`"),
            ),
        ),
        (
            status = NOT_FOUND,
            description = "No Member holds an Avatar with the key",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = SERVICE_UNAVAILABLE,
            description = "The store of pictures failed or lacks the Avatar",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn avatar(
    State(state): State<AppState>,
    file: Result<Path<String>, PathRejection>,
    request: HeaderMap,
) -> Result<Response, AppError> {
    // axum captures whole segments only, so the `.jpg` is taken off here. Anything but a key
    // names no Avatar, so it never reaches an object's name.
    let key = file
        .ok()
        .and_then(|Path(file)| file.strip_suffix(".jpg").and_then(AvatarKey::parse))
        .ok_or(AppError::NotFound)?;
    // The row first, on every request, so a `304` is never given for a key no Member holds.
    if !avatar_is_held(&state.pool, &key).await? {
        return Err(AppError::NotFound);
    }
    StoredPicture::new(key.as_str(), AVATAR_SIDE, key.object())
        .answer(&request, &state.image_store)
        .await
}
