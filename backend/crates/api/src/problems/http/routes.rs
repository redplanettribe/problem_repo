use axum::extract::rejection::{FormRejection, PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::response::Response;
use axum::{Form, Json};
use domain::members::MemberId;
use domain::problems::application::{self, PostProblemError, PostingRequest, ProblemPosted};
use time::OffsetDateTime;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use super::address::problem_number;
use super::posting_outcome;
use super::requests::ProblemForm;
use super::responses::{
    PostingStateResponse, ProblemListItemResponse, ProblemResponse, ProblemSitemapEntryResponse,
};
use crate::app::AppState;
use crate::http::error::{AppError, ProblemDetails};
use crate::http::pagination::{Page, PageParams, PageRequest};
use crate::members::{CONSENT_VERSION, CurrentMember, PgMemberRepository};
use crate::problems::infrastructure::{self, PgProblemRepository};

/// The feature's routes, relative to where `app` nests them, with their OpenAPI paths.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list, post_problem))
        .routes(routes!(read))
        .routes(routes!(sitemap))
        .routes(routes!(posting_state))
}

/// One page of Problems, newest first, each with its excerpt rather than its whole description.
#[utoipa::path(
    get,
    path = "",
    tag = "problems",
    operation_id = "listProblems",
    params(PageParams),
    responses(
        (status = OK, description = "A page of Problems", body = Page<ProblemListItemResponse>),
        (
            status = BAD_REQUEST,
            description = "Invalid query parameters",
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
async fn list(
    State(state): State<AppState>,
    params: Result<Query<PageParams>, QueryRejection>,
) -> Result<Json<Page<ProblemListItemResponse>>, AppError> {
    let Query(params) = params?;
    let page = PageRequest::try_from(params)?;
    let problems = infrastructure::list(&state.pool, page.limit(), page.offset()).await?;
    let total = infrastructure::count(&state.pool).await?;
    let items = problems
        .into_iter()
        .map(ProblemListItemResponse::from)
        .collect();
    Ok(Json(Page::new(page, items, total)))
}

/// One Problem in full, by the public number its address carries (ADR 0018).
///
/// A **Hidden** Problem is read only by the logged-in Member it was posted by, marked
/// `hidden`; to anyone else it answers the same `404` as a number no Problem has. Why it was
/// hidden is never sent.
#[utoipa::path(
    get,
    path = "/{number}",
    tag = "problems",
    operation_id = "readProblem",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Problem's public number, from 1")),
    responses(
        (status = OK, description = "The Problem", body = ProblemResponse),
        (
            status = NOT_FOUND,
            description = "No Problem the person asking may see has this number, or it is not a \
                           number at all",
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
async fn read(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
) -> Result<Json<ProblemResponse>, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| problem_number(&number))
        .ok_or(AppError::NoProblem)?;
    let reader = member.map(|CurrentMember(member)| member.id());
    let problem = infrastructure::by_number(&state.pool, number, reader)
        .await?
        .ok_or(AppError::NoProblem)?;
    Ok(Json(ProblemResponse::from(problem)))
}

/// Every visible Problem's address and last change, in order of number, for the site's sitemap.
/// Not paged: one sitemap file holds 50,000 addresses.
// The router matches this static path before `/{number}`, so "sitemap" is never read as a
// number.
#[utoipa::path(
    get,
    path = "/sitemap",
    tag = "problems",
    operation_id = "listProblemSitemapEntries",
    responses(
        (status = OK, description = "Every visible Problem's sitemap entry", body = [ProblemSitemapEntryResponse]),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn sitemap(
    State(state): State<AppState>,
) -> Result<Json<Vec<ProblemSitemapEntryResponse>>, AppError> {
    let problems = infrastructure::sitemap(&state.pool).await?;
    let entries = problems
        .into_iter()
        .map(ProblemSitemapEntryResponse::from)
        .collect();
    Ok(Json(entries))
}

/// Whether the logged-in Member may post a Problem now, which the form at `/publicar` asks
/// before the Member writes, so it says so rather than refuse what they wrote.
///
/// It answers what posting would, from the same checks in the same order, leaving out those
/// that need the text: a Blocked Member is `blocked`; then the caps, counted from every Problem
/// stored in a rolling window, a Hidden one included, the whole site's first: `siteWide` (60
/// in the last hour or 200 in the last day), then the Member's, the longest wait first:
/// `perMinute` (one in the last minute), `firstDay` (2 in the last day, within 24 hours of
/// consenting) or `perDay` (5 in the last day). A cap carries the wait until one more fits,
/// rounded up, in `minutes` under an hour and `hours` otherwise. Another Member's post may
/// still close posting before this Member sends theirs; posting checks again.
// The router matches this static path before `/{number}`, as it does `/sitemap`.
#[utoipa::path(
    get,
    path = "/posting",
    tag = "problems",
    operation_id = "readPostingState",
    security(("sessionCookie" = [])),
    responses(
        (status = OK, description = "Whether the Member may post now", body = PostingStateResponse),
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
async fn posting_state(
    State(state): State<AppState>,
    CurrentMember(member): CurrentMember,
) -> Result<Json<PostingStateResponse>, AppError> {
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let problems = PgProblemRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let posting = application::posting_state(&members, &problems, &member, now).await?;
    Ok(Json(PostingStateResponse::from(posting)))
}

/// A logged-in Member posts a Problem, which appears on the site at once, then the browser is
/// sent to its page.
///
/// The form at `/publicar` posts here, as a plain HTML form, so every answer but a malformed
/// or cross-site request is a `303`. The title and the Place are stored trimmed, with each run
/// of whitespace made one space; the description trimmed, with its line endings made `\n` and
/// runs of blank lines made one; a blank Place is no Place. The checks run in this order, and
/// the first that fails answers. Nobody is logged in: `Location` is
/// `/entrar?destino=publicar`. The Member's consent is to an older Privacy notice: it is
/// `/privacidad/aceptar`. The Member is Blocked: `/publicar?error=bloqueado`. What was typed
/// breaks a rule: `/publicar?error=` `titulo` (blank title), `titulo-largo` (over 120
/// characters), `descripcion` (blank description), `descripcion-larga` (over 5,000
/// characters) or `lugar-largo` (Place over 80 characters). The Member already posted a
/// Problem with the same title and description, as stored, that is still on the site, a
/// Hidden one included, and whatever its Place: within the last 10 minutes, the post is
/// answered as a success that leads to that Problem; before that, `Location` is
/// `/publicar?error=duplicado&numero=<number>`. Then the caps, counted from every Problem
/// stored in a rolling window, a Hidden one included: the whole site has taken 60 Problems in
/// the last hour or 200 in the last day, `error=limite-sitio`; the Member posted one in the
/// last minute, `error=limite-minuto`; within 24 hours of consenting, they posted 2 in the
/// last day, `error=limite-primer-dia`; after that, 5 in the last day, `error=limite-diario`.
/// Each carries the wait until one more fits, rounded up, as `minutos=<n>` under an hour and
/// `horas=<n>` otherwise. Nothing is stored on any refusal. A Problem posted is answered with
/// its page, `/problemas/<number>-<slug>?aviso=publicado`; the one that fills a site-wide cap
/// is also emailed to the Operator as a warning, and a failed email changes nothing.
#[utoipa::path(
    post,
    path = "",
    tag = "problems",
    operation_id = "postProblem",
    security((), ("sessionCookie" = [])),
    request_body(content = ProblemForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Problem was posted, or the same one was moments before, and \
                           `Location` is its page with `aviso=publicado`; or the post was \
                           refused and `Location` is the login page, the page that asks to \
                           accept the Privacy notice, or the form with an `error`.",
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
async fn post_problem(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    form: Result<Form<ProblemForm>, FormRejection>,
) -> Result<Response, AppError> {
    // Nobody logged in is the first check, so it answers before the body is read.
    let Some(CurrentMember(member)) = member else {
        return Ok(posting_outcome::log_in_first());
    };
    let Form(form) = form?;
    let request = PostingRequest {
        member: &member,
        consent_version: CONSENT_VERSION,
        id: Uuid::now_v7(),
        title: &form.title,
        description: &form.description,
        place: Some(&form.place),
    };
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let problems = PgProblemRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let posted =
        application::post_problem(&members, &problems, &state.email_sender, request, now).await;
    answer(posted, member.id())
}

/// Logs what became of the post and where the browser goes next.
fn answer(
    posted: Result<ProblemPosted, PostProblemError>,
    member_id: MemberId,
) -> Result<Response, AppError> {
    match posted {
        Ok(posted) => Ok(answer_posted(posted, member_id)),
        Err(refused) => answer_refused(refused, member_id),
    }
}

/// Logs a **Problem** posted, warning when it closed posting for everyone, and leads to it.
fn answer_posted(posted: ProblemPosted, member_id: MemberId) -> Response {
    match posted {
        ProblemPosted::Stored(problem) => {
            tracing::info!(%member_id, number = problem.number, "a Member posted a Problem");
            posting_outcome::posted(&problem)
        }
        ProblemPosted::StoredFillingSiteCap(problem, cap) => {
            tracing::warn!(
                %member_id,
                number = problem.number,
                limit = cap.limit(),
                window_hours = cap.window().whole_hours(),
                "a Problem filled the site-wide posting cap; posting is closed until the window rolls over"
            );
            posting_outcome::posted(&problem)
        }
        ProblemPosted::Repeat(problem) => posting_outcome::posted(&problem),
    }
}

/// Logs why a post was refused, where it helps, and sends the browser back.
fn answer_refused(refused: PostProblemError, member_id: MemberId) -> Result<Response, AppError> {
    match refused {
        PostProblemError::ConsentNotCurrent => Ok(posting_outcome::accept_privacy_notice_first()),
        PostProblemError::Blocked => {
            tracing::info!(%member_id, "a Blocked Member's Problem was refused");
            Ok(posting_outcome::blocked())
        }
        PostProblemError::Refused(error) => Ok(posting_outcome::refused(error)),
        PostProblemError::Duplicate(number) => Ok(posting_outcome::duplicate(number)),
        PostProblemError::CapReached(reached) => {
            tracing::info!(%member_id, ?reached, "a Problem was refused by a posting cap");
            Ok(posting_outcome::cap_reached(reached))
        }
        PostProblemError::NoMember => Ok(posting_outcome::log_in_first()),
        PostProblemError::Repository(error) => Err(error.into()),
    }
}
