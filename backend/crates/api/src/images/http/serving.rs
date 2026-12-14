//! The addresses a browser fetches an **Image** from. A read, so it goes straight to a read
//! query (rule 3 of `AGENTS.md`): who may see the **Image** is who may see its **Problem**.

use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use domain::images::{IMAGE_LARGE_SIDE, IMAGE_SMALL_SIDE, ImageKey};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::app::AppState;
use crate::http::error::{AppError, ProblemDetails};
use crate::http::picture::StoredPicture;
use crate::members::CurrentMember;
use crate::problems::image_seen_by;

/// The addresses of an **Image's** two versions, relative to where `app` nests them, with their
/// OpenAPI paths.
pub fn serving_routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(large_image))
        .routes(routes!(small_image))
}

/// The version of an **Image** an address names.
#[derive(Debug, Clone, Copy)]
enum Version {
    /// At most `IMAGE_LARGE_SIDE` pixels on its longest side: the one a **Problem's** page shows.
    Large,
    /// At most `IMAGE_SMALL_SIDE`.
    Small,
}

impl Version {
    const fn side(self) -> u32 {
        match self {
            Self::Large => IMAGE_LARGE_SIDE,
            Self::Small => IMAGE_SMALL_SIDE,
        }
    }

    fn object(self, key: &ImageKey) -> String {
        match self {
            Self::Large => key.large_object(),
            Self::Small => key.small_object(),
        }
    }
}

/// An Image of a Problem, at most 1600 pixels on its longest side: the version a Problem's page
/// shows.
///
/// Anyone may fetch it whose eyes the Problem is for: an Image of a Hidden Problem answers only
/// to the Member who posted it, logged in. A key no Image has (it never had one, or the Image
/// was deleted, its Problem Removed) and an Image someone may not see answer the same `404`,
/// as an address the API does not have does. Every picture is answered as `image/jpeg`,
/// `nosniff`, sandboxed and `private, no-cache` with an `ETag`: a browser keeps a copy and asks
/// again on each use, so a picture hidden or erased stops showing at once, and a copy it still
/// holds is answered `304` once the Problem is found visible. A store that fails, or lacks the
/// object its row names, is the site's failure, `503`.
#[utoipa::path(
    get,
    path = "/{key}/1600.jpg",
    tag = "images",
    operation_id = "getLargeImage",
    security((), ("sessionCookie" = [])),
    params(
        ("key" = String, Path, description = "The Image's key: 32 lowercase hexadecimal digits"),
        (
            "If-None-Match" = Option<String>, Header,
            description = "The `ETag` of a copy the browser holds"
        ),
    ),
    responses(
        (
            status = OK,
            description = "The Image, as a JPEG with no metadata",
            body = String,
            content_type = "image/jpeg",
            headers(
                ("ETag" = String, description = "The Image's key and size, quoted"),
                ("Cache-Control" = String, description = "`private, no-cache`"),
                ("X-Content-Type-Options" = String, description = "`nosniff`"),
                ("Content-Security-Policy" = String, description = "`default-src 'none'; sandbox`"),
            ),
        ),
        (
            status = NOT_MODIFIED,
            description = "The copy the browser holds is the Image",
            headers(("ETag" = String, description = "The Image's key and size, quoted")),
        ),
        (
            status = NOT_FOUND,
            description = "No Image this reader may see has the key",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = SERVICE_UNAVAILABLE,
            description = "The store of pictures failed or lacks the Image",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn large_image(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    key: Result<Path<String>, PathRejection>,
    request: HeaderMap,
) -> Result<Response, AppError> {
    serve(&state, member, key, &request, Version::Large).await
}

/// An Image of a Problem, at most 400 pixels on its longest side.
///
/// Answered as the 1600 pixel version is, to the same readers, with an `ETag` of its own.
#[utoipa::path(
    get,
    path = "/{key}/400.jpg",
    tag = "images",
    operation_id = "getSmallImage",
    security((), ("sessionCookie" = [])),
    params(
        ("key" = String, Path, description = "The Image's key: 32 lowercase hexadecimal digits"),
        (
            "If-None-Match" = Option<String>, Header,
            description = "The `ETag` of a copy the browser holds"
        ),
    ),
    responses(
        (
            status = OK,
            description = "The Image, as a JPEG with no metadata",
            body = String,
            content_type = "image/jpeg",
            headers(
                ("ETag" = String, description = "The Image's key and size, quoted"),
                ("Cache-Control" = String, description = "`private, no-cache`"),
                ("X-Content-Type-Options" = String, description = "`nosniff`"),
                ("Content-Security-Policy" = String, description = "`default-src 'none'; sandbox`"),
            ),
        ),
        (
            status = NOT_MODIFIED,
            description = "The copy the browser holds is the Image",
            headers(("ETag" = String, description = "The Image's key and size, quoted")),
        ),
        (
            status = NOT_FOUND,
            description = "No Image this reader may see has the key",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = SERVICE_UNAVAILABLE,
            description = "The store of pictures failed or lacks the Image",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn small_image(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    key: Result<Path<String>, PathRejection>,
    request: HeaderMap,
) -> Result<Response, AppError> {
    serve(&state, member, key, &request, Version::Small).await
}

/// The row first, on every request, so that a `304` is never given to a reader the **Image** is
/// hidden from; the store only when the bytes are sent.
async fn serve(
    state: &AppState,
    member: Option<CurrentMember>,
    key: Result<Path<String>, PathRejection>,
    request: &HeaderMap,
    version: Version,
) -> Result<Response, AppError> {
    // Anything but a key names no Image, so it never reaches an object's name.
    let key = key
        .ok()
        .and_then(|Path(key)| ImageKey::parse(&key))
        .ok_or(AppError::NotFound)?;
    let reader = member.map(|CurrentMember(member)| member.id());
    if !image_seen_by(&state.pool, &key, reader).await? {
        return Err(AppError::NotFound);
    }
    StoredPicture::new(key.as_str(), version.side(), version.object(&key))
        .answer(request, &state.image_store)
        .await
}
