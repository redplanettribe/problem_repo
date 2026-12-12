use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::responses::{ProblemListItemResponse, ProblemResponse, ProblemSitemapEntryResponse};
use crate::app::AppState;
use crate::http::error::{AppError, ProblemDetails};
use crate::http::pagination::{Page, PageParams, PageRequest};
use crate::problems::infrastructure;

/// The feature's routes, relative to where `app` nests them, with their OpenAPI paths.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list))
        .routes(routes!(read))
        .routes(routes!(sitemap))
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
#[utoipa::path(
    get,
    path = "/{number}",
    tag = "problems",
    operation_id = "readProblem",
    params(("number" = i64, Path, description = "The Problem's public number, from 1")),
    responses(
        (status = OK, description = "The Problem", body = ProblemResponse),
        (
            status = NOT_FOUND,
            description = "No visible Problem has this number, or it is not a number at all",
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
    number: Result<Path<String>, PathRejection>,
) -> Result<Json<ProblemResponse>, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| problem_number(&number))
        .ok_or(AppError::NoProblem)?;
    let problem = infrastructure::by_number(&state.pool, number)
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

/// A Problem's number as the site writes it (ADR 0018): digits only, no sign, no leading zero,
/// and small enough for the column. Anything else names no Problem, so it is a 404 like a
/// number never assigned, never a 400, and one Problem never answers at two numbers' spellings.
fn problem_number(text: &str) -> Option<i64> {
    let written_as_the_site_writes_it = text.bytes().all(|byte| byte.is_ascii_digit())
        && !text.starts_with('0')
        && !text.is_empty();
    written_as_the_site_writes_it
        .then(|| text.parse().ok())
        .flatten()
}
