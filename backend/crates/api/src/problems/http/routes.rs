use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::responses::ProblemResponse;
use crate::app::AppState;
use crate::http::error::{AppError, ProblemDetails};
use crate::http::pagination::{Page, PageParams, PageRequest};
use crate::problems::infrastructure;

/// The feature's routes, relative to where `app` nests them, with their OpenAPI paths.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list))
        .routes(routes!(read))
}

/// One page of Problems, newest first.
#[utoipa::path(
    get,
    path = "",
    tag = "problems",
    operation_id = "listProblems",
    params(PageParams),
    responses(
        (status = OK, description = "A page of Problems", body = Page<ProblemResponse>),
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
) -> Result<Json<Page<ProblemResponse>>, AppError> {
    let Query(params) = params?;
    let page = PageRequest::try_from(params)?;
    let problems = infrastructure::list(&state.pool, page.limit(), page.offset()).await?;
    let total = infrastructure::count(&state.pool).await?;
    let items = problems.into_iter().map(ProblemResponse::from).collect();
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
    // Anything that cannot be an assigned number (0, a sign, a fraction, too large for the
    // column) names no Problem, so it is a 404 like a number never assigned, never a 400.
    let number = number
        .ok()
        .and_then(|Path(number)| number.parse::<i64>().ok())
        .filter(|number| *number > 0)
        .ok_or(AppError::NoProblem)?;
    let problem = infrastructure::by_number(&state.pool, number)
        .await?
        .ok_or(AppError::NoProblem)?;
    Ok(Json(ProblemResponse::from(problem)))
}
