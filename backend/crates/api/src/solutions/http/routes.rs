use axum::extract::rejection::{FormRejection, PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::response::Response;
use axum::{Form, Json};
use domain::members::Member;
use domain::solutions::application::{
    self, CheckRefusal, CheckRepositoryError, CheckRequest, CheckedRepository,
};
use domain::solutions::{CHECK_USABLE_FOR, RepositoryAddress};
use time::OffsetDateTime;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use super::proposing_outcome;
use super::requests::{ProposalParams, RepositoryCheckForm};
use super::responses::ProposalResponse;
use crate::app::AppState;
use crate::http::error::{AppError, ProblemDetails};
use crate::members::{CONSENT_VERSION, CurrentMember, PgMemberRepository};
use crate::problems::{self, problem_number};
use crate::solutions::infrastructure::{self, PgRepositoryCheckRepository};

/// The feature's routes, relative to where `app` nests the Problems' routes, with their
/// OpenAPI paths: a **Solution** is proposed for a **Problem**.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(check_repository))
        .routes(routes!(proposal))
}

/// A logged-in Member gives the address of a Repository on a Problem's page, the first step of
/// proposing a Solution for it, and the API asks the Repository's host whether it is public.
///
/// The block "Proponer una Solución" is a plain HTML form that posts here, so every answer but
/// a malformed or cross-site request, or a number that is not one, is a `303`. The checks run
/// in this order, and the first that fails answers. Nobody is logged in: `Location` is
/// `/entrar?destino=solucion-para-<number>`, and logging in lands on the block. The Member's
/// consent is to an older Privacy notice: it is `/privacidad/aceptar`. Every refusal from here
/// on but one returns to the block, `/problemas/<number>-<slug>?error=<code>#proponer`. The
/// Member is Blocked: `bloqueado`. No Problem anyone can see has the number, as when it is
/// Hidden, even to the Member who posted it: `Location` is `/problemas/<number>`, which renders
/// the `404` page. What was typed is no address of a Repository on GitHub, GitLab.com or
/// Codeberg, an SSH address included: `repositorio-otro-sitio`. The Member checked 20
/// Repositories in the last 24 hours: `limite-comprobaciones`, with the wait until one more
/// fits, rounded up, as `minutos=<n>` under an hour and `horas=<n>` otherwise. Then the
/// check is counted and the host asked, so it counts whatever the host answers, or if it cannot;
/// a refusal before it counts for nothing. There is no
/// public Repository there, a missing one and a private one alike: `repositorio-no-encontrado`.
/// The host could not answer: `repositorio-sin-respuesta`.
///
/// A public Repository is kept for the Member for an hour, and `Location` is the second step,
/// `/problemas/<number>-<slug>/proponer?repositorio=<address>`, the address the host gives the
/// Repository, percent-encoded. Nothing is posted yet.
#[utoipa::path(
    post,
    path = "/{number}/solutions/check",
    tag = "solutions",
    operation_id = "checkRepository",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Problem's public number, from 1")),
    request_body(
        content = RepositoryCheckForm,
        content_type = "application/x-www-form-urlencoded",
    ),
    responses(
        (
            status = SEE_OTHER,
            description = "The Repository is public and `Location` is the second step; or it \
                           was refused and `Location` is the login page, the page that asks to \
                           accept the Privacy notice, the block on the Problem's page with an \
                           `error`, or `/problemas/<number>`.",
            headers(("Location" = String, description = "The page of the site to show next")),
        ),
        (
            status = BAD_REQUEST,
            description = "The body is not a form",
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
async fn check_repository(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<RepositoryCheckForm>, FormRejection>,
) -> Result<Response, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| problem_number(&number))
        .ok_or(AppError::NoProblem)?;
    // Nobody logged in answers before the body is judged.
    let Some(CurrentMember(member)) = member else {
        return Ok(proposing_outcome::log_in_first(number));
    };
    let Form(form) = form?;
    let request = CheckRequest {
        member: &member,
        consent_version: CONSENT_VERSION,
        id: Uuid::now_v7(),
        number,
        repository: &form.repository,
    };
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let checks = PgRepositoryCheckRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let checked =
        application::check_repository(&members, &checks, &state.repository_hosts, request, now)
            .await;
    answer(&state, number, &member, checked).await
}

