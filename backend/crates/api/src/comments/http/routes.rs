use axum::extract::rejection::{FormRejection, PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::response::Response;
use axum::{Form, Json};
use domain::comments::ThreadOrder;
use domain::comments::application::{self, CommentingState, SentTo};
use domain::members::Member;
use domain::problems::{PostId, PostNumber};
use time::OffsetDateTime;
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::editing;
use super::outcome_codes::{CommentEditPageError, OwnCommentsPageNotice};
use super::own_comments;
use super::removing;
use super::requests::{
    CommentEditForm, CommentForm, CommentPageParams, CommentRemovalForm, CommentVoteForm,
    ReplyForm, ThreadOrderParams,
};
use super::responses::{
    CommentedPostResponse, OwnCommentResponse, OwnCommentToRemoveResponse, SingleCommentResponse,
    ThreadPageResponse,
};
use super::seen_comment::comment_seen_by;
use super::voting;
use super::writing::{self, SentForm};
use crate::app::AppState;
use crate::comments::infrastructure::{self, PgCommentRepository};
use crate::http::error::{AppError, ProblemDetails};
use crate::http::pagination::{Page, PageRequest};
use crate::members::{CONSENT_VERSION, CurrentMember, PgMemberRepository};
use crate::problems::{self, VoteAction, post_number};
use crate::solutions;

/// How many **Comments** directly under a **Post** a page of its thread holds, each with every
/// one of its **Replies** (spec #480, "The thread"), and how many of either a page of a **Member's** own
/// list holds.
pub(super) const COMMENTS_PER_PAGE: u32 = 20;

/// The outcome codes the feature's own pages can receive, which no route returns: they travel in a
/// `Location`, and the site types its copy with them (ADR 0028). The groups that a **Post's** page
/// nests come with its sets.
#[derive(OpenApi)]
#[openapi(components(schemas(CommentEditPageError, OwnCommentsPageNotice)))]
struct OutcomeCodes;

/// The routes of the thread of a **Problem**, which read it and write in it, relative to where `app`
/// nests the Problems' routes, with its OpenAPI path: a **Comment** hangs from the **Post** it is
/// under.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(problem_thread, write_problem_comment))
}

/// The routes of the thread of a **Solution**, relative to where `app` nests the Solutions' own
/// routes.
pub fn solution_routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(solution_thread, write_solution_comment))
}

/// The routes of one **Comment**, which read it, answer it, edit it, remove it, and cast and
/// withdraw a **Vote** on it, relative to where `app` nests the Comments' own routes: its number is
/// unique across the site, so it names no **Post** (ADR 0029).
pub fn comment_routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::with_openapi(OutcomeCodes::openapi())
        .routes(routes!(read_comment))
        .routes(routes!(write_reply))
        .routes(routes!(edit_comment))
        .routes(routes!(remove_comment))
        .routes(routes!(cast_comment_vote))
        .routes(routes!(withdraw_comment_vote))
}

/// The routes a **Member** reads their own **Comments** by, relative to where `app` nests those of the
/// **Member** who is logged in.
pub fn own_comment_routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(read_own_comments))
        .routes(routes!(read_own_comment))
}

