use axum::routing::get;
use axum::{Json, Router};
use sqlx::PgPool;
use utoipa::OpenApi as _;
use utoipa::openapi::OpenApi;
use utoipa_axum::router::OpenApiRouter;

use crate::http::client_ip::TrustedProxies;
use crate::http::error;
use crate::platform::telemetry;
use crate::{health, problems};

/// Shared state handed to every handler.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    /// The build's git SHA, or `dev` for local builds.
    pub version: &'static str,
    /// Whose `X-Forwarded-For` names the client in the request log (ADR 0003).
    pub trusted_proxies: TrustedProxies,
}

/// The document's root; the paths and schemas come from the handlers' `#[utoipa::path]`.
#[derive(utoipa::OpenApi)]
#[openapi(info(
    title = "Problem Repository API",
    description = "The REST API behind the Problem Repository site. Health probes sit outside \
                   the versioned `/api/v1` contract."
))]
struct ApiDoc;

/// Where the API serves its own OpenAPI document.
const OPENAPI_PATH: &str = "/api/v1/openapi.json";

/// Every documented route, collecting the OpenAPI document as it registers them.
fn documented_routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::with_openapi(ApiDoc::openapi())
        .nest("/api/health", health::routes())
        .nest("/api/v1/problems", problems::routes())
}

pub fn router(state: AppState) -> Router {
    let (router, document) = documented_routes().split_for_parts();
    let trusted_proxies = state.trusted_proxies.clone();
    let router = router
        .route(
            OPENAPI_PATH,
            get(move || {
                let document = document.clone();
                async move { Json(document) }
            }),
        )
        .fallback(error::not_found)
        .method_not_allowed_fallback(error::method_not_allowed)
        .with_state(state);
    telemetry::with_request_id(router, trusted_proxies)
}

/// The API contract, generated from the handlers.
pub fn openapi() -> OpenApi {
    documented_routes().into_openapi()
}

/// The contract as committed in `backend/openapi.json`: pretty-printed with a final newline.
/// The `openapi` binary writes it and a test fails when the committed file differs.
pub fn openapi_json() -> Result<String, serde_json::Error> {
    let mut json = openapi().to_pretty_json()?;
    json.push('\n');
    Ok(json)
}
