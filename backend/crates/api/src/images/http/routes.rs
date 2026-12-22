use axum::extract::multipart::MultipartRejection;
use axum::extract::rejection::PathRejection;
use axum::extract::{DefaultBodyLimit, Multipart, Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use domain::images::application::{
    self, AddImageError, AddImageRequest, CleaningRefusal, DeleteImageError, ImageAdded,
};
use domain::images::{IMAGE_LARGE_SIDE, IMAGE_SMALL_SIDE, ImageKey};
use domain::members::MemberId;
use domain::problems::{CapReached, PostKind, PostNumber};
use time::OffsetDateTime;
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::image_outcome::{self, PostPage};
use super::outcome_codes::ImagePageError;
use crate::app::AppState;
use crate::http::error::{AppError, ProblemDetails};
use crate::http::picture::StoredPicture;
use crate::http::site_pages;
use crate::http::upload_form::{UPLOAD_BODY_MAX, UploadForm, read_upload};
use crate::images::infrastructure::{Cleaning, MeasuredCleaner, PgImageRepository, new_image_key};
use crate::members::{CONSENT_VERSION, CurrentMember, PgMemberRepository};
use crate::problems::post_number;
use crate::{problems, solutions};

/// The outcome codes the feature's pages can receive, which no route returns: they travel in a
/// `Location`, and the site types its copy with them (ADR 0028).
#[derive(OpenApi)]
#[openapi(components(schemas(ImagePageError)))]
struct OutcomeCodes;

/// The routes that add an **Image** to a **Problem** and delete one, relative to where `app`
/// nests them, with their OpenAPI paths. The upload's own body limit sits above the 10 MiB
/// Next.js forwards, so that Rust decides what is too heavy, not axum's 2 MB default.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::with_openapi(OutcomeCodes::openapi())
        .routes(routes!(add_image))
        .layer(DefaultBodyLimit::max(UPLOAD_BODY_MAX))
        .routes(routes!(delete_image))
}

/// The same two routes for a **Solution**, which `app` nests under the Solutions'. Each hands
/// its request to what a **Problem's** route does, so there is one way to add an **Image**.
pub fn solution_routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(add_solution_image))
        .layer(DefaultBodyLimit::max(UPLOAD_BODY_MAX))
        .routes(routes!(delete_solution_image))
}

