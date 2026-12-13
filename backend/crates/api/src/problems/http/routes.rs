use axum::extract::rejection::{FormRejection, PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::response::Response;
use axum::{Form, Json};
use domain::members::MemberId;
use domain::problems::Remover;
use domain::problems::application::{
    self, PostProblemError, PostingRequest, ProblemPosted, ProblemRemoved, RemoveProblemError,
    VoteError, VoteRequest, VotedProblem,
};
use time::OffsetDateTime;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use super::address::problem_number;
use super::posting_outcome;
use super::removal_outcome;
use super::requests::{ListOrderParams, ProblemForm, VoteForm};
use super::responses::{
    PostingStateResponse, ProblemListItemResponse, ProblemResponse, ProblemSitemapEntryResponse,
};
use super::vote_outcome::{self, VotedFrom, VotedOn};
use crate::app::AppState;
use crate::http::error::{AppError, ProblemDetails};
use crate::http::pagination::{Page, PageParams, PageRequest};
use crate::members::{CONSENT_VERSION, CurrentMember, PgMemberRepository};
use crate::problems::infrastructure::{self, ListOrder, PgProblemRepository, PgVoteRepository};

/// The feature's routes, relative to where `app` nests them, with their OpenAPI paths.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list, post_problem))
        .routes(routes!(read))
        .routes(routes!(sitemap))
        .routes(routes!(posting_state))
        .routes(routes!(cast_vote))
        .routes(routes!(withdraw_vote))
        .routes(routes!(remove_problem))
}

/// One page of Problems, newest first or by **Votes**, each with its excerpt rather than its
/// whole description, its count of **Votes**, and whether the logged-in Member asking holds one.
///
/// A **Hidden** Problem is in neither order, to its poster too. Paging is by offset in either
/// order, so a Problem may move between pages while someone pages.
#[utoipa::path(
    get,
    path = "",
    tag = "problems",
    operation_id = "listProblems",
    security((), ("sessionCookie" = [])),
    params(PageParams, ListOrderParams),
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
    member: Option<CurrentMember>,
    params: Result<Query<PageParams>, QueryRejection>,
    order: Result<Query<ListOrderParams>, QueryRejection>,
) -> Result<Json<Page<ProblemListItemResponse>>, AppError> {
    let Query(params) = params?;
    let Query(order) = order?;
    let page = PageRequest::try_from(params)?;
    let reader = member.map(|CurrentMember(member)| member.id());
    let problems = infrastructure::list(
        &state.pool,
        ListOrder::from(order),
        page.limit(),
        page.offset(),
        reader,
    )
    .await?;
    let total = infrastructure::count(&state.pool).await?;
    let items = problems
        .into_iter()
        .map(ProblemListItemResponse::from)
        .collect();
    Ok(Json(Page::new(page, items, total)))
}

/// One Problem in full, by the public number its address carries (ADR 0018), with its count of
/// **Votes** and whether the logged-in Member asking holds one.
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

