use axum::routing::get;
use axum::{Json, Router, middleware};
use sqlx::PgPool;
use utoipa::openapi::OpenApi;
use utoipa::openapi::security::{ApiKey, ApiKeyValue, SecurityScheme};
use utoipa::{Modify, OpenApi as _};
use utoipa_axum::router::OpenApiRouter;

use crate::http::csrf::{self, PublicOrigin};
use crate::http::error;
use crate::platform::telemetry;
use crate::{health, members, problems};

/// Shared state handed to every handler.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    /// The build's git SHA, or `dev` for local builds.
    pub version: &'static str,
    /// The origin the site is served from, which the CSRF check compares `Origin` with.
    pub public_origin: PublicOrigin,
}

/// The document's root; the paths and schemas come from the handlers' `#[utoipa::path]`.
#[derive(utoipa::OpenApi)]
#[openapi(
    info(
        title = "Problem Repository API",
        description = "The REST API behind the Problem Repository site. Health probes sit \
                       outside the versioned `/api/v1` contract."
    ),
    modifiers(&SessionCookieScheme)
)]
struct ApiDoc;

/// Adds the security scheme a route names, as `sessionCookie`, when it needs a **Member**.
struct SessionCookieScheme;

impl Modify for SessionCookieScheme {
    fn modify(&self, document: &mut OpenApi) {
        let scheme = ApiKeyValue::with_description(
            members::SESSION_COOKIE,
            "The session of a logged-in Member. The API sets it at login and clears it at \
             logout; a browser sends it by itself.",
        );
        document
            .components
            .get_or_insert_default()
            .add_security_scheme(
                "sessionCookie",
                SecurityScheme::ApiKey(ApiKey::Cookie(scheme)),
            );
    }
}

/// Where the API serves its own OpenAPI document.
const OPENAPI_PATH: &str = "/api/v1/openapi.json";

/// Every documented route, collecting the OpenAPI document as it registers them.
fn documented_routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::with_openapi(ApiDoc::openapi())
        .nest("/api/health", health::routes())
        .nest("/api/v1", members::routes())
        .nest("/api/v1/problems", problems::routes())
}

pub fn router(state: AppState) -> Router {
    let (router, document) = documented_routes().split_for_parts();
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
        // Around every route and both fallbacks, so a write route added later is protected
        // without asking for it (ADR 0011).
        .layer(middleware::from_fn_with_state(
            state.clone(),
            csrf::refuse_cross_site_writes,
        ))
        .with_state(state);
    telemetry::with_request_id(router)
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