/// The logged-in Member who posted a Problem adds an Image to it, then the browser is sent to
/// its page.
///
/// The form at `/problemas/<number>-<slug>/foto` posts here, as a plain HTML multipart form, so
/// every answer but a malformed or cross-site request is a `303`. The whole body is read before
/// anything is judged. The file is told from its bytes, never from its name or declared type: a
/// JPEG, a PNG or a WebP of at most 8 MB and 50 megapixels, kept only as a copy re-drawn as a
/// JPEG at most 1600 and at most 400 pixels on its longest side, with no metadata. The checks
/// run in this order, and the first that fails answers; nothing is stored on any refusal.
/// Nobody is logged in: `Location` is `/entrar?destino=problema-<number>`. The Member's consent
/// is to an older Privacy notice: `/privacidad/aceptar`. The Member is Blocked: the edit page,
/// `/problemas/<number>-<slug>/editar`, with an `error` of `ProblemEditPageError`. No Problem this
/// Member posted has the number: `/problemas/<number>`. The Problem is Hidden: its page with an
/// `error` of `ProblemPageError`. It already holds three Images: the form,
/// `/problemas/<number>-<slug>/foto`, which says so. Then the form with an `error` of
/// `ImagePageError`: for the description; for the file, which is too heavy or cut short, is no
/// picture the site reads, or finds too many being cleaned at once; and for a cap on uploads, which
/// counts the Images added to Problems and to Solutions together and, when it is the Member's, is
/// followed by the wait. An Image added marks the Problem edited and is answered with its page,
/// `/problemas/<number>-<slug>`, with an `aviso` of `ProblemPageNotice`. The log line of an upload
/// holds its outcome, the sizes in and out and the time the decode took, never the file's name nor
/// the description.
#[utoipa::path(
    post,
    path = "/{number}/images",
    tag = "images",
    operation_id = "addImage",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Problem's public number, from 1")),
    request_body(content = super::requests::ImageForm, content_type = "multipart/form-data"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Image was added, and `Location` is the Problem's page with \
                           an `aviso`; or it was refused and `Location` is the login \
                           page, the page that asks to accept the Privacy notice, the edit page \
                           or the Problem's page with an `error`, the form with or without an \
                           `error`, or `/problemas/<number>`.",
            headers(("Location" = String, description = "The page of the site to show next")),
        ),
        (
            status = BAD_REQUEST,
            description = "The body is not a multipart form, breaks before its file, or has no \
                           file",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = FORBIDDEN,
            description = "The request did not come from the site itself",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = NOT_FOUND,
            description = "The number is not one a Problem could have",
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
async fn add_image(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    multipart: Result<Multipart, MultipartRejection>,
) -> Result<Response, AppError> {
    add_to(PostKind::Problem, &state, member, number, multipart).await
}

/// The logged-in Member who posted a Solution adds an Image to it, then the browser is sent to
/// its page.
///
/// The form at `/soluciones/<number>-<slug>/imagen` posts here, as a plain HTML multipart form,
/// and it is read, judged and kept exactly as an Image added to a Problem is: the same file
/// rules, the same checks in the same order, at most three Images, and the same caps, which
/// count the Images a Member adds to Problems and to Solutions together. Only the pages differ.
/// Nobody is logged in: `Location` is `/entrar?destino=solucion-<number>`. The Member's consent
/// is to an older Privacy notice: `/privacidad/aceptar`. The Member is Blocked: the edit page,
/// `/soluciones/<number>-<slug>/editar`, with an `error` of `SolutionEditPageError`. No Solution this Member posted has the
/// number: `/soluciones/<number>`. The Solution is Hidden: its page with an
/// `error` of `SolutionPageError`. It already holds three Images: the form,
/// `/soluciones/<number>-<slug>/imagen`, which says so. Every other refusal: the form with an
/// `error` of `ImagePageError`, as for a Problem. An Image added marks the Solution
/// edited and is answered with its page, `/soluciones/<number>-<slug>`, with an `aviso` of
/// `SolutionPageNotice`.
#[utoipa::path(
    post,
    path = "/{number}/images",
    tag = "images",
    operation_id = "addSolutionImage",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Solution's public number, from 1")),
    request_body(content = super::requests::ImageForm, content_type = "multipart/form-data"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Image was added, and `Location` is the Solution's page with \
                           an `aviso`; or it was refused and `Location` is the login \
                           page, the page that asks to accept the Privacy notice, the edit page \
                           or the Solution's page with an `error`, the form with or without an \
                           `error`, or `/soluciones/<number>`.",
            headers(("Location" = String, description = "The page of the site to show next")),
        ),
        (
            status = BAD_REQUEST,
            description = "The body is not a multipart form, breaks before its file, or has no \
                           file",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = FORBIDDEN,
            description = "The request did not come from the site itself",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = NOT_FOUND,
            description = "The number is not one a Solution could have",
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
async fn add_solution_image(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    multipart: Result<Multipart, MultipartRejection>,
) -> Result<Response, AppError> {
    add_to(PostKind::Solution, &state, member, number, multipart).await
}

/// The `404` of an address that names no post of `kind`.
const fn no_such(kind: PostKind) -> AppError {
    match kind {
        PostKind::Problem => AppError::NoProblem,
        PostKind::Solution => AppError::NoSolution,
    }
}

/// What both upload routes do: the body read whole, then the one use case that adds an
/// **Image**, told which kind of post the number names.
async fn add_to(
    kind: PostKind,
    state: &AppState,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    multipart: Result<Multipart, MultipartRejection>,
) -> Result<Response, AppError> {
    let multipart = multipart.map_err(|rejection| AppError::BadRequest(rejection.body_text()))?;
    // Read before anything is refused, the visitor who is logged out included.
    let UploadForm {
        description,
        file,
        file_bytes,
    } = read_upload(multipart).await?;
    let number = number
        .ok()
        .and_then(|Path(number)| post_number(&number))
        .ok_or(no_such(kind))?;
    let post = PostNumber { kind, number };
    let Some(CurrentMember(member)) = member else {
        log_upload(None, post, "logged-out", file_bytes, None);
        return Ok(site_pages::log_in_to_return_to(post));
    };
    let request = AddImageRequest {
        member: &member,
        consent_version: CONSENT_VERSION,
        post,
        key: new_image_key()?,
        description: &description,
        file,
    };
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let images = PgImageRepository::new(&state.pool);
    let cleaner = MeasuredCleaner::new(&state.image_cleaner);
    let now = OffsetDateTime::now_utc();
    let added = application::add_image(
        &members,
        &images,
        &cleaner,
        &state.image_store,
        &state.email_sender,
        request,
        now,
    )
    .await;
    let member_id = member.id();
    log_upload(
        Some(member_id),
        post,
        outcome(&added),
        file_bytes,
        cleaner.cleaning(),
    );
    answer(state, post, member_id, added).await
}

/// Where the browser goes after the use case answered.
async fn answer(
    state: &AppState,
    post: PostNumber,
    member_id: MemberId,
    added: Result<ImageAdded, AddImageError>,
) -> Result<Response, AppError> {
    match added {
        Ok(added) => {
            if let Some(cap) = added.fills_site_cap {
                tracing::warn!(
                    %member_id,
                    kind = post.kind.name(),
                    number = post.number,
                    limit = cap.limit(),
                    window_hours = cap.window().whole_hours(),
                    "an upload filled the site-wide upload cap; uploading is closed until the window rolls over"
                );
            }
            at_stored_title(state, post, member_id, image_outcome::added).await
        }
        Err(AddImageError::ConsentNotCurrent) => Ok(site_pages::accept_privacy_notice_first()),
        Err(AddImageError::Blocked) => {
            at_stored_title(state, post, member_id, image_outcome::blocked).await
        }
        Err(AddImageError::NoPost) => Ok(image_outcome::no_post(post)),
        Err(AddImageError::Hidden) => {
            at_stored_title(state, post, member_id, image_outcome::hidden).await
        }
        Err(AddImageError::Full) => {
            at_stored_title(state, post, member_id, image_outcome::full).await
        }
        Err(AddImageError::CapReached(reached)) => {
            at_stored_title(state, post, member_id, |page| {
                image_outcome::cap_reached(page, reached)
            })
            .await
        }
        Err(AddImageError::Description(error)) => {
            at_stored_title(state, post, member_id, |page| {
                image_outcome::description_refused(page, error)
            })
            .await
        }
        Err(AddImageError::Refused(refusal)) => {
            at_stored_title(state, post, member_id, |page| {
                image_outcome::refused(page, refusal)
            })
            .await
        }
        // The store logged why; to the browser it is the site's failure, as storage's is.
        Err(AddImageError::Store(_)) => Err(AppError::Repository),
        Err(AddImageError::Repository(error)) => Err(error.into()),
    }
}

/// The page of an answer, named by the post's title as stored, or its name for a **Solution**,
/// read as `member_id` sees it, so a **Hidden** post of theirs is found. A **Blocked** Member
/// is refused before the post is looked for, so theirs or not, any post they may see names the
/// page. With none, it is the bare number, which renders the `404` page.
async fn at_stored_title(
    state: &AppState,
    post: PostNumber,
    member_id: MemberId,
    answer: impl FnOnce(&PostPage) -> Response,
) -> Result<Response, AppError> {
    let reader = Some(member_id);
    let title = match post.kind {
        PostKind::Problem => problems::by_number(&state.pool, post.number, reader)
            .await?
            .map(|problem| problem.title),
        PostKind::Solution => solutions::by_number(&state.pool, post.number, reader)
            .await?
            .map(|solution| solution.name),
    };
    Ok(title.map_or_else(
        || image_outcome::no_post(post),
        |title| answer(&PostPage::new(post, &title)),
    ))
}

/// The outcome of an upload, as its log line names it.
const fn outcome(added: &Result<ImageAdded, AddImageError>) -> &'static str {
    match added {
        Ok(_) => "added",
        Err(AddImageError::ConsentNotCurrent) => "consent-not-current",
        Err(AddImageError::Blocked) => "blocked",
        Err(AddImageError::NoPost) => "no-post",
        Err(AddImageError::Hidden) => "hidden",
        Err(AddImageError::Full) => "full",
        Err(AddImageError::CapReached(CapReached::SiteWide(_))) => "cap-site-wide",
        Err(AddImageError::CapReached(CapReached::FirstDay(_))) => "cap-first-day",
        // IMAGE_UPLOAD_CAPS has no cap by the minute, so only the daily one comes here.
        Err(AddImageError::CapReached(CapReached::PerDay(_) | CapReached::PerMinute(_))) => {
            "cap-per-day"
        }
        Err(AddImageError::Description(_)) => "description-too-long",
        Err(AddImageError::Refused(CleaningRefusal::TooHeavy)) => "too-heavy",
        Err(AddImageError::Refused(CleaningRefusal::Unreadable)) => "unreadable",
        Err(AddImageError::Refused(CleaningRefusal::Busy)) => "busy",
        Err(AddImageError::Store(_)) => "store-failed",
        Err(AddImageError::Repository(_)) => "repository-failed",
    }
}

/// The one line an upload leaves: who sent it to which post, its outcome, the bytes that
/// arrived and that were kept, and how long the decode took. Never the file's name nor the
/// description: the first may name a person, and the second is the **Member's** text.
fn log_upload(
    member_id: Option<MemberId>,
    post: PostNumber,
    outcome: &'static str,
    bytes_in: usize,
    cleaning: Option<Cleaning>,
) {
    let bytes_out = cleaning.map_or(0, |cleaning| cleaning.bytes_out);
    let decode_ms = cleaning
        .and_then(|cleaning| cleaning.decode_time)
        .map(|took| u64::try_from(took.as_millis()).unwrap_or(u64::MAX));
    tracing::info!(
        member_id = member_id.map(tracing::field::display),
        kind = post.kind.name(),
        number = post.number,
        outcome,
        bytes_in,
        bytes_out,
        decode_ms,
        "an Image upload was answered"
    );
}

/// The logged-in Member who posted a Problem deletes one of its Images, then the browser is
/// sent to its page.
///
/// The confirmation page at `/problemas/<number>-<slug>/foto/<key>/eliminar` posts here, as a
/// plain HTML form, so every answer but a cross-site request or an address that names no
/// Problem or no Image is a `303`. The Member deletes whether they are Blocked or not, and
/// whether the Problem is Hidden or not; there is no undo. The Image is gone from the
/// Problem's read and both its addresses answer `404` at once, its two objects are deleted from
/// the store, and the Problem is marked edited; it still counts toward the Member's uploads of
/// the day. Answers `/problemas/<number>-<slug>` with an `aviso` of `ProblemPageNotice`. Nobody is logged in:
/// `/entrar?destino=problema-<number>`, as for an edit. No Image of a Problem this Member
/// posted has the key, as when the button is pressed twice: `/problemas/<number>`, as the edit
/// route answers a Problem that is not theirs.
#[utoipa::path(
    post,
    path = "/{number}/images/{key}/delete",
    tag = "images",
    operation_id = "deleteImage",
    security((), ("sessionCookie" = [])),
    params(
        ("number" = i64, Path, description = "The Problem's public number, from 1"),
        ("key" = String, Path, description = "The Image's key: 32 lowercase hexadecimal digits"),
    ),
    responses(
        (
            status = SEE_OTHER,
            description = "The Image was deleted, and `Location` is the Problem's page with \
                           an `aviso`; or nothing changed and `Location` is the \
                           login page or `/problemas/<number>`.",
            headers(("Location" = String, description = "The page of the site to show next")),
        ),
        (
            status = FORBIDDEN,
            description = "The request did not come from the site itself",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = NOT_FOUND,
            description = "The number is not one a Problem could have, or the key not one an \
                           Image could have",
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
async fn delete_image(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    address: Result<Path<(String, String)>, PathRejection>,
) -> Result<Response, AppError> {
    delete_from(PostKind::Problem, &state, member, address).await
}

/// The logged-in Member who posted a Solution deletes one of its Images, then the browser is
/// sent to its page.
///
/// The confirmation page at `/soluciones/<number>-<slug>/imagen/<key>/eliminar` posts here, and
/// it is answered as the deletion of a Problem's Image is: the Member deletes whether they are
/// Blocked or not, and whether the Solution is Hidden or not; the Image is gone from the
/// Solution's read, both its addresses answer `404` at once, its two objects are deleted from
/// the store, and the Solution is marked edited. Answers
/// `/soluciones/<number>-<slug>` with an `aviso` of `SolutionPageNotice`. Nobody is logged in:
/// `/entrar?destino=solucion-<number>`. No Image of a Solution this Member posted has the key,
/// as when the button is pressed twice, or when the key is an Image of a Problem:
/// `/soluciones/<number>`.
#[utoipa::path(
    post,
    path = "/{number}/images/{key}/delete",
    tag = "images",
    operation_id = "deleteSolutionImage",
    security((), ("sessionCookie" = [])),
    params(
        ("number" = i64, Path, description = "The Solution's public number, from 1"),
        ("key" = String, Path, description = "The Image's key: 32 lowercase hexadecimal digits"),
    ),
    responses(
        (
            status = SEE_OTHER,
            description = "The Image was deleted, and `Location` is the Solution's page with \
                           an `aviso`; or nothing changed and `Location` is the \
                           login page or `/soluciones/<number>`.",
            headers(("Location" = String, description = "The page of the site to show next")),
        ),
        (
            status = FORBIDDEN,
            description = "The request did not come from the site itself",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = NOT_FOUND,
            description = "The number is not one a Solution could have, or the key not one an \
                           Image could have",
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
async fn delete_solution_image(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    address: Result<Path<(String, String)>, PathRejection>,
) -> Result<Response, AppError> {
    delete_from(PostKind::Solution, &state, member, address).await
}

/// What both deletion routes do, told which kind of post the number names.
async fn delete_from(
    kind: PostKind,
    state: &AppState,
    member: Option<CurrentMember>,
    address: Result<Path<(String, String)>, PathRejection>,
) -> Result<Response, AppError> {
    let Ok(Path((number, key))) = address else {
        return Err(no_such(kind));
    };
    let number = post_number(&number).ok_or(no_such(kind))?;
    let post = PostNumber { kind, number };
    // Anything but a key names no Image, so it never reaches an object's name.
    let key = ImageKey::parse(&key).ok_or(AppError::NotFound)?;
    let Some(CurrentMember(member)) = member else {
        return Ok(site_pages::log_in_to_return_to(post));
    };
    let member_id = member.id();
    let images = PgImageRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let deleted =
        application::delete_image(&images, &state.image_store, post, &key, member_id, now).await;
    match deleted {
        Ok(()) => {
            tracing::info!(
                %member_id,
                kind = post.kind.name(),
                number = post.number,
                key = key.as_str(),
                "a Member deleted an Image"
            );
            at_stored_title(state, post, member_id, image_outcome::deleted).await
        }
        Err(DeleteImageError::NoImage) => Ok(image_outcome::no_post(post)),
        Err(DeleteImageError::Repository(error)) => Err(error.into()),
    }
}

/// The addresses of an **Image's** two versions, relative to where `app` nests them, with their
/// OpenAPI paths. They are reads, so they go straight to a read query (rule 3 of `AGENTS.md`):
/// who may see an **Image** is who may see the post it hangs from, a **Problem** or a
/// **Solution**.
pub fn serving_routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(large_image))
        .routes(routes!(small_image))
}

/// The version of an **Image** an address names.
#[derive(Debug, Clone, Copy)]
enum Version {
    /// At most `IMAGE_LARGE_SIDE` pixels on its longest side: the one its post's page shows.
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

/// An Image of a Problem or of a Solution, at most 1600 pixels on its longest side: the version
/// its post's page shows.
///
/// Anyone may fetch it whose eyes the post is for: an Image of a Hidden Problem or Solution
/// answers only to the Member who posted it, logged in. A key no Image has (it never had one,
/// or the Image was deleted, its post Removed) and an Image someone may not see answer the same
/// `404`, as an address the API does not have does. Every Image is answered as `image/jpeg`,
/// `nosniff`, sandboxed and `private, no-cache` with an `ETag`: a browser keeps a copy and asks
/// again on each use, so an Image whose post is Hidden, or that is deleted, stops showing at
/// once, and a copy it still holds is answered `304` once the post is found visible. A store
/// that fails, or lacks the object its row names, is the site's failure, `503`.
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
            headers(
                ("ETag" = String, description = "The Image's key and size, quoted"),
                ("Cache-Control" = String, description = "`private, no-cache`"),
                ("X-Content-Type-Options" = String, description = "`nosniff`"),
                ("Content-Security-Policy" = String, description = "`default-src 'none'; sandbox`"),
            ),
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

/// An Image of a Problem or of a Solution, at most 400 pixels on its longest side.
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
            headers(
                ("ETag" = String, description = "The Image's key and size, quoted"),
                ("Cache-Control" = String, description = "`private, no-cache`"),
                ("X-Content-Type-Options" = String, description = "`nosniff`"),
                ("Content-Security-Policy" = String, description = "`default-src 'none'; sandbox`"),
            ),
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
/// kept from; the store only when the bytes are sent.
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
    // A key is on one post, so at most one of the two finds it; each asks its own feature who
    // sees a post of its kind.
    let seen = problems::image_seen_by(&state.pool, &key, reader).await?
        || solutions::image_seen_by(&state.pool, &key, reader).await?;
    if !seen {
        return Err(AppError::NotFound);
    }
    StoredPicture::new(key.as_str(), version.side(), version.object(&key))
        .answer(request, &state.image_store)
        .await
}
