//! The routes of posting a **Solution** that starts from its **Repository** and not from a
//! **Problem's** page. Each step is the one `routes.rs` has under a **Problem**, with the same
//! rules, and answers with pages of its own.

use axum::extract::rejection::{FormRejection, QueryRejection};
use axum::extract::{Query, State};
use axum::response::Response;
use axum::{Form, Json};
use domain::solutions::application::{
    self, PostSolutionError, PostSolutionRequest, PostWithNewProblemError,
    PostWithNewProblemRequest, PostedWithNewProblem, SolutionPosted, StandaloneCheck,
    StandaloneCheckError, StandaloneCheckRequest, TypedProblem,
};
use time::OffsetDateTime;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use super::requests::{ProposalParams, RepositoryCheckForm, StandaloneSolutionForm, TypedSolution};
use super::responses::{ProposalResponse, SolutionPostingStateResponse};
use super::routes::{
    log_blocked_check, log_check_refusal, posted_and_logged, posted_with_new_problem_and_logged,
    proposal_of,
};
use super::standalone_outcome;
use crate::app::AppState;
use crate::http::error::{AppError, ProblemDetails};
use crate::members::{CONSENT_VERSION, CurrentMember, PgMemberRepository};
use crate::problems::{self, post_number};
use crate::solutions::infrastructure::{PgRepositoryCheckRepository, PgSolutionRepository};

/// The routes, relative to where `app` nests those of a **Solution** on its own.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(check_repository))
        .routes(routes!(proposal))
        .routes(routes!(posting_state))
        .routes(routes!(post_solution))
}

