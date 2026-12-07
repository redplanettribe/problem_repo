use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};

use super::models::Problem;
use super::queries;
use crate::app::AppState;
use crate::error::AppError;
use crate::pagination::{Page, PageParams, PageRequest};

pub fn routes() -> Router<AppState> {
    Router::new().route("/", get(list))
}

async fn list(
    State(state): State<AppState>,
    params: Result<Query<PageParams>, QueryRejection>,
) -> Result<Json<Page<Problem>>, AppError> {
    let Query(params) = params?;
    let page = PageRequest::try_from(params)?;
    let items = queries::list(&state.pool, page).await?;
    let total = queries::count(&state.pool).await?;
    Ok(Json(Page::new(page, items, total)))
}
