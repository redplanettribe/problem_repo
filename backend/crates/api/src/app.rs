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
use crate::{comments, health, images, members, problems, reports, solutions};

/// Shared state handed to every handler.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    /// The build's git SHA, or `dev` for local builds.
    pub version: &'static str,
    /// The origin the site is served from, which the CSRF check compares `Origin` with.
    pub public_origin: PublicOrigin,
    /// What carries a **Login code** to its address (ADR 0012), and an email to the
    /// **Operator** (spec #202).
    pub email_sender: members::SenderAdapter,
    /// What a departed **Blocked** **Login** is hashed under on the block list (ADR 0020).
    pub block_list_key: members::BlockListKey,
    /// Where pictures are kept (ADR 0024).
    pub image_store: images::StoreAdapter,
    /// What turns a file a **Member** sends into what is kept of it. Clones share the line
    /// files wait in to be decoded, so the process holds one.
    pub image_cleaner: images::JpegCleaner,
    /// What asks a **Repository's** host about it (ADR 0025).
    pub repository_hosts: solutions::HostsAdapter,
}

/// The document's root; the paths and schemas come from the handlers' `#[utoipa::path]`.
#[derive(utoipa::OpenApi)]
#[openapi(
    info(
        title = "Problem Repository API",
        description = "The REST API behind the Problem Repository site. Health probes sit \
                       outside the versioned `/api/v1` contract."
    ),
    modifiers(&CookieSchemes)
)]
struct ApiDoc;

/// Adds the security schemes a route names: `sessionCookie` when it needs a **Member**, and
/// `loginCookie` when it needs the browser's login attempt.
struct CookieSchemes;

impl Modify for CookieSchemes {
    fn modify(&self, document: &mut OpenApi) {
        let session = ApiKeyValue::with_description(
            members::SESSION_COOKIE,
            "The session of a logged-in Member. The API sets it at login and clears it at \
             logout; a browser sends it by itself.",
        );
        let login = ApiKeyValue::with_description(
            members::LOGIN_COOKIE,
            "The login attempt of one browser. The API sets it when it sends a Login code; a \
             browser sends it by itself.",
        );
        let components = document.components.get_or_insert_default();
        components.add_security_scheme(
            "sessionCookie",
            SecurityScheme::ApiKey(ApiKey::Cookie(session)),
        );
        components
            .add_security_scheme("loginCookie", SecurityScheme::ApiKey(ApiKey::Cookie(login)));
    }
}

/// Where the API serves its own OpenAPI document.
const OPENAPI_PATH: &str = "/api/v1/openapi.json";

/// Every documented route, collecting the OpenAPI document as it registers them.
fn documented_routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::with_openapi(ApiDoc::openapi())
        .nest("/api/health", health::routes())
        // The Problems and the Solutions a Member posted sit under the Member, as their Public
        // page does, and the Comments they wrote under the Member who is logged in, as nobody else
        // reads that list.
        .nest(
            "/api/v1",
            members::routes()
                .merge(problems::public_page_routes())
                .merge(solutions::public_page_routes())
                .merge(comments::own_comment_routes()),
        )
        // A Report hangs from the Problem it is about, an Image from the Problem it shows, a
        // Comment from the Problem it is under, and a Solution is proposed for a Problem, so
        // their routes sit under the Problem's.
        .nest(
            "/api/v1/problems",
            problems::routes()
                .merge(reports::routes())
                .merge(images::routes())
                .merge(comments::routes())
                .merge(solutions::routes()),
        )
        // Whatever Problems it addresses, a Solution has an address of its own, and a Report
        // about one, an Image of one and the Comments under one hang from it.
        .nest(
            "/api/v1/solutions",
            solutions::solution_routes()
                .merge(reports::solution_routes())
                .merge(images::solution_routes())
                .merge(comments::solution_routes()),
        )
        // A Comment is read by its number alone, whichever Post it is under, and a Report about
        // one hangs from it.
        .nest(
            "/api/v1/comments",
            comments::comment_routes().merge(reports::comment_routes()),
        )
        // An Image is fetched by its key alone, whichever post it hangs from, and an Avatar
        // by its key alone, whichever Member holds it.
        .nest("/api/v1/images", images::serving_routes())
        .nest("/api/v1/avatars", members::avatar_serving_routes())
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
