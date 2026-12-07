//! Probes outside the versioned API contract (ADR 0003): `live` never touches the database,
//! `ready` checks it with a compile-checked `SELECT 1`.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(live))
        .routes(routes!(ready))
}

#[derive(Serialize, ToSchema)]
struct Live {
    /// The build's git SHA, or `dev` for local builds.
    version: &'static str,
}

/// Liveness: the process answers. Never touches the database.
#[utoipa::path(
    get,
    path = "/live",
    tag = "health",
    operation_id = "getLive",
    responses((status = OK, description = "The process is alive", body = Live)),
)]
async fn live(State(state): State<AppState>) -> Json<Live> {
    Json(Live {
        version: state.version,
    })
}

#[derive(Serialize, ToSchema)]
struct Ready {
    status: ReadyStatus,
}

/// `ready` when the database answers, `unavailable` otherwise.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
enum ReadyStatus {
    Ready,
    Unavailable,
}

/// Readiness: the database answers `SELECT 1`.
#[utoipa::path(
    get,
    path = "/ready",
    tag = "health",
    operation_id = "getReady",
    responses(
        (status = OK, description = "The database answers", body = Ready),
        (status = SERVICE_UNAVAILABLE, description = "The database is unavailable", body = Ready),
    ),
)]
async fn ready(State(state): State<AppState>) -> (StatusCode, Json<Ready>) {
    // Aliased because the macros need a valid column name, not `?column?`; the value is unused.
    match sqlx::query_scalar!(r#"SELECT 1 AS "one!""#)
        .fetch_one(&state.pool)
        .await
    {
        Ok(_) => (
            StatusCode::OK,
            Json(Ready {
                status: ReadyStatus::Ready,
            }),
        ),
        Err(error) => {
            tracing::warn!(%error, "readiness check failed: database unavailable");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(Ready {
                    status: ReadyStatus::Unavailable,
                }),
            )
        }
    }
}
