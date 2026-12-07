use axum::Router;
use sqlx::PgPool;

use crate::health;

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
        .with_state(state)
}
