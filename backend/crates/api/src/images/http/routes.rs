use axum::extract::multipart::MultipartRejection;
use axum::extract::rejection::PathRejection;
use axum::extract::{DefaultBodyLimit, Multipart, Path, State};
use axum::response::Response;
use domain::images::ImageKey;
use domain::images::application::{self, AddImageError, AddImageRequest, CleaningRefusal};
use domain::members::MemberId;
use time::OffsetDateTime;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::image_outcome;
use super::upload_form::{UPLOAD_BODY_MAX, UploadForm, read_upload};
use crate::app::AppState;
use crate::http::error::{AppError, ProblemDetails};
use crate::images::infrastructure::{Cleaning, MeasuredCleaner, PgImageRepository, new_image_key};
use crate::members::{CONSENT_VERSION, CurrentMember, PgMemberRepository};
use crate::problems::{by_number, problem_number};

/// The feature's routes, relative to where `app` nests them, with their OpenAPI paths. The
/// upload's own body limit sits above the 10 MiB Next.js forwards, so that Rust decides what
/// is too heavy, not axum's 2 MB default.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(add_image))
        .layer(DefaultBodyLimit::max(UPLOAD_BODY_MAX))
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
/// `/problemas/<number>-<slug>/editar?error=bloqueado`. No Problem this Member posted has the
/// number: `/problemas/<number>`. The Problem is Hidden: its page with `error=edicion-oculto`.
/// It already holds three Images: the form, `/problemas/<number>-<slug>/foto`, which says so.
/// The description is over 200 characters: the form with `error=descripcion-larga`. The file
/// weighs over 8 MB, claims over 50 megapixels, or its part never ended (a body cut short):
/// `error=pesada`; it is no picture the site reads: `error=ilegible`; too many files are being
/// cleaned at once: `error=ocupado`. An Image added marks the Problem edited and is answered
/// with its page, `/problemas/<number>-<slug>?aviso=foto-agregada`. The log line of an upload
/// holds its outcome, the sizes in and out and the time the decode took, never the file's name
/// nor the description.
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
                           `aviso=foto-agregada`; or it was refused and `Location` is the login \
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
    let multipart = multipart.map_err(|rejection| AppError::BadRequest(rejection.body_text()))?;
    // Read before anything is refused, the visitor who is logged out included.
    let UploadForm {
        description,
        file,
        file_bytes,
    } = read_upload(multipart).await?;
    let number = number
        .ok()
        .and_then(|Path(number)| problem_number(&number))
        .ok_or(AppError::NoProblem)?;
    let Some(CurrentMember(member)) = member else {
        log_upload(None, number, "logged-out", file_bytes, None);
        return Ok(image_outcome::log_in_first(number));
    };
    let request = AddImageRequest {
        member: &member,
        consent_version: CONSENT_VERSION,
        number,
        key: new_image_key().map_err(|_| AppError::NoRandomness)?,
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
        request,
        now,
    )
    .await;
    let member_id = member.id();
    log_upload(
        Some(member_id),
        number,
        outcome(&added),
        file_bytes,
        cleaner.cleaning(),
    );
    answer(&state, number, member_id, added).await
}

/// Where the browser goes after the use case answered.
async fn answer(
    state: &AppState,
    number: i64,
    member_id: MemberId,
    added: Result<ImageKey, AddImageError>,
) -> Result<Response, AppError> {
    match added {
        Ok(_) => at_stored_title(state, number, member_id, image_outcome::added).await,
        Err(AddImageError::ConsentNotCurrent) => Ok(image_outcome::accept_privacy_notice_first()),
        Err(AddImageError::Blocked) => {
            at_stored_title(state, number, member_id, image_outcome::blocked).await
        }
        Err(AddImageError::NoProblem) => Ok(image_outcome::no_problem(number)),
        Err(AddImageError::Hidden) => {
            at_stored_title(state, number, member_id, image_outcome::hidden).await
        }
        Err(AddImageError::Full) => {
            at_stored_title(state, number, member_id, image_outcome::full).await
        }
        Err(AddImageError::Description(error)) => {
            at_stored_title(state, number, member_id, |number, title| {
                image_outcome::description_refused(number, title, error)
            })
            .await
        }
        Err(AddImageError::Refused(refusal)) => {
            at_stored_title(state, number, member_id, |number, title| {
                image_outcome::refused(number, title, refusal)
            })
            .await
        }
        // The store logged why; to the browser it is the site's failure, as storage's is.
        Err(AddImageError::Store(_)) => Err(AppError::Repository),
        Err(AddImageError::Repository(error)) => Err(error.into()),
    }
}

/// The page of an answer, named by the **Problem's** title as stored, read as `member_id` sees
/// it, so a **Hidden** Problem of theirs is found. A **Blocked** Member is refused before the
/// Problem is looked for, so theirs or not, any Problem they may see names the page. With none,
/// it is the bare number, which renders the `404` page.
async fn at_stored_title(
    state: &AppState,
    number: i64,
    member_id: MemberId,
    page: impl FnOnce(i64, &str) -> Response,
) -> Result<Response, AppError> {
    let problem = by_number(&state.pool, number, Some(member_id)).await?;
    Ok(problem.map_or_else(
        || image_outcome::no_problem(number),
        |problem| page(number, &problem.title),
    ))
}

/// The outcome of an upload, as its log line names it.
const fn outcome(added: &Result<ImageKey, AddImageError>) -> &'static str {
    match added {
        Ok(_) => "added",
        Err(AddImageError::ConsentNotCurrent) => "consent-not-current",
        Err(AddImageError::Blocked) => "blocked",
        Err(AddImageError::NoProblem) => "no-problem",
        Err(AddImageError::Hidden) => "hidden",
        Err(AddImageError::Full) => "full",
        Err(AddImageError::Description(_)) => "description-too-long",
        Err(AddImageError::Refused(CleaningRefusal::TooHeavy)) => "too-heavy",
        Err(AddImageError::Refused(CleaningRefusal::Unreadable)) => "unreadable",
        Err(AddImageError::Refused(CleaningRefusal::Busy)) => "busy",
        Err(AddImageError::Store(_)) => "store-failed",
        Err(AddImageError::Repository(_)) => "repository-failed",
    }
}

/// The one line an upload leaves: who sent it to which **Problem**, its outcome, the bytes that
/// arrived and that were kept, and how long the decode took. Never the file's name nor the
/// description: the first may name a person, and the second is the **Member's** text.
fn log_upload(
    member_id: Option<MemberId>,
    number: i64,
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
        number,
        outcome,
        bytes_in,
        bytes_out,
        decode_ms,
        "an Image upload was answered"
    );
}