/// Logs why a check was refused, where it helps, and answers where the browser goes next. No
/// line holds the **Repository's** path, which can carry its owner's name.
async fn answer(
    state: &AppState,
    number: i64,
    member: &Member,
    checked: Result<CheckedRepository, CheckRepositoryError>,
) -> Result<Response, AppError> {
    match checked {
        Ok(checked) => Ok(proposing_outcome::checked(&checked)),
        Err(CheckRepositoryError::ConsentNotCurrent) => {
            Ok(proposing_outcome::accept_privacy_notice_first())
        }
        Err(CheckRepositoryError::Blocked) => {
            // Their id alone, as for posting and voting.
            tracing::info!(
                member_id = %member.id(),
                "a Blocked Member's check of a Repository was refused"
            );
            blocked(state, number).await
        }
        Err(CheckRepositoryError::NoProblem) => Ok(proposing_outcome::no_problem(number)),
        Err(CheckRepositoryError::Refused { problem, refusal }) => {
            if let CheckRefusal::CapReached(_) = refusal {
                tracing::info!(
                    member_id = %member.id(),
                    "a check of a Repository was refused by its cap"
                );
            }
            Ok(proposing_outcome::refused(&problem, refusal))
        }
        Err(CheckRepositoryError::NoMember) => Ok(proposing_outcome::log_in_first(number)),
        Err(CheckRepositoryError::Repository(error)) => Err(error.into()),
    }
}

/// Back to the block a **Blocked** **Member** pressed. The refusal came before the **Problem**
/// was looked for, so its page's address is read here, as anyone sees it; with no such
/// **Problem**, it is the bare number, which renders the `404` page.
async fn blocked(state: &AppState, number: i64) -> Result<Response, AppError> {
    let problem = problems::by_number(&state.pool, number, None).await?;
    Ok(problem.map_or_else(
        || proposing_outcome::no_problem(number),
        |problem| proposing_outcome::blocked(number, &problem.title),
    ))
}

/// What the second step of proposing a Solution for a Problem shows: the Repository, as its
/// host described it to this Member in the first step.
///
/// It never asks a host. The check must be this Member's own, less than an hour old, and have
/// found the Repository public; otherwise `repository` is null and `refusal` is
/// `repositorio-vencido`, which sends the Member back to the first step. A renamed Repository is
/// found by either path. A Hidden Problem is a `404`, to the Member who posted it too, since
/// nobody may propose a Solution for it.
#[utoipa::path(
    get,
    path = "/{number}/solutions/proposal",
    tag = "solutions",
    operation_id = "readProposal",
    security(("sessionCookie" = [])),
    params(
        ("number" = i64, Path, description = "The Problem's public number, from 1"),
        ProposalParams,
    ),
    responses(
        (status = OK, description = "What the second step shows", body = ProposalResponse),
        (
            status = BAD_REQUEST,
            description = "Invalid query parameters",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = UNAUTHORIZED,
            description = "Nobody is logged in",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = NOT_FOUND,
            description = "No Problem anyone can see has this number, or it is not a number at \
                           all",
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
async fn proposal(
    State(state): State<AppState>,
    CurrentMember(member): CurrentMember,
    number: Result<Path<String>, PathRejection>,
    params: Result<Query<ProposalParams>, QueryRejection>,
) -> Result<Json<ProposalResponse>, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| problem_number(&number))
        .ok_or(AppError::NoProblem)?;
    let Query(params) = params?;
    problems::by_number(&state.pool, number, None)
        .await?
        .ok_or(AppError::NoProblem)?;
    let usable_after = OffsetDateTime::now_utc() - CHECK_USABLE_FOR;
    let check = match RepositoryAddress::new(&params.repository) {
        Ok(address) => {
            infrastructure::usable_check(&state.pool, member.id(), &address, usable_after).await?
        }
        Err(_) => None,
    };
    Ok(Json(ProposalResponse::from(check)))
}
