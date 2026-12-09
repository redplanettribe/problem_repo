use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::responses::ProblemResponse;
use crate::app::AppState;
use crate::http::error::{AppError, ProblemDetails};
use crate::http::pagination::{Page, PageParams, PageRequest};
use crate::problems::infrastructure;

/// The feature's routes, relative to where `app` nests them, with their OpenAPI paths.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(list))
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