/// One page of the Comments under a Problem, for anyone, logged in or not: 20 Comments directly
/// under it, each with every one of its Replies, with how many pages there are and how many
/// Comments, Replies included.
///
/// They read most voted first, equal counts oldest first, or newest first with `orden=recientes`;
/// the Replies under each read oldest first in both, and their Votes do not move it. The place of a
/// removed or Hidden Comment, which its own Member reads there, is ordered as having no Votes. `order`
/// names the order read.
///
/// Each says who posted it, with their Avatar, or nobody once they left the site, whether they are
/// who posted the Problem, when it was written and last edited, and its text split into plain text
/// and links. Each says too how many Votes it holds, never who cast them, and whether the Member
/// asking holds one; the count is null while the Comment or the Problem is Hidden. A removed
/// Comment with a Reply in view leaves a place that says so, and nothing else of it. A Hidden
/// Comment is read by its own Member alone, marked as such; to anyone else it leaves a place that
/// says it is not available while a Reply under it is in view, and nothing otherwise. Either place
/// takes one of the 20 for those who see it, so the pages are counted for the person asking. The
/// count of Comments is the same for everyone, with no Hidden one and no place of a removed one.
///
/// A page past the last is not a `404`: it holds no Comments, and `totalPages` says which the last
/// one is. `commenting` says whether the Member asking may write now, and is null when nobody is
/// logged in: a consent to an older Privacy notice, then a block, then a cap of the whole site or the
/// Member's daily one, with the wait. The cap by the minute is judged only when a Comment is sent. The thread of a Hidden Problem is read only
/// by the logged-in Member who posted the Problem; to anyone else it answers the same `404` as a
/// number no Problem has.
#[utoipa::path(
    get,
    path = "/{number}/comments",
    tag = "comments",
    operation_id = "readProblemThread",
    security((), ("sessionCookie" = [])),
    params(
        ("number" = i64, Path, description = "The Problem's public number, from 1"),
        CommentPageParams,
        ThreadOrderParams,
    ),
    responses(
        (status = OK, description = "The page of the thread", body = ThreadPageResponse),
        (
            status = BAD_REQUEST,
            description = "Invalid query parameters",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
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
async fn problem_thread(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    params: Result<Query<CommentPageParams>, QueryRejection>,
    order: Result<Query<ThreadOrderParams>, QueryRejection>,
) -> Result<Json<ThreadPageResponse>, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| post_number(&number))
        .ok_or(AppError::NoProblem)?;
    let page = page_asked_for(params)?;
    let Query(order) = order?;
    let reader = member.as_ref().map(|CurrentMember(member)| member.id());
    let problem = problems::by_number(&state.pool, number, reader)
        .await?
        .ok_or(AppError::NoProblem)?;
    let post = ReadPost {
        id: PostId::problem(problem.id),
        posted_by: problem.posted_by.as_deref(),
        hidden: problem.hidden,
    };
    thread(&state, &post, member.as_ref(), page, order.into()).await
}

/// One page of the Comments under a Solution, for anyone, logged in or not.
///
/// What it answers, how it is ordered and paged and what it leaves out are those of the thread of
/// a Problem. The thread of a Hidden Solution is read only by the logged-in Member who posted the
/// Solution; to anyone else it answers the same `404` as a number no Solution has.
#[utoipa::path(
    get,
    path = "/{number}/comments",
    tag = "comments",
    operation_id = "readSolutionThread",
    security((), ("sessionCookie" = [])),
    params(
        ("number" = i64, Path, description = "The Solution's public number, from 1"),
        CommentPageParams,
        ThreadOrderParams,
    ),
    responses(
        (status = OK, description = "The page of the thread", body = ThreadPageResponse),
        (
            status = BAD_REQUEST,
            description = "Invalid query parameters",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = NOT_FOUND,
            description = "No Solution the person asking may see has this number, or it is not a \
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
async fn solution_thread(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    params: Result<Query<CommentPageParams>, QueryRejection>,
    order: Result<Query<ThreadOrderParams>, QueryRejection>,
) -> Result<Json<ThreadPageResponse>, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| post_number(&number))
        .ok_or(AppError::NoSolution)?;
    let page = page_asked_for(params)?;
    let Query(order) = order?;
    let reader = member.as_ref().map(|CurrentMember(member)| member.id());
    let solution = solutions::by_number(&state.pool, number, reader)
        .await?
        .ok_or(AppError::NoSolution)?;
    let post = ReadPost {
        id: PostId::solution(solution.id),
        posted_by: solution.posted_by.as_deref(),
        hidden: solution.hidden,
    };
    thread(&state, &post, member.as_ref(), page, order.into()).await
}

