//! Probes outside the versioned API contract (ADR 0003): `live` never touches the database,
//! `ready` checks it with `SELECT 1`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use serde::Serialize;

use crate::app::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/live", get(live))
        .route("/ready", get(ready))
}

#[derive(Serialize)]
struct Live {
    version: &'static str,
}

async fn live(State(state): State<AppState>) -> Json<Live> {
    Json(Live {
        version: state.version,
    })
}

#[derive(Serialize)]
struct Ready {
    status: &'static str,
}

async fn ready(State(state): State<AppState>) -> (StatusCode, Json<Ready>) {
    match sqlx::query("SELECT 1").execute(&state.pool).await {
        Ok(_) => (StatusCode::OK, Json(Ready { status: "ready" })),
        Err(error) => {
            tracing::warn!(%error, "readiness check failed: database unavailable");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(Ready {
                    status: "unavailable",
                }),
            )
        }
    }
}