/// A logged-in Member gives the address of a Repository without starting from a Problem, the first
/// step of posting a Solution, and the API asks the Repository's host whether it is public.
///
/// The form at `/publicar/solucion` is a plain HTML form that posts here, so every answer but a
/// malformed or cross-site request is a `303`. It is the check made on a Problem's page, without
/// the Problem: the same checks in the same order, with the same codes, and both count toward the
/// same 20 a day. Nobody is logged in: `Location` is `/entrar?destino=publicar-solucion`. The
/// Member's consent is to an older Privacy notice: it is `/privacidad/aceptar`. Every refusal from
/// here on is `/publicar/solucion?error=<code>`: `bloqueado`, `repositorio-otro-sitio`,
/// `limite-comprobaciones` with its wait, `repositorio-no-encontrado` or
/// `repositorio-sin-respuesta`.
///
/// Then what the Repository is on the site, by its host and the host's numeric id. It is a Hidden
/// Solution: `solucion-no-disponible`, its poster told the same. It is a Solution anyone sees:
/// `Location` is its page at the block where a Member says that it addresses another Problem,
/// `/soluciones/<number>-<slug>#otro-problema`, whatever cap is reached. It is none yet: the caps
/// on posting one, `limite-sitio`, `limite-minuto`, `limite-primer-dia` or `limite-diario`, each
/// with its wait.
///
/// A public Repository is kept for the Member for an hour, and `Location` is the form,
/// `/publicar/solucion/formulario?repositorio=<address>`, the address the host gives the
/// Repository, percent-encoded. A check made here serves on a Problem's page too, and the other
/// way round.
// The router matches this static path, and the others here, before `/{number}`.
#[utoipa::path(
    post,
    path = "/check",
    tag = "solutions",
    operation_id = "checkStandaloneRepository",
    security((), ("sessionCookie" = [])),
    request_body(
        content = RepositoryCheckForm,
        content_type = "application/x-www-form-urlencoded",
    ),
    responses(
        (
            status = SEE_OTHER,
            description = "The Repository is public and `Location` is the form, or the page of \
                           the Solution it already is; or it was refused and `Location` is the \
                           login page, the page that asks to accept the Privacy notice, or the \
                           first step with an `error`.",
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
    form: Result<Form<RepositoryCheckForm>, FormRejection>,
) -> Result<Response, AppError> {
    // Nobody logged in answers before the body is judged.
    let Some(CurrentMember(member)) = member else {
        return Ok(standalone_outcome::log_in_first());
    };
    let Form(form) = form?;
    let request = StandaloneCheckRequest {
        member: &member,
        consent_version: CONSENT_VERSION,
        id: Uuid::now_v7(),
        repository: &form.repository,
    };
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let checks = PgRepositoryCheckRepository::new(&state.pool);
    let solutions = PgSolutionRepository::new(&state.pool);
    let hosts = &state.repository_hosts;
    let now = OffsetDateTime::now_utc();
    let checked = application::check_standalone_repository(
        &members, &checks, &solutions, hosts, request, now,
    )
    .await;
    match checked {
        Ok(StandaloneCheck::New(repository)) => Ok(standalone_outcome::checked(&repository)),
        Ok(StandaloneCheck::AlreadyASolution(solution)) => {
            Ok(standalone_outcome::already_a_solution(&solution))
        }
        Err(StandaloneCheckError::ConsentNotCurrent) => {
            Ok(standalone_outcome::accept_privacy_notice_first())
        }
        Err(StandaloneCheckError::Blocked) => {
            log_blocked_check(member.id());
            Ok(standalone_outcome::blocked())
        }
        Err(StandaloneCheckError::Refused(refusal)) => {
            log_check_refusal(member.id(), refusal);
            Ok(standalone_outcome::refused(refusal))
        }
        Err(StandaloneCheckError::NoMember) => Ok(standalone_outcome::log_in_first()),
        Err(StandaloneCheckError::Repository(error)) => Err(error.into()),
    }
}

/// What the form of a Solution that starts from its Repository shows: the Repository, as its host
/// described it to this Member in the first step.
///
/// It is the read of the second step on a Problem's page, without the Problem. It never asks a
/// host. The check must be this Member's own, less than an hour old, and have found the Repository
/// public; otherwise `repository` is null and `refusal` is `repositorio-vencido`, which sends the
/// Member back to the first step. When the Repository became a Solution since, `solution` is that
/// one, whose page is where to go on, and if it is Hidden, `refusal` is `solucion-no-disponible`,
/// with no `solution`. `ya-atiende` is never answered here.
#[utoipa::path(
    get,
    path = "/proposal",
    tag = "solutions",
    operation_id = "readStandaloneProposal",
    security(("sessionCookie" = [])),
    params(ProposalParams),
    responses(
        (status = OK, description = "What the form shows", body = ProposalResponse),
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
    params: Result<Query<ProposalParams>, QueryRejection>,
) -> Result<Json<ProposalResponse>, AppError> {
    let Query(params) = params?;
    let proposal = proposal_of(&state.pool, &member, &params.repository, None).await?;
    Ok(Json(proposal))
}

/// Whether the logged-in Member may post a Solution now, and the Categories, which the pages that
/// start from its Repository ask before the Member gives an address or writes.
///
/// `posting` answers what posting would, from the same checks in the same order, as the read about
/// Problems does, counted from the Solutions: a Blocked Member is `blocked`; then the whole site's
/// caps, `siteWide`, then the Member's, the longest wait first, `perMinute`, `firstDay` or
/// `perDay`, each with the wait until one more fits. It closes both steps. `checksWait` is the wait
/// of a Member who checked 20 Repositories in the last 24 hours, on any page, and closes the first
/// step alone. Another Member's post may still close posting before this Member sends theirs;
/// posting checks again.
#[utoipa::path(
    get,
    path = "/posting",
    tag = "solutions",
    operation_id = "readSolutionPostingState",
    security(("sessionCookie" = [])),
    responses(
        (
            status = OK,
            description = "Whether the Member may post now, and the Categories",
            body = SolutionPostingStateResponse,
        ),
        (
            status = UNAUTHORIZED,
            description = "Nobody is logged in",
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
async fn posting_state(
    State(state): State<AppState>,
    CurrentMember(member): CurrentMember,
) -> Result<Json<SolutionPostingStateResponse>, AppError> {
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let checks = PgRepositoryCheckRepository::new(&state.pool);
    let solutions = PgSolutionRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let posting =
        application::solution_posting_state(&members, &checks, &solutions, &member, now).await?;
    let categories = problems::categories(&state.pool).await?;
    Ok(Json(SolutionPostingStateResponse::new(posting, categories)))
}

/// A logged-in Member posts a Solution for the Problem they chose, or with a new Problem they write
/// in the same form, the second step of posting one that starts from its Repository: the Solution,
/// the new Problem and the statement that the one addresses the other are stored together.
///
/// The form at `/publicar/solucion/formulario` is a plain HTML form that posts here, so every
/// answer but a malformed or cross-site request is a `303`. It is the post made on a Problem's
/// page: the same rules, caps and codes, checked in the same order but for what a missing check
/// says below, and nothing is stored on a refusal. Nobody is logged in: `Location` is `/entrar?destino=publicar-solucion`. The Member's
/// consent is to an older Privacy notice: it is `/privacidad/aceptar`. The Member is Blocked: the
/// first step, `/publicar/solucion?error=bloqueado`.
///
/// `problem` names exactly one Problem. With none, `Location` is the form,
/// `/publicar/solucion/formulario?repositorio=<address>&error=problema`, at `#problema`; with one
/// that nobody can see, as when it is Hidden or Removed, the same with `problema-no-disponible`. The Member has no
/// check of the Repository from the last hour that found it public, whatever `problem` is: the
/// first step with `error=repositorio-vencido`. The Repository is a Solution already: its page at
/// the block where a Member says that it addresses another Problem,
/// `/soluciones/<number>-<slug>#otro-problema`, or, if it is Hidden, the first step with
/// `solucion-no-disponible`. What was typed or ticked breaks a rule: the form with its code. A
/// posting cap is reached: the first step with its code and wait. The Tags it would create pass the
/// cap on new Tags: the form with `limite-etiquetas&horas=<n>`. Every refusal that leads to the form
/// carries the fields sent, by their names here, after its code. When the address would pass 28 KiB, the
/// longest texts are left out, no more of them than needed, and it ends with `incompleto=1`.
///
/// In place of `problem`, `problem_title`, `problem_description` and `problem_place` write a new
/// Problem, filed under the Categories and carrying the Tags of the Solution, and afterwards like
/// any other. Both are posted or neither, and nothing of either is stored on a refusal, no Tag
/// included. The rules of posting a Problem hold beside those above, and each of these leads to the
/// form at `#problema` with everything typed. `problem` names one too: `problema-doble`, unless
/// `problem_section` says which of the two the form shows, `new` or `search`: the other is then
/// ignored and only travels back, and a `new` one left blank has no title. Once the
/// Solution's own fields keep their rules, the Problem's text breaks one: `problema-titulo`,
/// `problema-titulo-largo`, `problema-descripcion`, `problema-descripcion-larga` or
/// `problema-lugar-largo`. Once no cap on Solutions is reached, the Member already posted a Problem
/// with the same title and description, however long ago, a Hidden one included:
/// `problema-duplicado&numero=<n>`, the one the Solution may address in its place. A cap on posting
/// Problems is reached: `problema-limite-sitio`, `problema-limite-minuto`,
/// `problema-limite-primer-dia` or `problema-limite-diario`, with its wait. Each post counts toward
/// the caps of its own kind, and a new Tag counts once.
///
/// A Solution posted is answered with its own page,
/// `/soluciones/<number>-<slug>?aviso=solucion-publicada`, or, posted with a new Problem, with
/// `aviso=solucion-y-problema-publicados`. So is the same Member posting the same
/// Repository for the same Problem again, new or not, within 10 minutes, which stores nothing more.
#[utoipa::path(
    post,
    path = "",
    tag = "solutions",
    operation_id = "postStandaloneSolution",
    security((), ("sessionCookie" = [])),
    request_body(
        content = StandaloneSolutionForm,
        content_type = "application/x-www-form-urlencoded",
    ),
    responses(
        (
            status = SEE_OTHER,
            description = "The Solution was posted, or the same one was moments before, and \
                           `Location` is its page with `aviso=solucion-publicada`, or \
                           `aviso=solucion-y-problema-publicados` with a new Problem; or it was \
                           refused and `Location` is the login page, the page that asks to accept \
                           the Privacy notice, the first step or the form with an `error`, or the \
                           page of the Solution the Repository already is.",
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
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn post_solution(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    // Every field as a pair, since `category` comes once per box ticked.
    form: Result<Form<Vec<(String, String)>>, FormRejection>,
) -> Result<Response, AppError> {
    // Nobody logged in answers before the body is judged.
    let Some(CurrentMember(member)) = member else {
        return Ok(standalone_outcome::log_in_first());
    };
    let Form(fields) = form?;
    let form = TypedSolution::from_fields(fields);
    let categories = form.categories();
    let request = PostSolutionRequest {
        member: &member,
        consent_version: CONSENT_VERSION,
        id: Uuid::now_v7(),
        number: post_number(form.picked_problem()),
        repository: &form.repository,
        name: &form.name,
        description: &form.description,
        where_to_use: Some(&form.where_to_use),
        categories: &categories,
        tags: &form.tags,
    };
    if form.has_a_new_problem() {
        return post_with_new_problem(&state, request, &form).await;
    }
    match posted_and_logged(&state, request).await {
        Ok(SolutionPosted::Stored { solution, .. } | SolutionPosted::Repeat { solution, .. }) => {
            Ok(standalone_outcome::posted(&solution))
        }
        Err(PostSolutionError::ConsentNotCurrent) => {
            Ok(standalone_outcome::accept_privacy_notice_first())
        }
        Err(PostSolutionError::Blocked) => Ok(standalone_outcome::blocked()),
        Err(PostSolutionError::NoProblemChosen { checked }) => {
            Ok(standalone_outcome::without_a_problem(
                checked.as_ref(),
                standalone_outcome::NO_PROBLEM_CHOSEN,
                &form,
            ))
        }
        Err(PostSolutionError::NoProblem { checked }) => Ok(standalone_outcome::without_a_problem(
            checked.as_ref(),
            standalone_outcome::PROBLEM_UNAVAILABLE,
            &form,
        )),
        Err(PostSolutionError::Refused { refusal, .. }) => {
            Ok(standalone_outcome::not_posted(&refusal, &form))
        }
        Err(PostSolutionError::NoMember) => Ok(standalone_outcome::log_in_first()),
        Err(PostSolutionError::Repository(error)) => Err(error.into()),
    }
}

/// Posts `solution` with the new **Problem** typed in `form`; a number beside it is refused,
/// unless the form says that it shows the new one.
async fn post_with_new_problem(
    state: &AppState,
    solution: PostSolutionRequest<'_>,
    form: &TypedSolution,
) -> Result<Response, AppError> {
    let problem = TypedProblem {
        id: Uuid::now_v7(),
        title: &form.problem_title,
        description: &form.problem_description,
        place: Some(&form.problem_place),
    };
    match posted_with_new_problem_and_logged(state, PostWithNewProblemRequest { solution, problem })
        .await
    {
        Ok(
            PostedWithNewProblem::Stored { solution, .. } | PostedWithNewProblem::Repeat(solution),
        ) => Ok(standalone_outcome::posted_with_its_problem(&solution)),
        Err(PostWithNewProblemError::ConsentNotCurrent) => {
            Ok(standalone_outcome::accept_privacy_notice_first())
        }
        Err(PostWithNewProblemError::Blocked) => Ok(standalone_outcome::blocked()),
        Err(PostWithNewProblemError::Solution(refusal)) => {
            Ok(standalone_outcome::not_posted(&refusal, form))
        }
        Err(PostWithNewProblemError::Problem {
            repository,
            refusal,
        }) => Ok(standalone_outcome::new_problem_refused(
            &repository,
            refusal,
            form,
        )),
        Err(PostWithNewProblemError::NoMember) => Ok(standalone_outcome::log_in_first()),
        Err(PostWithNewProblemError::Repository(error)) => Err(error.into()),
    }
}