/// One Comment, a Reply or not, for anyone, logged in or not: the Post it is under, the page of
/// that Post's thread, in its default order, that holds it for the person asking, its text split into
/// plain text and links, and, to the logged-in Member who posted it alone, how many Votes go when they
/// remove it.
///
/// A Reply's page is that of the Comment it hangs under. A number no Comment was ever given answers
/// `404`, and the same `404` answers for a removed Comment, though its place may stand in the
/// thread, for a Hidden one, to anyone but the logged-in Member who posted it, and for one under a
/// Hidden Post, to anyone but the logged-in Member who posted the Post.
#[utoipa::path(
    get,
    path = "/{number}",
    tag = "comments",
    operation_id = "readComment",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Comment's public number, from 1")),
    responses(
        (status = OK, description = "The Comment", body = SingleCommentResponse),
        (
            status = NOT_FOUND,
            description = "No Comment the person asking may see has this number, or it is not a \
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
async fn read_comment(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
) -> Result<Json<SingleCommentResponse>, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| post_number(&number))
        .ok_or(AppError::NoComment)?;
    let reader = member.map(|CurrentMember(member)| member.id());
    let seen = comment_seen_by(&state.pool, number, reader)
        .await?
        .ok_or(AppError::NoComment)?;
    let page = seen
        .page_for(&state.pool, reader, ThreadOrder::default())
        .await?;
    let stored_votes = match reader {
        Some(reader) => infrastructure::stored_votes_on_own(&state.pool, reader, number).await?,
        None => None,
    };
    let post = CommentedPostResponse::new(seen.comment.post, &seen.post_title);
    let comment = SingleCommentResponse::new(&seen.comment, post, page, stored_votes);
    Ok(Json(comment))
}

/// A logged-in Member writes a Comment directly under a Problem, which appears on the site at once,
/// then the browser is sent to it.
///
/// The form at the end of the thread posts here, as a plain HTML form, so every answer but a
/// malformed or cross-site request, or a number that is not one, is a `303`. The text is stored
/// trimmed, with its line endings made `\n` and runs of blank lines made one. How old the Problem is
/// does not count.
///
/// Every answer that leads to a page of the thread leads to one in the order `orden` names, whose
/// address carries `orden=recientes` when that is the order.
///
/// Written, `Location` is the page of the thread that holds the Comment, at `#comentario-<number>`,
/// with an `aviso` of `ProblemPageNotice`. So it is when the same Member wrote the same text directly
/// under this Problem in the last 10 minutes, as a form sent twice does: it leads to the first one,
/// and nothing is stored. The one that fills a site-wide cap is also emailed to the Operator.
///
/// The checks run in this order, and the first that fails answers; nothing is stored on any refusal.
/// Nobody is logged in: `Location` is `/entrar?destino=problema-<number>-comentar`. The Member's
/// consent is to an older Privacy notice: `/privacidad/aceptar`. The rest lead back to the form, the
/// page of the thread that `page` names at `#comentar`, with an `error` of `ProblemPageError`, a code
/// of `CommentCode`, and with the text sent after it as `text`: the Member is Blocked; the text is
/// blank or over 2,000 characters; the Problem is Hidden and the Member posted it; they wrote the same
/// text directly under it before, whose number is `comentario`; or a cap is reached, the site-wide ones
/// first, with the wait as `minutos` or `horas`. When the address would pass 28 KiB, the text is left
/// out and it ends with `incompleto=1`. No Problem the Member sees has the number: whatever else is
/// wrong with the form, `Location` is `/problemas/<number>`, which renders the `404` page.
#[utoipa::path(
    post,
    path = "/{number}/comments",
    tag = "comments",
    operation_id = "writeProblemComment",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Problem's public number, from 1")),
    request_body(content = CommentForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Comment was written, or the same one was moments before, and \
                           `Location` is its place in the thread with an `aviso`; or it was \
                           refused and `Location` is the login page, the page that asks to \
                           accept the Privacy notice, or the form with an `error`; or the \
                           page of the site with the number, which is the `404` one.",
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
async fn write_problem_comment(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<CommentForm>, FormRejection>,
) -> Result<Response, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| post_number(&number))
        .ok_or(AppError::NoProblem)?;
    write_under(&state, member, PostNumber::problem(number), form).await
}