/// A logged-in Member casts a Vote on a Problem, then the browser is sent back where the pill
/// was pressed.
///
/// The pill is a plain HTML form that posts here, so every answer but a malformed or
/// cross-site request, or a number that is not one, is a `303`. The form's `desde` names where
/// it was: `lista`, the list newest first, is answered `/#problema-<number>`; `mas-votados`,
/// the list by Votes, `/?orden=votos#problema-<number>`; anything else, or nothing, the
/// Problem's page, `/problemas/<number>-<slug>`. A Member who already holds a Vote on the
/// Problem is answered the same, and keeps the one they hold. A Vote has no cap, a Member may
/// vote for a Problem they posted, and the Problem's last change does not move. The checks run
/// in this order, and the first that fails answers; nothing changes on any refusal. Nobody is
/// logged in: `Location` is `/entrar?destino=problema-<number>`. The Member's consent is to an
/// older Privacy notice: it is `/privacidad/aceptar`. The Member is Blocked: back where the
/// pill was pressed with `error=voto-bloqueado`, before the fragment. No Problem anyone can see
/// has the number, as when it is Hidden, even to the Member who posted it: it is
/// `/problemas/<number>`, which renders the `404` page.
#[utoipa::path(
    post,
    path = "/{number}/vote",
    tag = "problems",
    operation_id = "castVote",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Problem's public number, from 1")),
    request_body(content = VoteForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Vote was cast, or already was, and `Location` is where the pill \
                           was pressed; or it was refused and `Location` is the login page, the \
                           page that asks to accept the Privacy notice, where the pill was \
                           pressed with an `error`, or `/problemas/<number>`.",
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
            status = NOT_FOUND,
            description = "The number is not one a Problem could have",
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
async fn cast_vote(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<VoteForm>, FormRejection>,
) -> Result<Response, AppError> {
    vote(&state, VoteAction::Cast, member, number, form).await
}

/// A logged-in Member withdraws their Vote on a Problem, then the browser is sent back where
/// the pill was pressed.
///
/// It answers as casting a Vote does, from the same checks in the same order, with the same
/// `desde` and the same addresses. A Member who holds no Vote on the Problem is answered the
/// same as one who did, and only the Member's own Vote is ever withdrawn. A Blocked Member's
/// Vote stays. A Vote on a Hidden Problem stays, and counts again once it is shown.
#[utoipa::path(
    post,
    path = "/{number}/vote/withdraw",
    tag = "problems",
    operation_id = "withdrawVote",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Problem's public number, from 1")),
    request_body(content = VoteForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Vote was withdrawn, or there was none, and `Location` is where \
                           the pill was pressed; or it was refused and `Location` is the login \
                           page, the page that asks to accept the Privacy notice, where the \
                           pill was pressed with an `error`, or `/problemas/<number>`.",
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
            status = NOT_FOUND,
            description = "The number is not one a Problem could have",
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
async fn withdraw_vote(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<VoteForm>, FormRejection>,
) -> Result<Response, AppError> {
    vote(&state, VoteAction::Withdraw, member, number, form).await
}

/// Which of the pill's two forms was posted. Two actions, not a toggle, so a request sent
/// twice never flips a **Vote** the **Member** did not mean to flip.
#[derive(Debug, Clone, Copy)]
enum VoteAction {
    Cast,
    Withdraw,
}

/// Hands a **Vote** to its use case and answers where the browser goes next.
///
/// Neither the **Vote** nor its withdrawal is logged with the **Member's** id: only the count
/// is public, and a log line naming who voted for which **Problem** would be a list of voters
/// kept where leaving the site cannot erase it (spec #237). A **Blocked** Member's refusal is
/// logged with their id, as for posting.
async fn vote(
    state: &AppState,
    action: VoteAction,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<VoteForm>, FormRejection>,
) -> Result<Response, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| problem_number(&number))
        .ok_or(AppError::NoProblem)?;
    // Nobody logged in answers before the body is read.
    let Some(CurrentMember(member)) = member else {
        return Ok(vote_outcome::log_in_first(number));
    };
    let Form(form) = form?;
    let from = VotedFrom::from_code(&form.from);
    let request = VoteRequest {
        member: &member,
        consent_version: CONSENT_VERSION,
        number,
    };
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let votes = PgVoteRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let voted = match action {
        VoteAction::Cast => application::cast_vote(&members, &votes, request, now).await,
        VoteAction::Withdraw => application::withdraw_vote(&members, &votes, request, now).await,
    };
    match voted {
        Ok(VotedProblem { number, title }) => {
            let problem = VotedOn {
                number,
                title: Some(&title),
            };
            Ok(vote_outcome::voted(from, &problem))
        }
        Err(VoteError::ConsentNotCurrent) => Ok(vote_outcome::accept_privacy_notice_first()),
        Err(VoteError::Blocked) => {
            // Their id alone, as for posting: with the number it would say which Problem they
            // tried to vote for.
            tracing::info!(member_id = %member.id(), "a Blocked Member's Vote was refused");
            blocked(state, from, number).await
        }
        Err(VoteError::NoProblem) => Ok(vote_outcome::no_problem(number)),
        Err(VoteError::NoMember) => Ok(vote_outcome::log_in_first(number)),
        Err(VoteError::Repository(error)) => Err(error.into()),
    }
}

