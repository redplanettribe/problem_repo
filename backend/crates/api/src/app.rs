use axum::Router;
use sqlx::PgPool;

use crate::{error, health, problems};

/// Shared state handed to every handler.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    /// The build's git SHA, or `dev` for local builds.
    pub version: &'static str,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .nest("/api/health", health::routes())
        .nest("/api/v1/problems", problems::routes())
        .fallback(error::not_found)
        .method_not_allowed_fallback(error::method_not_allowed)
        .with_state(state)
}