/// A logged-in Member writes a Comment directly under a Solution, which appears on the site at once,
/// then the browser is sent to it.
///
/// The form, its rules, its caps and its answers are those of a Comment under a Problem, and the
/// Comments under both kinds, Replies included, are counted together. The pages are the Solution's:
/// `/soluciones/<number>-<slug>`, with an `aviso` of `SolutionPageNotice` or an `error` of
/// `SolutionPageError`, `/entrar?destino=solucion-<number>-comentar` when nobody is logged in, and
/// `/soluciones/<number>` when no Solution the Member sees has the number.
#[utoipa::path(
    post,
    path = "/{number}/comments",
    tag = "comments",
    operation_id = "writeSolutionComment",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Solution's public number, from 1")),
    request_body(content = CommentForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Comment was written, or the same one was moments before, and \
                           `Location` is its place in the thread with an `aviso`; or it was \
                           refused and `Location` is the login page, the page that asks to \
                           accept the Privacy notice, or the form with an `error`; or the \
                           page of the site with the number, which is the `404` one.",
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
            description = "The number is not one a Solution could have",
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
async fn write_solution_comment(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<CommentForm>, FormRejection>,
) -> Result<Response, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| post_number(&number))
        .ok_or(AppError::NoSolution)?;
    write_under(&state, member, PostNumber::solution(number), form).await
}

/// A logged-in Member answers a Comment, or a Reply, with a Reply, which appears on the site at once,
/// then the browser is sent to it.
///
/// The form under each Comment and each Reply posts here. The Reply is written on the Post of the
/// Comment answered and hangs under it, or under the one above it when that is a Reply itself. The
/// form, its rules, its caps and its answers are those of a Comment under a Problem, with the page of
/// the Post of either kind. The same text is a repeat when the Member wrote it under the same Comment.
///
/// Nobody is logged in: `Location` is `/entrar?destino=problema-<number>-comentario-<number>`, or the
/// same with `solucion-`, or `/entrar` alone when nobody sees such a Comment. A refusal leads to the
/// page of the thread that holds the Comment answered now, at the form under it,
/// `#responder-<number>`, with that number as `responder` before what else travels with the code. One
/// more than a Comment under a Problem has: 100 Replies hang there already, judged after the repeat and
/// before the caps.
///
/// The Comment answered, or the one above it, was removed or is Hidden, judged after the Post: the
/// Reply cannot go back to that form, so `Location` is the form at the end of the thread of the Post
/// that `post` names, on the page that `page` names, `#comentar`, with no `responder`. A number never
/// given answers the same, so that nothing tells it from a Hidden one. Without a `post`, it is
/// `/comentarios/<number>`, which renders the `404` page. A text refused, which is judged first,
/// leads to the same form then, with its own code.
#[utoipa::path(
    post,
    path = "/{number}/replies",
    tag = "comments",
    operation_id = "writeReply",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The public number of the Comment answered, from 1")),
    request_body(content = ReplyForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Reply was written, or the same one was moments before, and \
                           `Location` is its place in the thread with an `aviso`; or it was \
                           refused and `Location` is the login page, the page that asks to \
                           accept the Privacy notice, or the form with an `error`; or the \
                           page of the site with the number, which is the `404` one.",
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
            description = "The number is not one a Comment could have",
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
async fn write_reply(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<ReplyForm>, FormRejection>,
) -> Result<Response, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| post_number(&number))
        .ok_or(AppError::NoComment)?;
    // Nobody logged in is the first check, so it answers before the body is read.
    let Some(CurrentMember(member)) = member else {
        return writing::log_in_first(&state.pool, SentTo::Comment(number)).await;
    };
    let Form(form) = form?;
    writing::write(&state, &member, &SentForm::under(number, &form)).await
}

