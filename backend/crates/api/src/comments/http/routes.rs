use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use domain::members::MemberId;
use domain::problems::{PostId, PostKind, PostNumber};
use sqlx::PgPool;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::requests::ThreadPageParams;
use super::responses::{CommentedPostResponse, SingleCommentResponse, ThreadPageResponse};
use crate::app::AppState;
use crate::comments::infrastructure;
use crate::http::error::{AppError, ProblemDetails};
use crate::http::pagination::PageRequest;
use crate::members::CurrentMember;
use crate::problems::{self, post_number};
use crate::solutions;

/// How many **Comments** directly under a **Post** a page of its thread holds, each with every
/// one of its **Replies** (spec #480, "The thread").
const COMMENTS_PER_PAGE: u32 = 20;

/// The route of the thread of a **Problem**, relative to where `app` nests the Problems' routes,
/// with its OpenAPI path: a **Comment** hangs from the **Post** it is under.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(problem_thread))
}

/// The route of the thread of a **Solution**, relative to where `app` nests the Solutions' own
/// routes.
pub fn solution_routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(solution_thread))
}

/// The route of one **Comment**, relative to where `app` nests the Comments' own routes: its
/// number is unique across the site, so it names no **Post** (ADR 0029).
pub fn comment_routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(read_comment))
}

/// One page of the Comments under a Problem, oldest first, for anyone, logged in or not: 20
/// Comments directly under it, each with every one of its Replies, oldest first too, with how many
/// pages there are and how many Comments, Replies included.
///
/// Each says who posted it, with their Avatar, or nobody once they left the site, whether they
/// are who posted the Problem, when it was written and last edited, and its text split into plain
/// text and links. A removed Comment with a Reply in view leaves a place that says so, and nothing
/// else of it. A Hidden Comment is read by its own Member alone, marked as such; to anyone else it
/// leaves a place that says it is not available while a Reply under it is in view, and nothing
/// otherwise. Either place takes one of the 20 for those who see it, so the pages are counted for
/// the person asking. The count of Comments is the same for everyone, with no Hidden one and no
/// place of a removed one.
///
/// A page past the last is not a `404`: it holds no Comments, and `totalPages` says which the last
/// one is. The thread of a Hidden Problem is read only by the logged-in Member who posted the
/// Problem; to anyone else it answers the same `404` as a number no Problem has.
#[utoipa::path(
    get,
    path = "/{number}/comments",
    tag = "comments",
    operation_id = "readProblemThread",
    security((), ("sessionCookie" = [])),
    params(
        ("number" = i64, Path, description = "The Problem's public number, from 1"),
        ThreadPageParams,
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
    params: Result<Query<ThreadPageParams>, QueryRejection>,
) -> Result<Json<ThreadPageResponse>, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| post_number(&number))
        .ok_or(AppError::NoProblem)?;
    let page = page_asked_for(params)?;
    let reader = member.map(|CurrentMember(member)| member.id());
    let problem = problems::by_number(&state.pool, number, reader)
        .await?
        .ok_or(AppError::NoProblem)?;
    let post = PostId::problem(problem.id);
    thread(
        &state.pool,
        post,
        problem.posted_by.as_deref(),
        reader,
        page,
    )
    .await
}

/// One page of the Comments under a Solution, oldest first, for anyone, logged in or not.
///
/// What it answers, how it is paged and what it leaves out are those of the thread of a Problem.
/// The thread of a Hidden Solution is read only by the logged-in Member who posted the Solution;
/// to anyone else it answers the same `404` as a number no Solution has.
#[utoipa::path(
    get,
    path = "/{number}/comments",
    tag = "comments",
    operation_id = "readSolutionThread",
    security((), ("sessionCookie" = [])),
    params(
        ("number" = i64, Path, description = "The Solution's public number, from 1"),
        ThreadPageParams,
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
    params: Result<Query<ThreadPageParams>, QueryRejection>,
) -> Result<Json<ThreadPageResponse>, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| post_number(&number))
        .ok_or(AppError::NoSolution)?;
    let page = page_asked_for(params)?;
    let reader = member.map(|CurrentMember(member)| member.id());
    let solution = solutions::by_number(&state.pool, number, reader)
        .await?
        .ok_or(AppError::NoSolution)?;
    let post = PostId::solution(solution.id);
    thread(
        &state.pool,
        post,
        solution.posted_by.as_deref(),
        reader,
        page,
    )
    .await
}

/// One Comment, a Reply or not, for anyone, logged in or not: the Post it is under, the page of
/// that Post's thread that holds it for the person asking, and its text split into plain text and
/// links.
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
    let comment = infrastructure::single_comment(&state.pool, number, reader)
        .await?
        .ok_or(AppError::NoComment)?;
    let (post, commented) = post_seen_by(&state.pool, comment.post, reader)
        .await?
        .ok_or(AppError::NoComment)?;
    let holds_it = comment.directly_under_the_post;
    let before = infrastructure::count_before(&state.pool, post, holds_it, reader).await?;
    let page = before / i64::from(COMMENTS_PER_PAGE) + 1;
    Ok(Json(SingleCommentResponse::new(&comment, commented, page)))
}

/// The id of `post` and what names it in the answer, or `None` when `reader` does not see it.
async fn post_seen_by(
    pool: &PgPool,
    post: PostNumber,
    reader: Option<MemberId>,
) -> Result<Option<(PostId, CommentedPostResponse)>, sqlx::Error> {
    Ok(match post.kind {
        PostKind::Problem => problems::by_number(pool, post.number, reader)
            .await?
            .map(|problem| {
                let named = CommentedPostResponse::new(post, &problem.title);
                (PostId::problem(problem.id), named)
            }),
        PostKind::Solution => {
            solutions::by_number(pool, post.number, reader)
                .await?
                .map(|solution| {
                    let named = CommentedPostResponse::new(post, &solution.name);
                    (PostId::solution(solution.id), named)
                })
        }
    })
}

fn page_asked_for(
    params: Result<Query<ThreadPageParams>, QueryRejection>,
) -> Result<PageRequest, AppError> {
    let Query(params) = params?;
    PageRequest::of_size(params.page, COMMENTS_PER_PAGE)
}

/// The page `page` of the thread of `post` for `reader`, who sees the **Post**, which `post_posted_by` posted.
async fn thread(
    pool: &PgPool,
    post: PostId,
    post_posted_by: Option<&str>,
    reader: Option<MemberId>,
    page: PageRequest,
) -> Result<Json<ThreadPageResponse>, AppError> {
    let (limit, offset) = (page.limit(), page.offset());
    let comments = infrastructure::thread_page(pool, post, reader, limit, offset).await?;
    let count = infrastructure::count_thread(pool, post, reader).await?;
    Ok(Json(ThreadPageResponse::new(
        page,
        comments,
        &count,
        post_posted_by,
    )))
}