/// Back where a **Blocked** **Member** pressed the pill. The refusal came before the
/// **Problem** was looked for, so its page's address is read here, as anyone sees it; with no
/// such **Problem**, it is the bare number, which renders the `404` page.
async fn blocked(state: &AppState, from: VotedFrom, number: i64) -> Result<Response, AppError> {
    if from != VotedFrom::ProblemPage {
        let problem = VotedOn {
            number,
            title: None,
        };
        return Ok(vote_outcome::blocked(from, &problem));
    }
    let Some(problem) = infrastructure::by_number(&state.pool, number, None).await? else {
        return Ok(vote_outcome::no_problem(number));
    };
    let problem = VotedOn {
        number,
        title: Some(&problem.title),
    };
    Ok(vote_outcome::blocked(from, &problem))
}

/// The logged-in Member removes a Problem they posted, which is erased at once, then the
/// browser is sent to the list.
///
/// The "Sí, eliminar" of the confirmation page is a plain HTML form that posts here with no
/// fields, so every answer but a cross-site request, or a number that is not one, is a `303`.
/// The Problem's row, its Votes and the Reports about it are deleted for good, whatever Votes
/// it has and whether or not it is Hidden, and a record with none of its text is kept, so its
/// number is never given again; its address answers the `404` of a number never assigned from
/// then on. Neither consent to the Privacy notice in force nor the absence of a block is
/// asked: a Blocked Member and one on an older consent remove too. The Problem was removed,
/// or this Member removed it a moment before, as when the button is pressed twice: `Location`
/// is `/?aviso=problema-eliminado`. Nobody is logged in: `/entrar?destino=problema-<number>`.
/// No Problem this Member posted has the number, as when someone else posted it or it was
/// removed long enough ago that its record no longer names them: `/problemas/<number>`, which
/// shows the Problem if anyone may see it and renders the `404` page otherwise. Nothing
/// changes on any refusal.
#[utoipa::path(
    post,
    path = "/{number}/remove",
    tag = "problems",
    operation_id = "removeProblem",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Problem's public number, from 1")),
    responses(
        (
            status = SEE_OTHER,
            description = "The Problem was removed, or already was by this Member, and \
                           `Location` is the list with `aviso=problema-eliminado`; or nothing \
                           changed and `Location` is the login page or `/problemas/<number>`.",
            headers(("Location" = String, description = "The page of the site to show next")),
        ),
        (
            status = FORBIDDEN,
            description = "The request did not come from the site itself",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = NOT_FOUND,
            description = "The number is not one a Problem could have",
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
async fn remove_problem(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
) -> Result<Response, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| problem_number(&number))
        .ok_or(AppError::NoProblem)?;
    let Some(CurrentMember(member)) = member else {
        return Ok(removal_outcome::log_in_first(number));
    };
    let member_id = member.id();
    let problems = PgProblemRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let removal =
        application::remove_problem(&problems, number, Remover::Poster(member_id), now).await;
    match removal {
        Ok(ProblemRemoved::Removed(removed)) => {
            // The number and the counts, never the title or any text: the log is not a copy of
            // what was erased (spec #249).
            tracing::info!(
                %member_id,
                number,
                votes = removed.votes,
                reports = removed.reports,
                "a Member removed a Problem"
            );
            Ok(removal_outcome::removed())
        }
        Ok(ProblemRemoved::AlreadyRemoved) => Ok(removal_outcome::removed()),
        Err(RemoveProblemError::NoProblem) => Ok(removal_outcome::no_problem(number)),
        Err(RemoveProblemError::NoMember) => Ok(removal_outcome::log_in_first(number)),
        Err(RemoveProblemError::Repository(error)) => Err(error.into()),
    }
}