/// The logged-in Member edits the text of a Comment they posted, a Reply or not, however old it is,
/// then the browser is sent back to it.
///
/// The edit form is a plain HTML form that posts here, so every answer but a malformed or cross-site
/// request, or a number that is not one, is a `303`. The text is cleaned as that of a new Comment. The
/// edit overwrites the text, keeps no earlier version and marks the Comment edited; one that changes
/// nothing writes nothing and marks nothing. No cap counts an edit, and it is not compared with the
/// Member's other Comments.
///
/// Saved, or with nothing to change, `Location` is the page of the thread, in its default order, that
/// holds the Comment, at `#comentario-<number>`, with an `aviso` of `ProblemPageNotice` or of
/// `SolutionPageNotice`, by the kind of its Post.
///
/// The checks run in this order, and the first that fails answers; nothing is written on any refusal.
/// Nobody is logged in: `Location` is the login page, which leads back to the Comment as for a Reply to
/// it. The Member's consent is to an older Privacy notice: `/privacidad/aceptar`. The Member is
/// Blocked: the edit page. No Comment this Member posted has the number, a removed one whose place
/// stands included: `/comentarios/<number>`, which renders the `404` page. The rest lead to the edit
/// page: its Post is Hidden; it is Hidden; the text is blank or over 2,000 characters.
///
/// The edit page is `/problemas/<number>-<slug>/comentarios/<number>/editar`, or the same under
/// `/soluciones/`, with an `error` of `CommentEditPageError` and the text sent after it as `text`, left
/// out for `incompleto=1` when the address would pass 28 KiB. When the Member sees no such Comment, as
/// under a Hidden Post somebody else posted, it is `/comentarios/<number>` instead.
#[utoipa::path(
    post,
    path = "/{number}/edit",
    tag = "comments",
    operation_id = "editComment",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Comment's public number, from 1")),
    request_body(content = CommentEditForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The edit was saved, or changed nothing, and `Location` is the \
                           Comment's place in the thread with an `aviso`; or it was refused and \
                           `Location` is the login page, the page that asks to accept the \
                           Privacy notice, the edit page with an `error`, or the `404` page.",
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
            description = "The number is not one a Comment could have",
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
async fn edit_comment(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<CommentEditForm>, FormRejection>,
) -> Result<Response, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| post_number(&number))
        .ok_or(AppError::NoComment)?;
    // Nobody logged in is the first check, so it answers before the body is read.
    let Some(CurrentMember(member)) = member else {
        return writing::log_in_first(&state.pool, SentTo::Comment(number)).await;
    };
    let Form(form) = form?;
    editing::edit(&state, &member, number, &form).await
}

/// The logged-in Member removes a Comment they posted, a Reply or not, which is erased at once, then the
/// browser is sent back to the thread.
///
/// The "Sí, eliminar" of the confirmation page is a plain HTML form that posts here, so every answer but
/// a malformed or cross-site request, or a number that is not one, is a `303`. The text and the Reports
/// about it are deleted for good, whether or not it or its Post is Hidden. The Replies under it are other
/// Members' words and stay, under a place that says only that a Comment was removed; that place goes
/// with its last Reply. A record with none of the text is kept, so its number is never given again.
/// Neither consent to the Privacy notice in force nor the absence of a block is asked: a Blocked Member
/// and one on an older consent remove too.
///
/// The Comment was removed, or this Member removed it a moment before, as when the button is pressed
/// twice: `Location` is the thread of the Post that `post` names, in its default order, on the page that
/// `page` names, or the last one when it has fewer by now, at `#comentarios`, with an `aviso` of
/// `ProblemPageNotice` or of `SolutionPageNotice`. It is the Member's own list, `/perfil/comentarios`, with an `aviso` of
/// `OwnCommentsPageNotice`, when `post` names none, as the form reached from the list does, on the page
/// that `page` names or the last one; and on its first page when the Member sees no such Post, as when
/// somebody else's was Hidden, or when their consent is to an older Privacy notice, since the thread
/// would send them on to accept the one in force.
///
/// Nobody is logged in: `Location` is the login page, which leads back to the Comment as for a Reply to
/// it. No Comment this Member posted has the number, as when someone else posted it, whoever posted the
/// Post included, or it was removed long enough ago that its record no longer names them:
/// `/comentarios/<number>`, which renders the `404` page. Nothing changes on either.
#[utoipa::path(
    post,
    path = "/{number}/remove",
    tag = "comments",
    operation_id = "removeComment",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Comment's public number, from 1")),
    request_body(content = CommentRemovalForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Comment was removed, or already was by this Member, and \
                           `Location` is the thread or the Member's own list, with an \
                           `aviso`; or nothing changed and `Location` is the login page or the `404` one.",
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
            description = "The number is not one a Comment could have",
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
async fn remove_comment(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<CommentRemovalForm>, FormRejection>,
) -> Result<Response, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| post_number(&number))
        .ok_or(AppError::NoComment)?;
    // Nobody logged in is the first check, so it answers before the body is read.
    let Some(CurrentMember(member)) = member else {
        return writing::log_in_first(&state.pool, SentTo::Comment(number)).await;
    };
    let Form(form) = form?;
    removing::remove(&state.pool, &member, number, &form).await
}

/// A logged-in Member casts a Vote on a Comment, a Reply or not, which says that it deserves to be read,
/// then the browser is sent back to it.
///
/// The pill of a Comment is a plain HTML form that posts here, and another that withdraws: two actions,
/// not a toggle, each safe to repeat. A Member who already holds a Vote on it is answered the same and
/// keeps the one they hold. They may vote for a Comment they posted. No cap of any kind counts a Vote,
/// and one that closes commenting leaves voting open.
///
/// Cast, or already so, `Location` is the page of the thread that holds the Comment at that moment, in
/// the order `orden` names, at `#comentario-<number>`: `/problemas/<number>-<slug>` or
/// `/soluciones/<number>-<slug>`, with `orden=recientes` when that is the order and `pagina` past the
/// first. The page of a Reply is that of the Comment it hangs under.
///
/// The checks run in this order, and the first that fails answers; nothing changes on any refusal.
/// Nobody is logged in: `Location` is the login page, which leads back to the Comment as for a Reply to
/// it, in the default order, and logging in casts nothing. The Member's consent is to an older Privacy
/// notice: `/privacidad/aceptar`. The Member is Blocked: the same page of the thread at `#comentarios`,
/// with the `error` `voto-comentario-bloqueado` of `CommentCode`. No Comment anyone can read has the
/// number, as when it was removed or it or its Post is Hidden, even to the Member it is posted by:
/// `/comentarios/<number>`, which renders the `404` page, for a Blocked Member too. A Reply in view
/// under a Hidden or a removed Comment is one anyone can read.
#[utoipa::path(
    post,
    path = "/{number}/vote",
    tag = "comments",
    operation_id = "castCommentVote",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Comment's public number, from 1")),
    request_body(content = CommentVoteForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Vote was cast, or already was, and `Location` is the Comment's place \
                           in the thread; or it was refused and `Location` is the login page, the \
                           page that asks to accept the Privacy notice, the head of the thread \
                           with an `error`, or the `404` page.",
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
            description = "The number is not one a Comment could have",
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
async fn cast_comment_vote(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<CommentVoteForm>, FormRejection>,
) -> Result<Response, AppError> {
    vote(&state, VoteAction::Cast, member, number, form).await
}

/// A logged-in Member withdraws their Vote on a Comment, a Reply or not, then the browser is sent back to
/// it.
///
/// It answers as casting one does, from the same checks in the same order, with the same `orden` and the
/// same addresses. A Member who holds no Vote on the Comment is answered the same as one who did, and
/// only the Member's own Vote is ever withdrawn. A Blocked Member's Vote stays.
#[utoipa::path(
    post,
    path = "/{number}/vote/withdraw",
    tag = "comments",
    operation_id = "withdrawCommentVote",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Comment's public number, from 1")),
    request_body(content = CommentVoteForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Vote was withdrawn, or there was none, and `Location` is the \
                           Comment's place in the thread; or it was refused and `Location` is the \
                           login page, the page that asks to accept the Privacy notice, the head \
                           of the thread with an `error`, or the `404` page.",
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
            description = "The number is not one a Comment could have",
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
async fn withdraw_comment_vote(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<CommentVoteForm>, FormRejection>,
) -> Result<Response, AppError> {
    vote(&state, VoteAction::Withdraw, member, number, form).await
}

/// One page of the Comments the logged-in Member wrote, under Posts of both kinds, Replies included,
/// newest first, 20 to a page. Nobody else reads it.
///
/// Theirs are all there, a Hidden one and those under a Hidden Post included, so that they can remove
/// them; of a Hidden Post somebody else posted nothing is told, not even which it is. A page past the
/// last is not a `404`: it holds none, and `total` says how many there are. The read asks neither for
/// consent to the Privacy notice in force nor for the absence of a block, as a removal does not.
#[utoipa::path(
    get,
    path = "/me/comments",
    tag = "comments",
    operation_id = "readOwnComments",
    security(("sessionCookie" = [])),
    params(CommentPageParams),
    responses(
        (status = OK, description = "The page of the list", body = Page<OwnCommentResponse>),
        (
            status = BAD_REQUEST,
            description = "Invalid query parameters",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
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
async fn read_own_comments(
    State(state): State<AppState>,
    CurrentMember(member): CurrentMember,
    params: Result<Query<CommentPageParams>, QueryRejection>,
) -> Result<Json<Page<OwnCommentResponse>>, AppError> {
    let page = page_asked_for(params)?;
    let comments = own_comments::page_of(&state.pool, member.id(), page).await?;
    Ok(Json(comments))
}

/// One of the Comments the logged-in Member wrote, a Reply or not, as their list has it and with how
/// many Votes go with it, for the page that confirms removing it from there: one under a Hidden Post
/// somebody else posted is read here and nowhere else.
#[utoipa::path(
    get,
    path = "/me/comments/{number}",
    tag = "comments",
    operation_id = "readOwnComment",
    security(("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Comment's public number, from 1")),
    responses(
        (status = OK, description = "The Comment", body = OwnCommentToRemoveResponse),
        (
            status = UNAUTHORIZED,
            description = "Nobody is logged in",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = NOT_FOUND,
            description = "No Comment the Member wrote has this number, or it is not a number at \
                           all",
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
async fn read_own_comment(
    State(state): State<AppState>,
    CurrentMember(member): CurrentMember,
    number: Result<Path<String>, PathRejection>,
) -> Result<Json<OwnCommentToRemoveResponse>, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| post_number(&number))
        .ok_or(AppError::NoComment)?;
    let comment = own_comments::numbered(&state.pool, member.id(), number)
        .await?
        .ok_or(AppError::NoComment)?;
    Ok(Json(comment))
}

/// What the forms at the end of the thread of a **Post** of either kind share.
async fn write_under(
    state: &AppState,
    member: Option<CurrentMember>,
    post: PostNumber,
    form: Result<Form<CommentForm>, FormRejection>,
) -> Result<Response, AppError> {
    // Nobody logged in is the first check, so it answers before the body is read.
    let Some(CurrentMember(member)) = member else {
        return writing::log_in_first(&state.pool, SentTo::Post(post)).await;
    };
    let Form(form) = form?;
    writing::write(state, &member, &SentForm::at_the_end(post, &form)).await
}

/// What the two forms of the pill of a **Comment** share.
async fn vote(
    state: &AppState,
    action: VoteAction,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<CommentVoteForm>, FormRejection>,
) -> Result<Response, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| post_number(&number))
        .ok_or(AppError::NoComment)?;
    // Nobody logged in is the first check, so it answers before the body is read.
    let Some(CurrentMember(member)) = member else {
        return writing::log_in_first(&state.pool, SentTo::Comment(number)).await;
    };
    let Form(form) = form?;
    voting::vote(state, action, &member, number, &form).await
}

fn page_asked_for(
    params: Result<Query<CommentPageParams>, QueryRejection>,
) -> Result<PageRequest, AppError> {
    let Query(params) = params?;
    PageRequest::of_size(params.page, COMMENTS_PER_PAGE)
}

/// What the read of a thread takes of its **Post**, of either kind, which the reader sees.
struct ReadPost<'a> {
    id: PostId,
    /// The **Username** of the **Member** it was posted by; `None` once they left the site.
    posted_by: Option<&'a str>,
    hidden: bool,
}

/// The page `page` of the thread of `post`, which `reader` sees, in `order`.
async fn thread(
    state: &AppState,
    post: &ReadPost<'_>,
    reader: Option<&CurrentMember>,
    page: PageRequest,
    order: ThreadOrder,
) -> Result<Json<ThreadPageResponse>, AppError> {
    let pool = &state.pool;
    let commenting = match reader {
        Some(CurrentMember(member)) => Some(may_comment(state, member).await?),
        None => None,
    };
    let reader = reader.map(|CurrentMember(member)| member.id());
    let (limit, offset) = (page.limit(), page.offset());
    let comments =
        infrastructure::thread_page(pool, post.id, post.hidden, reader, order, limit, offset)
            .await?;
    let count = infrastructure::count_thread(pool, post.id, reader).await?;
    Ok(Json(ThreadPageResponse::new(
        page,
        order,
        comments,
        &count,
        post.posted_by,
        commenting,
    )))
}

/// Whether `member` may write a **Comment** now, by the use case that a write is judged beside.
async fn may_comment(state: &AppState, member: &Member) -> Result<CommentingState, AppError> {
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let comments = PgCommentRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    Ok(application::commenting_state(&members, &comments, member, CONSENT_VERSION, now).await?)
}
